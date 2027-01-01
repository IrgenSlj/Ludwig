//! Motions: exact where their numbers are (quarter turns, axis mirrors, fixed points), lengths times the scale, arcs
//! turned round by a mirror, closed paths kept closed, and a motion that breaks a curve refused.

use crate::common::p;
use ludwig_math::angle::degree;
use ludwig_math::tol::{EXTENT, Tol};
use ludwig_math::vec::{Dir2, Point2, Vec2};
use ludwig_plane::curve::{Arc, Circle, Curve, Refusal, Seg};
use ludwig_plane::path::{Path, Refused, Span};
use ludwig_plane::place::Motion;
use proptest::prelude::*;

const TOL: Tol = Tol::RESOLUTION;

fn bits(p: Point2) -> (u64, u64) {
    (p.x.to_bits(), p.y.to_bits())
}

#[test]
fn quarter_turns_about_the_origin_swap_and_negate() {
    assert_eq!(degree(90), Dir2::Y);
    let quarter = Motion::turned(Point2::ORIGIN, degree(90));
    let q = p(0.1 + 0.2, -4200.0000001);
    assert_eq!(bits(quarter.point(q)), bits(p(4200.0000001, 0.1 + 0.2)));
    let round = (0..4).fold(q, |at, _| quarter.point(at));
    assert_eq!(bits(round), bits(q), "four quarter turns come back to the bit");
    let flip = Motion::mirrored(Point2::ORIGIN, p(0.0, 3.0), TOL).unwrap();
    assert_eq!(bits(flip.point(q)), bits(p(-(0.1 + 0.2), -4200.0000001)));
}

#[test]
fn the_fixed_point_and_an_axis_mirrors_line_stay_put_to_the_bit() {
    let about = p(1234.567, -89.01);
    for deg in [37, 90, 180, 271] {
        assert_eq!(bits(Motion::turned(about, degree(deg)).point(about)), bits(about), "{deg}°");
    }
    assert_eq!(bits(Motion::scaled(about, 0.3).unwrap().point(about)), bits(about));
    let slanted = Motion::mirrored(about, p(3.3, 7.9), TOL).unwrap();
    assert_eq!(bits(slanted.point(about)), bits(about));
    let level = Motion::mirrored(p(0.1, 0.3), p(5.7, 0.3), TOL).unwrap();
    let upright = Motion::mirrored(p(0.7, 0.1), p(0.7, -9.3), TOL).unwrap();
    for x in [0.1 + 0.2, -77.7, 4200.0000001] {
        assert_eq!(bits(level.point(p(x, 0.3))), bits(p(x, 0.3)));
        assert_eq!(bits(upright.point(p(0.7, x))), bits(p(0.7, x)));
    }
}

#[test]
fn horizontal_and_vertical_stay_so_under_quarter_turns_and_axis_mirrors() {
    let (a, b) = (p(0.1, 0.3), p(7.7, 0.3));
    for m in [
        Motion::turned(p(1.1, 2.3), degree(90)),
        Motion::turned(p(-5.5, 0.7), degree(270)),
        Motion::mirrored(p(0.7, 0.1), p(0.7, -9.3), TOL).unwrap(),
        Motion::mirrored(p(0.5, 0.25), p(2.5, 2.25), TOL).unwrap(),
    ] {
        let (a2, b2) = (m.point(a), m.point(b));
        assert!(a2.x == b2.x || a2.y == b2.y, "{m:?}: {a2:?} {b2:?}");
    }
}

