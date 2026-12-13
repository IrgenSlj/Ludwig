//! Nearest points, points on a curve, and splits: each decided edge case, then the properties on random input.

use ludwig_math::angle::degree;
use ludwig_math::tol::Tol;
use ludwig_math::vec::{Point2, Vec2};
use ludwig_plane::curve::{Arc, Circle, Curve, Refusal, Seg};
use proptest::prelude::*;
use std::f64::consts::{PI, TAU};

const T: Tol = Tol::RESOLUTION;

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn on(c: Point2, r: f64, deg: i32) -> Point2 {
    c + degree(deg).vec() * r
}

#[test]
fn segment_foot_clamps_to_the_exact_ends() {
    let (a, b) = (p(0.1, 0.2), p(10.7, 3.3));
    let s = Seg::new(a, b, T).unwrap();
    assert_eq!(s.nearest(p(-50.0, 0.0)), Some((0.0, a)));
    assert_eq!(s.nearest(p(90.0, 40.0)), Some((1.0, b)));
    let s = Seg::new(p(0.0, 0.0), p(10.0, 0.0), T).unwrap();
    assert_eq!(s.nearest(p(2.5, 7.0)), Some((0.25, p(2.5, 0.0))));
}

#[test]
fn arc_nearest_inside_the_sweep_and_in_its_gap() {
    let c = p(5.0, 5.0);
    // A quarter counter-clockwise from 0° to 90°.
    let arc = Arc::new(c, on(c, 10.0, 0), on(c, 10.0, 90), true, T).unwrap();
    let (t, q) = arc.nearest(on(c, 30.0, 30)).unwrap();
    assert!((t - 1.0 / 3.0).abs() < 1e-15 && q.distance(on(c, 10.0, 30)) < 1e-12);
    // In the gap: the nearer end, exactly.
    assert_eq!(arc.nearest(on(c, 3.0, 250)), Some((0.0, arc.start())));
    assert_eq!(arc.nearest(on(c, 3.0, 200)), Some((1.0, arc.end())));
    // A tie, mirror-exact about the gap's bisector (+x): the start.
    let left = Arc::new(p(0.0, 0.0), p(0.0, 10.0), p(0.0, -10.0), true, T).unwrap();
    assert_eq!(left.nearest(p(3.0, 0.0)), Some((0.0, left.start())));
    // The same arc run clockwise from 90° to 0° measures from its own start.
    let (t, _) = arc.reversed().nearest(on(c, 30.0, 30)).unwrap();
    assert!((t - 2.0 / 3.0).abs() < 1e-15);
}

#[test]
fn from_the_centre_every_point_is_nearest() {
    let c = p(-2.0, 7.0);
    let circle = Circle::new(c, 4.0, T).unwrap();
    let arc = Arc::new(c, on(c, 4.0, 10), on(c, 4.0, 100), true, T).unwrap();
    assert_eq!(circle.nearest(c), None);
    assert_eq!(arc.nearest(c), None);
    assert_eq!(Curve::from(circle).point_on(c, Tol::new(1.0).unwrap()), None);
    // A hair off the centre the answer is unique again.
    assert!(circle.nearest(c + Vec2::new(0.0, 1e-9)).is_some());
}

#[test]
fn circle_nearest_reads_turns_from_plus_x() {
    let c = Circle::new(p(0.0, 0.0), 2.0, T).unwrap();
    assert_eq!(c.nearest(p(5.0, 0.0)), Some((0.0, p(2.0, 0.0))));
    // A turn of −0 (a −0 coordinate, or a clockwise arc's flipped sign) still reads as +0.
    let (t, _) = c.nearest(p(5.0, -0.0)).unwrap();
    assert!(t.is_sign_positive());
    let cw = Arc::new(p(0.0, 0.0), p(-2.0, 0.0), p(0.0, 2.0), false, T).unwrap();
    assert!(cw.nearest(p(-7.0, 0.0)).unwrap().0.is_sign_positive());
    let (t, q) = c.nearest(p(0.0, -3.0)).unwrap();
    assert!((t - 0.75).abs() < 1e-15 && q.distance(p(0.0, -2.0)) < 1e-15);
}

#[test]
fn point_on_within_the_tolerance() {
    let s = Curve::from(Seg::new(p(0.0, 0.0), p(10.0, 0.0), T).unwrap());
    let tol = Tol::new(0.01).unwrap();
    assert_eq!(s.point_on(p(4.0, 0.005), tol), Some(0.4));
    assert_eq!(s.point_on(p(4.0, 0.02), tol), None);
    assert_eq!(s.point_on(p(10.005, 0.0), tol), Some(1.0));
    let arc = Curve::from(Arc::new(p(0.0, 0.0), p(5.0, 0.0), p(0.0, 5.0), true, T).unwrap());
    assert_eq!(arc.point_on(p(0.0, 5.0 + 5e-7), T), Some(1.0));
    assert_eq!(arc.point_on(p(-5.0, 0.0), T), None);
}

