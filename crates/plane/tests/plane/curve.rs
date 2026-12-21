//! Curves: closed-form values, exact ends, boxes over every quadrant crossing, and each refusal.

use ludwig_math::angle::degree;
use ludwig_math::tol::{EXTENT, Tol};
use ludwig_math::vec::{Point2, Vec2};
use ludwig_plane::curve::{Arc, Circle, Curve, Refusal, Seg};
use proptest::prelude::*;
use std::f64::consts::{FRAC_1_SQRT_2, PI, TAU};

const T: Tol = Tol::RESOLUTION;

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn close(a: Point2, b: Point2) -> bool {
    a.distance(b) < 1e-9
}

/// The point at `deg` degrees on the circle about `c` of radius `r`, from K0's exact degree table.
fn on(c: Point2, r: f64, deg: i32) -> Point2 {
    c + degree(deg).vec() * r
}

#[test]
fn segment_closed_form() {
    let s = Seg::new(p(1.0, 2.0), p(4.0, 6.0), T).unwrap();
    assert_eq!(s.length(), 5.0);
    assert_eq!(s.at(0.5), p(2.5, 4.0));
    let d = s.tangent(0.3);
    assert_eq!((d.x(), d.y()), (0.6, 0.8));
    let b = s.bbox();
    assert_eq!((b.min, b.max), (p(1.0, 2.0), p(4.0, 6.0)));
}

#[test]
fn ends_come_back_exactly() {
    let (a, b) = (p(0.1, 0.2), p(0.7, 0.3));
    let s = Seg::new(a, b, T).unwrap();
    assert_eq!((s.at(0.0), s.at(1.0), s.at(-2.0), s.at(7.0)), (a, b, a, b));

    let c = p(-3.25, 11.5);
    let (start, end) = (on(c, 1000.0, 10), on(c, 1000.0, 247));
    let arc = Arc::new(c, start, end, true, T).unwrap();
    assert_eq!((arc.at(0.0), arc.at(1.0)), (start, end));
    let back = arc.reversed();
    assert_eq!((back.at(0.0), back.at(1.0)), (end, start));
    assert_eq!(back.reversed(), arc);
}

#[test]
fn arc_closed_form() {
    let c = p(10.0, 20.0);
    let quarter = Arc::new(c, p(15.0, 20.0), p(10.0, 25.0), true, T).unwrap();
    assert!((quarter.sweep() - PI / 2.0).abs() < 1e-15);
    assert!((quarter.length() - 2.5 * PI).abs() < 1e-12);
    assert!(close(quarter.at(0.5), p(10.0 + 5.0 * FRAC_1_SQRT_2, 20.0 + 5.0 * FRAC_1_SQRT_2)));
    let (t0, t1) = (quarter.tangent(0.0), quarter.tangent(1.0));
    assert!((t0.y() - 1.0).abs() < 1e-15 && (t1.x() + 1.0).abs() < 1e-15);

    // The other way round: three quarters clockwise, leaving downward.
    let cw = Arc::new(c, p(15.0, 20.0), p(10.0, 25.0), false, T).unwrap();
    assert!((cw.sweep() + 1.5 * PI).abs() < 1e-15);
    assert!((cw.length() - 7.5 * PI).abs() < 1e-12);
    assert!((cw.tangent(0.0).y() + 1.0).abs() < 1e-15);
    assert!(close(cw.at(1.0 / 3.0), p(10.0, 15.0)));
}

#[test]
fn arc_boxes_take_each_quadrant_point_inside_the_sweep() {
    let (c, r) = (p(100.0, -50.0), 10.0);
    let k = 10.0 * FRAC_1_SQRT_2;
    let box_of = |from: i32, to: i32, ccw: bool| {
        let b = Arc::new(c, on(c, r, from), on(c, r, to), ccw, T).unwrap().bbox();
        [b.min.x - c.x, b.min.y - c.y, b.max.x - c.x, b.max.y - c.y]
    };
    let near = |got: [f64; 4], want: [f64; 4]| got.iter().zip(want).all(|(g, w)| (g - w).abs() < 1e-12);
    // Each quadrant point crossed counter-clockwise.
    assert!(near(box_of(-45, 45, true), [k, -k, r, k]));
    assert!(near(box_of(45, 135, true), [-k, k, k, r]));
    assert!(near(box_of(135, 225, true), [-r, -k, -k, k]));
    assert!(near(box_of(225, 315, true), [-k, -r, k, -k]));
    // The +x point crossed clockwise, and missed by the long way round.
    assert!(near(box_of(45, -45, false), [k, -k, r, k]));
    assert!(near(box_of(45, -45, true), [-r, -r, k, r]));
    // No quadrant point inside: the box of the ends alone.
    let (lo, hi) = (r * degree(10).y(), r * degree(10).x());
    assert!(near(box_of(10, 80, true), [lo, lo, hi, hi]));
}