#[test]
fn lengths_take_the_scale_and_a_mirror_turns_an_arc_round() {
    let arc = Curve::Arc(Arc::new(p(0.0, 0.0), p(10.0, 0.0), p(0.0, 10.0), true, TOL).unwrap());
    let grow = Motion::scaled(p(3.0, 4.0), 2.5).unwrap();
    let Curve::Arc(big) = grow.curve(&arc, TOL).unwrap() else { panic!() };
    assert!((big.radius() - 25.0).abs() < 1e-12 && (big.length() - arc.length() * 2.5).abs() < 1e-12);
    assert!(big.ccw() && !grow.mirrors());
    let flip = Motion::mirrored(p(0.0, 0.0), p(1.0, 1.0), TOL).unwrap();
    let Curve::Arc(back) = flip.curve(&arc, TOL).unwrap() else { panic!() };
    assert!(flip.mirrors() && !back.ccw());
    assert_eq!((back.start(), back.end()), (p(0.0, 10.0), p(10.0, 0.0)), "the 45° mirror swaps, exactly");
    assert!((back.sweep() + arc.length() / 10.0).abs() < 1e-12, "clockwise now");
    let circle = Curve::Circle(Circle::new(p(1.0, 1.0), 4.0, TOL).unwrap());
    let Curve::Circle(c) = grow.curve(&circle, TOL).unwrap() else { panic!() };
    assert_eq!((c.radius(), c.center()), (10.0, p(-2.0, -3.5)));
    let seg = Curve::Seg(Seg::new(p(0.0, 0.0), p(3.0, 4.0), TOL).unwrap());
    assert!((Motion::turned(p(9.0, 9.0), degree(37)).curve(&seg, TOL).unwrap().length() - 5.0).abs() < 1e-12);
}

#[test]
fn a_similarity_maps_as_its_numbers_and_every_motion_but_a_mirror_gives_them_back() {
    let (a, b, by) = (0.6, 0.8, Vec2::new(-7.5, 2.25));
    let m = Motion::similar(a, b, by).unwrap();
    let q = p(3.0, -4.0);
    assert_eq!(bits(m.point(q)), bits(p(a * q.x - b * q.y + by.x, b * q.x + a * q.y + by.y)), "as a place applies");
    assert_eq!((m.scale(), m.mirrors()), (1.0, false));
    assert_eq!(m.as_similar(), Some((a, b, by)));
    assert_eq!(Motion::moved(by).as_similar(), Some((1.0, 0.0, by)), "a move is its own numbers, exactly");
    let c = p(10.0, 20.0);
    let turn = Motion::turned(c, degree(90));
    assert_eq!(turn.as_similar(), Some((0.0, 1.0, Vec2::new(30.0, 10.0))), "a quarter turn about a point, exactly");
    let grow = Motion::scaled(c, 2.0).unwrap();
    let (ga, gb, gt) = grow.as_similar().unwrap();
    let again = Motion::similar(ga, gb, gt).unwrap();
    assert_eq!(bits(again.point(q)), bits(grow.point(q)), "a power-of-two scale comes back to the bit");
    assert_eq!(Motion::mirrored(p(0.0, 0.0), p(1.0, 0.0), TOL).unwrap().as_similar(), None);
    assert_eq!(Motion::similar(0.0, 0.0, by), Err(Refusal::Degenerate));
    assert_eq!(Motion::similar(f64::NAN, 0.0, by), Err(Refusal::OutOfSpace));
    assert_eq!(Motion::similar(1.0, 0.0, Vec2::new(f64::INFINITY, 0.0)), Err(Refusal::OutOfSpace));
}

#[test]
fn a_flip_is_a_mirror_over_x_and_then_the_similarity() {
    let (a, b, by) = (0.6, 0.8, Vec2::new(-7.5, 2.25));
    let (m, same) = (Motion::flipped(2.0 * a, 2.0 * b, by).unwrap(), Motion::similar(2.0 * a, 2.0 * b, by).unwrap());
    for q in [p(3.0, -4.0), p(0.0, 0.0), p(-1.5, 2.0)] {
        assert_eq!(bits(m.point(q)), bits(same.point(p(q.x, -q.y))), "{q:?}");
    }
    assert_eq!((m.scale(), m.mirrors(), m.as_similar()), (2.0, true, None));
    let over = Motion::mirrored(p(0.0, 3.0), p(1.0, 3.0), TOL).unwrap();
    let flip = Motion::flipped(1.0, 0.0, Vec2::new(0.0, 6.0)).unwrap();
    assert_eq!(bits(flip.point(p(0.1, 0.25))), bits(over.point(p(0.1, 0.25))), "a mirror over a level line");
    assert_eq!(Motion::flipped(0.0, 0.0, by), Err(Refusal::Degenerate));
}