#[test]
fn split_refuses_a_piece_too_short() {
    let s = Seg::new(p(0.0, 0.0), p(1.0, 0.0), T).unwrap();
    assert_eq!(s.split(0.0, T), Err(Refusal::Degenerate));
    assert_eq!(s.split(1.0 - 1e-7, T), Err(Refusal::Degenerate));
    assert!(s.split(1e-5, T).is_ok());
    let arc = Arc::new(p(0.0, 0.0), p(1.0, 0.0), p(0.0, 1.0), true, T).unwrap();
    assert_eq!(arc.split(1.0, T), Err(Refusal::Degenerate));
}

#[test]
fn a_circle_opens_at_two_places() {
    let c = Circle::new(p(1.0, 1.0), 3.0, T).unwrap();
    let wrap = c.arc(0.75, 0.25, T).unwrap();
    assert!(wrap.ccw() && (wrap.sweep() - PI).abs() < 1e-12);
    assert!(wrap.nearest(p(10.0, 1.0)).unwrap().1.distance(p(4.0, 1.0)) < 1e-12);
    let next = c.arc(0.25, 0.6, T).unwrap();
    assert_eq!(wrap.end(), next.start());
    assert_eq!(c.arc(0.3, 0.3, T), Err(Refusal::Degenerate));
}

fn arc_of(cx: f64, cy: f64, r: f64, a0: f64, sweep: f64, ccw: bool) -> Arc {
    let c = p(cx, cy);
    let at = |a: f64| c + Vec2::new(a.cos(), a.sin()) * r;
    let a1 = if ccw { a0 + sweep } else { a0 - sweep };
    Arc::new(c, at(a0), at(a1), ccw, T).unwrap()
}

fn any_curve() -> impl Strategy<Value = Curve> {
    let xy = || -1e4..1e4f64;
    prop_oneof![
        (xy(), xy(), xy(), xy()).prop_filter_map("long enough", |(ax, ay, bx, by)| {
            Seg::new(p(ax, ay), p(bx, by), T).ok().map(Curve::from)
        }),
        (xy(), xy(), 0.01..5e3f64, 0.0..TAU, 0.01..(TAU - 0.01), any::<bool>())
            .prop_map(|(cx, cy, r, a0, sw, ccw)| Curve::from(arc_of(cx, cy, r, a0, sw, ccw))),
        (xy(), xy(), 0.01..5e3f64).prop_map(|(cx, cy, r)| Curve::from(Circle::new(p(cx, cy), r, T).unwrap())),
    ]
}

proptest! {
    /// The nearest point is the point at its parameter, and no point along the curve is nearer.
    #[test]
    fn nearest_is_nearest(c in any_curve(), x in -2e4..2e4f64, y in -2e4..2e4f64) {
        let q = p(x, y);
        let (t, at) = c.nearest(q).unwrap();
        prop_assert!(c.at(t).distance(at) < 1e-9);
        let d = q.distance(at);
        let slack = 1e-9 * (1.0 + d + c.length());
        for i in 0..=64 {
            prop_assert!(q.distance(c.at(f64::from(i) / 64.0)) >= d - slack);
        }
    }

    /// Split pieces keep the ends exactly, share the split point exactly, and keep the length.
    #[test]
    fn split_pieces_join(c in any_curve(), t in 0.05..0.95f64) {
        let (first, second, whole) = match c {
            Curve::Seg(s) => {
                let (a, b) = s.split(t, T).unwrap();
                (Curve::from(a), Curve::from(b), c)
            }
            Curve::Arc(s) => {
                let (a, b) = s.split(t, T).unwrap();
                (Curve::from(a), Curve::from(b), c)
            }
            Curve::Circle(s) => (Curve::from(s.arc(0.0, t, T).unwrap()), Curve::from(s.arc(t, 1.0, T).unwrap()), c),
        };
        prop_assert_eq!(first.at(1.0), second.at(0.0));
        if let Curve::Circle(_) = whole {
            prop_assert!(second.at(1.0).distance(first.at(0.0)) < 1e-9);
        } else {
            prop_assert_eq!((first.at(0.0), second.at(1.0)), (whole.at(0.0), whole.at(1.0)));
        }
        let sum = first.length() + second.length();
        prop_assert!((sum - whole.length()).abs() < 1e-9 * whole.length().max(1.0));
    }
}
