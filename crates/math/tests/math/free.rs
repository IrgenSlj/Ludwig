//! Pieces of ellipses and cubics: known shapes, then what must hold for any of them against a dense walk along the curve.

use ludwig_math::area::{Span, loop_crossings, loop_extent, loop_moments, loop_winding};
use ludwig_math::curve::Refusal;
use ludwig_math::free::{Free, Way};
use ludwig_math::num::{cos, sin};
use ludwig_math::tol::Tol;
use ludwig_math::vec::{Dir2, Point2, Vec2};
use proptest::prelude::*;
use std::f64::consts::{PI, TAU};

const T: Tol = Tol::RESOLUTION;

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn ellipse(center: Point2, long: Vec2, ratio: f64, from: f64, sweep: f64) -> Free {
    let at = |a: f64| center + long * cos(a) + long.perp() * (ratio * sin(a));
    Free::new(at(from), Way::Ellipse { center, long, ratio, ccw: sweep > 0.0 }, at(from + sweep), T).unwrap()
}

fn cubic(points: [Point2; 4]) -> Free {
    Free::new(points[0], Way::Cubic { a: points[1], b: points[2] }, points[3], T).unwrap()
}

/// The tolerance says how far off the curve an end may lie, not how near to each other the two may be.
#[test]
fn a_short_piece_has_an_area_within_a_wide_tolerance() {
    let long = Vec2::new(5.0, 0.0);
    let piece = ellipse(p(10.0, 5.0), long, 0.6, 1.0, 0.1);
    let spans = [Span::Free { way: piece.way() }, Span::Line];
    let m = loop_moments(&[piece.start(), piece.end()], &spans, Tol::new(1.0).unwrap()).unwrap();
    assert!((m.area - 0.5 * 15.0 * (0.1 - sin(0.1))).abs() < 1e-14, "{m:?}");
}

#[test]
fn half_an_ellipse_is_known_by_its_axes() {
    let half = ellipse(p(10.0, 5.0), Vec2::new(5.0, 0.0), 0.6, 0.0, PI);
    assert_eq!(half.at(0.0), p(15.0, 5.0));
    assert!(half.at(0.5).distance(p(10.0, 8.0)) < 1e-12);
    let b = half.bbox();
    assert!(b.min.distance(p(5.0, 5.0)) < 1e-12 && b.max.distance(p(15.0, 8.0)) < 1e-12);
    // Half the way round an ellipse of 5 and 3, by its series: 25.526998863398...
    assert!((half.length() - 25.526_998_863_398_13 / 2.0).abs() < 1e-11, "{}", half.length());
    assert!((half.along(half.length() / 2.0) - 0.5).abs() < 1e-12);
    let (t, at) = half.nearest(p(10.0, 30.0));
    assert!((t - 0.5).abs() < 1e-9 && at.distance(p(10.0, 8.0)) < 1e-9);
    assert_eq!(half.nearest(p(40.0, 2.0)), (0.0, p(15.0, 5.0)));
}

#[test]
fn an_ellipse_as_wide_as_long_is_a_circle() {
    let turn = ellipse(p(-3.0, 2.0), Vec2::new(3.0, 4.0), 1.0, 0.4, -1.5);
    assert!((turn.length() - 7.5).abs() < 1e-12);
    assert!((turn.at(0.3).distance(p(-3.0, 2.0)) - 5.0).abs() < 1e-14);
}

#[test]
fn a_cubic_with_its_points_evenly_on_a_line_is_that_line() {
    let line = cubic([p(0.0, 0.0), p(1.0, 1.0), p(2.0, 2.0), p(3.0, 3.0)]);
    assert!((line.length() - 18f64.sqrt()).abs() < 1e-13);
    assert!((line.nearest(p(2.0, 1.0)).0 - 0.5).abs() < 1e-14);
}

#[test]
fn a_curve_that_starts_from_rest_still_has_a_direction() {
    let c = cubic([p(0.0, 0.0), p(0.0, 0.0), p(5.0, 5.0), p(10.0, 0.0)]);
    let way = c.tangent(0.0);
    assert!((way.x() - way.y()).abs() < 1e-4 && way.x() > 0.7, "{way:?}");
}

#[test]
fn what_is_no_such_curve_is_refused() {
    let way = |ratio| Way::Ellipse { center: p(0.0, 0.0), long: Vec2::new(5.0, 0.0), ratio, ccw: true };
    let new = |start, way, end| Free::new(start, way, end, T).err();
    assert_eq!(new(p(5.0, 0.0), way(0.5), p(-5.0, 0.0)), None);
    assert_eq!(new(p(5.0, 0.0), way(0.5), p(0.0, 2.6)), Some(Refusal::OffCircle));
    assert_eq!(new(p(5.0, 0.0), way(0.5), p(0.0, 0.0)), Some(Refusal::OffCircle));
    assert_eq!(new(p(5.0, 0.0), way(0.0), p(-5.0, 0.0)), Some(Refusal::Degenerate));
    assert_eq!(new(p(5.0, 0.0), way(f64::NAN), p(-5.0, 0.0)), Some(Refusal::Degenerate));
    assert_eq!(new(p(5.0, 0.0), way(0.5), p(5.0, 0.0)), Some(Refusal::Degenerate));
    let far = Way::Cubic { a: p(2e7, 0.0), b: p(0.0, 0.0) };
    assert_eq!(new(p(0.0, 0.0), far, p(1.0, 0.0)), Some(Refusal::OutOfSpace));
}