/// A room's outline with a door swing, closed on its start.
fn room() -> Path {
    let start = p(0.1 + 0.2, -0.0);
    let spans = [
        Span::Line { to: p(4200.0000001, 0.3) },
        Span::Line { to: p(4200.0000001, 3150.7) },
        Span::Arc { center: p(3300.0000001, 3150.7), to: p(3300.0000001, 4050.7000002), ccw: true },
        Span::Line { to: start },
    ];
    Path::new(start, &spans, TOL).unwrap()
}

#[test]
fn a_closed_path_stays_closed_to_the_bit() {
    let room = room();
    for m in [
        Motion::moved(Vec2::new(-0.7, 1e6 + 0.1)),
        Motion::turned(p(17.3, -2.9), degree(37)),
        Motion::scaled(p(100.0, 100.0), 0.3).unwrap(),
        Motion::mirrored(p(0.1, 0.2), p(3.3, 7.9), TOL).unwrap(),
    ] {
        let moved = m.path(&room, TOL).unwrap();
        assert!(moved.closed(), "{m:?}");
        assert_eq!(moved.curves().len(), 4);
        let arcs: Vec<bool> =
            moved.spans().filter_map(|s| if let Span::Arc { ccw, .. } = s { Some(ccw) } else { None }).collect();
        assert_eq!(arcs, [!m.mirrors()]);
    }
}

#[test]
fn a_motion_that_breaks_a_curve_is_refused() {
    for k in [0.0, -1.0] {
        assert_eq!(Motion::scaled(Point2::ORIGIN, k), Err(Refusal::Degenerate));
    }
    for k in [f64::NAN, f64::INFINITY] {
        assert_eq!(Motion::scaled(Point2::ORIGIN, k), Err(Refusal::OutOfSpace));
    }
    assert_eq!(Motion::mirrored(p(1.0, 1.0), p(1.0, 1.0 + 1e-7), TOL), Err(Refusal::Degenerate));
    let tiny = Motion::scaled(Point2::ORIGIN, 1e-10).unwrap();
    assert_eq!(tiny.path(&room(), TOL), Err(Refused { span: 0, why: Refusal::Degenerate }), "the first span shrunk");
    let away = Motion::moved(Vec2::new(EXTENT, 0.0));
    assert_eq!(away.path(&room(), TOL), Err(Refused { span: 0, why: Refusal::OutOfSpace }));
}

proptest! {
    /// A turn keeps distances and a mirror applied twice comes back, within 1e-8 mm over 2e6 mm (a hundredth of the
    /// resolution).
    #[test]
    fn turns_keep_distances_and_mirrors_undo(
        ax in -1e6f64..1e6, ay in -1e6f64..1e6, bx in -1e6f64..1e6, by in -1e6f64..1e6,
        cx in -1e6f64..1e6, cy in -1e6f64..1e6, deg in 0i32..360, ex in -1e3f64..1e3, ey in -1e3f64..1e3,
    ) {
        let (a, b, c) = (p(ax, ay), p(bx, by), p(cx, cy));
        let turn = Motion::turned(c, degree(deg));
        prop_assert!((turn.point(a).distance(turn.point(b)) - a.distance(b)).abs() < 1e-8);
        if let Ok(m) = Motion::mirrored(c, c + Vec2::new(ex, ey), TOL) {
            prop_assert!(m.point(m.point(a)).distance(a) < 1e-8);
        }
    }
}