#[test]
fn circle_closed_form() {
    let c = Circle::new(p(-7.0, 3.0), 2.0, T).unwrap();
    assert_eq!(c.at(0.0), p(-5.0, 3.0));
    assert!(close(c.at(0.25), p(-7.0, 5.0)) && close(c.at(0.5), p(-9.0, 3.0)));
    assert_eq!(c.length(), 2.0 * TAU);
    let b = c.bbox();
    assert_eq!((b.min, b.max), (p(-9.0, 1.0), p(-5.0, 5.0)));
    assert!((c.tangent(0.0).y() - 1.0).abs() < 1e-15);
    assert_eq!(Curve::from(c).reversed(), Curve::from(c));
}

#[test]
fn refusals() {
    let o = p(0.0, 0.0);
    assert_eq!(Seg::new(o, o, T), Err(Refusal::Degenerate));
    assert_eq!(Seg::new(o, p(5e-7, 0.0), T), Err(Refusal::Degenerate));
    assert!(Seg::new(o, p(2e-6, 0.0), T).is_ok());
    assert_eq!(Seg::new(o, p(f64::NAN, 1.0), T), Err(Refusal::OutOfSpace));
    assert_eq!(Seg::new(o, p(EXTENT * 1.5, 1.0), T), Err(Refusal::OutOfSpace));

    let start = p(10.0, 0.0);
    assert_eq!(Arc::new(o, start, start, true, T), Err(Refusal::Degenerate));
    assert_eq!(Arc::new(start, start, p(0.0, 10.0), true, T), Err(Refusal::Degenerate));
    assert_eq!(Arc::new(o, start, p(0.0, 10.0 + 2e-6), true, T), Err(Refusal::OffCircle));
    assert!(Arc::new(o, start, p(0.0, 10.0 + 5e-7), true, T).is_ok());
    // Both ends inside model space, the bulge through +x outside it.
    let cx = EXTENT - 5.0;
    assert_eq!(Arc::new(p(cx, 0.0), p(cx, 20.0), p(cx, -20.0), false, T), Err(Refusal::OutOfSpace));
    assert!(Arc::new(p(cx, 0.0), p(cx, 20.0), p(cx, -20.0), true, T).is_ok());

    assert_eq!(Circle::new(o, 0.0, T), Err(Refusal::Degenerate));
    assert_eq!(Circle::new(o, -1.0, T), Err(Refusal::Degenerate));
    assert_eq!(Circle::new(o, f64::INFINITY, T), Err(Refusal::OutOfSpace));
    assert_eq!(Circle::new(p(cx, 0.0), 10.0, T), Err(Refusal::OutOfSpace));
    // A looser tolerance refuses more.
    let loose = Tol::new(0.01).unwrap();
    assert_eq!(Seg::new(o, p(0.005, 0.0), loose), Err(Refusal::Degenerate));
}

#[test]
fn reversal_runs_the_same_points_backwards() {
    let s = Curve::from(Seg::new(p(0.0, 0.0), p(3.0, 1.0), T).unwrap());
    let a = Curve::from(Arc::new(p(1.0, 1.0), p(4.0, 1.0), on(p(1.0, 1.0), 3.0, 200), false, T).unwrap());
    for c in [s, a] {
        let r = c.reversed();
        assert_eq!((r.at(0.0), r.at(1.0)), (c.at(1.0), c.at(0.0)));
        assert!((r.length() - c.length()).abs() < 1e-12);
        for t in [0.1, 0.5, 0.77] {
            assert!(close(r.at(t), c.at(1.0 - t)));
            assert!((r.tangent(t).vec() + c.tangent(1.0 - t).vec()).length() < 1e-12);
        }
    }
}

proptest! {
    /// Every point of an arc is on its circle and inside its box, and its length is `r·|θ|`.
    #[test]
    fn arc_points_lie_on_the_circle_and_in_the_box(
        cx in -1e4..1e4f64, cy in -1e4..1e4f64, r in 0.01..5e3f64,
        a0 in 0.0..TAU, sweep in 0.01..(TAU - 0.01), ccw: bool, t in 0.0..=1.0f64,
    ) {
        let c = p(cx, cy);
        let a1 = if ccw { a0 + sweep } else { a0 - sweep };
        let at = |a: f64| c + Vec2::new(a.cos(), a.sin()) * r;
        let arc = Arc::new(c, at(a0), at(a1), ccw, T).unwrap();
        let q = arc.at(t);
        prop_assert!((q.distance(c) - r).abs() < 1e-9 * r.max(1.0));
        prop_assert!(arc.bbox().contains(q, T));
        prop_assert!((arc.length() - r * sweep).abs() < 1e-9 * r.max(1.0));
    }
}