#[test]
fn a_cubic_that_crosses_itself_says_where() {
    let c = cubic([p(0.0, 0.0), p(20.0, 10.0), p(-10.0, 10.0), p(10.0, 0.0)]);
    let [s, t] = c.crossing().unwrap();
    assert!(c.at(s).distance(c.at(t)) < 1e-12 && (s + t - 1.0).abs() < 1e-12 && t - s > 0.5);
    assert_eq!(cubic([p(0.0, 0.0), p(2.0, 10.0), p(8.0, 10.0), p(10.0, 0.0)]).crossing(), None);
    assert_eq!(cubic([p(0.0, 0.0), p(1.0, 1.0), p(2.0, 2.0), p(3.0, 3.0)]).crossing(), None);
}

#[test]
fn an_ellipse_bends_most_at_its_long_ends() {
    let half = ellipse(p(1.0, 2.0), Vec2::new(5.0, 0.0), 0.6, 0.0, PI);
    assert!((half.bend(0.0) - 5.0 / 9.0).abs() < 1e-14 && (half.bend(0.5) - 3.0 / 25.0).abs() < 1e-14);
    assert!((half.reversed().bend(0.5) + 3.0 / 25.0).abs() < 1e-14);
}

fn any_point() -> impl Strategy<Value = Point2> {
    (-1000.0..1000.0, -1000.0..1000.0).prop_map(|(x, y)| p(x, y))
}

pub fn any_free() -> impl Strategy<Value = Free> {
    let round = (any_point(), any_point(), 0.02..1.0f64, 0.0..TAU, 0.05..6.2f64, any::<bool>())
        .prop_filter("an axis has a length", |(_, long, ..)| long.to_vec().length() > 1.0)
        .prop_map(|(center, long, ratio, from, sweep, ccw)| {
            ellipse(center, long.to_vec(), ratio, from, if ccw { sweep } else { -sweep })
        });
    let bent = [any_point(), any_point(), any_point(), any_point()]
        .prop_filter("its ends lie apart", |q| q[0].distance(q[3]) > 1.0)
        .prop_map(cubic);
    prop_oneof![round, bent]
}

/// The loop of a curve and its chord, and the polygon of a walk along it.
fn closed(c: &Free) -> ([Point2; 2], [Span; 2], Vec<Point2>) {
    ([c.start(), c.end()], [Span::Free { way: c.way() }, Span::Line], walk(c).collect())
}

#[test]
fn an_ellipse_has_the_area_of_its_axes() {
    let (center, long) = (p(700.0, -40.0), Vec2::new(30.0, 40.0));
    let half = Span::Free { way: Way::Ellipse { center, long, ratio: 0.3, ccw: true } };
    let m = loop_moments(&[center + long, center - long], &[half, half], T).unwrap();
    assert!((m.area - PI * 50.0 * 15.0).abs() < 1e-10);
    assert!(m.centroid().unwrap().distance(center) < 1e-11);
}

const WALK: u32 = 4000;

fn walk(c: &Free) -> impl Iterator<Item = Point2> + '_ {
    (0..=WALK).map(|k| c.at(f64::from(k) / f64::from(WALK)))
}

proptest! {
    #[test]
    fn a_loop_measures_as_the_polygon_of_a_walk(c in any_free()) {
        let (points, spans, walked) = closed(&c);
        let m = loop_moments(&points, &spans, T).unwrap();
        let lines = vec![Span::Line; walked.len()];
        let polygon = loop_moments(&walked, &lines, T).unwrap();
        let size = c.length() * c.length();
        prop_assert!((m.area - polygon.area).abs() < 2e-6 * size, "{} against {}", m.area, polygon.area);
        prop_assert!((m.moment - polygon.moment).length() < 2e-6 * size * c.length());
    }

    #[test]
    fn a_loop_winds_and_is_crossed_as_that_polygon(c in any_free(), q in any_point(), turn in 0.0..TAU) {
        let (points, spans, walked) = closed(&c);
        let lines = vec![Span::Line; walked.len()];
        if c.nearest(q).1.distance(q) > 1.0 {
            prop_assert_eq!(loop_winding(&points, &spans, q), loop_winding(&walked, &lines, q));
        }
        let way = Dir2::new(Vec2::new(cos(turn), sin(turn))).unwrap();
        let (low, high) = loop_extent(&points, &spans, way).unwrap();
        let (l, h) = loop_extent(&walked, &lines, way).unwrap();
        prop_assert!(low <= l + 1e-9 && high >= h - 1e-9 && l - low < 0.1 && high - h < 0.1);
        let height = q.to_vec().dot(way.perp().vec());
        let [mut exact, mut near] = [vec![], vec![]];
        loop_crossings(&points, &spans, way, height, &mut exact);
        loop_crossings(&walked, &lines, way, height, &mut near);
        prop_assert!(exact.len().is_multiple_of(2));
        for x in &exact {
            // A crossing lies on the loop, and the walk has it too unless it only grazes the line.
            let at = Point2::ORIGIN + way.vec() * *x + way.perp().vec() * height;
            let chord = Vec2::new(c.end().x - c.start().x, c.end().y - c.start().y);
            let on_chord = (at - c.start()).cross(chord).abs() < 1e-7 * chord.length();
            prop_assert!(on_chord || c.nearest(at).1.distance(at) < 1e-7);
        }
        if exact.len() != near.len() {
            prop_assert!(exact.len().abs_diff(near.len()) == 2);
        }
    }

    #[test]
    fn no_point_is_nearer_than_the_nearest(c in any_free(), q in any_point()) {
        let (t, at) = c.nearest(q);
        prop_assert_eq!(c.at(t), at);
        let best = walk(&c).map(|w| w.distance(q)).fold(f64::INFINITY, f64::min);
        prop_assert!(at.distance(q) <= best + 1e-9, "{} against {}", at.distance(q), best);
    }

    #[test]
    fn a_curve_that_comes_near_a_point_reaches_it(c in any_free(), q in any_point(), t in 0.0..1.0f64, off in 0.0..0.01f64) {
        let near = c.near();
        for q in [q, c.at(t) + Vec2::new(off, -off)] {
            let away = near.nearest(q).1.distance(q);
            prop_assert!(near.reaches(q, away + 1e-9), "{away}");
        }
    }

    #[test]
    fn a_point_of_the_curve_is_found_on_it(c in any_free(), t in 0.0..1.0f64) {
        prop_assert!(c.nearest(c.at(t)).1.distance(c.at(t)) < 1e-9);
    }

    #[test]
    fn lines_from_a_point_meet_it_square_or_touch_it(c in any_free(), q in any_point()) {
        for t in c.square_from(q) {
            prop_assert!((c.at(t) - q).dot(c.tangent(t).vec()).abs() < 1e-6);
        }
        for t in c.touched_from(q) {
            prop_assert!((c.at(t) - q).cross(c.tangent(t).vec()).abs() < 1e-6);
        }
        let (t, at) = c.nearest(q);
        if t > 0.0 && t < 1.0 {
            prop_assert!(c.square_from(q).iter().any(|&s| c.at(s).distance(at) < 1e-6));
        }
    }

    #[test]
    fn its_length_and_box_are_those_of_a_walk(c in any_free()) {
        let points: Vec<Point2> = walk(&c).collect();
        let long: f64 = points.windows(2).map(|w| w[0].distance(w[1])).sum();
        prop_assert!(long <= c.length() + 1e-7 && c.length() - long < 1e-4 * long, "{} against {long}", c.length());
        let b = c.bbox();
        prop_assert!(points.iter().all(|&q| b.contains(q, T)));
        let hull = c.hull();
        prop_assert!(points.iter().all(|&q| hull.contains(q, T)));
        for side in [b.min.x, b.max.x] {
            prop_assert!(points.iter().any(|q| (q.x - side).abs() < 1e-1));
        }
    }

    #[test]
    fn it_leaves_the_way_it_points(c in any_free(), t in 0.001..0.999f64) {
        let ahead = (c.at(t + 1e-7) - c.at(t - 1e-7)) * 5e6;
        prop_assert!((ahead - c.speed(t)).length() < 1e-2 + 1e-4 * c.speed(t).length());
        if c.speed(t).length() > 1.0 {
            prop_assert!(c.tangent(t).vec().cross(c.speed(t)).abs() < 1e-9 * c.speed(t).length());
        }
    }

    #[test]
    fn a_piece_keeps_an_even_share_of_the_parameter(c in any_free(), t in 0.1..0.9f64, s in 0.0..1.0f64) {
        let Ok((one, two)) = c.split(t, T) else { return Ok(()) };
        prop_assert_eq!(one.end(), two.start());
        prop_assert!(one.at(s).distance(c.at(t * s)) < 1e-9);
        prop_assert!(two.at(s).distance(c.at(t + (1.0 - t) * s)) < 1e-9);
        prop_assert!((one.length() + two.length() - c.length()).abs() < 1e-7);
        prop_assert!((c.length_to(t) - one.length()).abs() < 1e-7);
        prop_assert!(c.reversed().at(1.0 - s).distance(c.at(s)) < 1e-9);
    }
}
