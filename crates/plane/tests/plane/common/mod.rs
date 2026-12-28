//! Points and curves for the plane tests, and random curves for the property tests.

use ludwig_math::tol::Tol;
use ludwig_math::vec::{Point2, Vec2};
use ludwig_plane::curve::{Arc, Circle, Curve, Seg};
use proptest::prelude::*;
use std::f64::consts::TAU;

const T: Tol = Tol::RESOLUTION;

pub fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

pub fn seg(a: Point2, b: Point2) -> Curve {
    Seg::new(a, b, T).unwrap().into()
}

pub fn seg_xy(a: (f64, f64), b: (f64, f64)) -> Curve {
    seg(p(a.0, a.1), p(b.0, b.1))
}

pub fn circle(center: Point2, radius: f64) -> Curve {
    Circle::new(center, radius, T).unwrap().into()
}

pub fn circle_xy(center: (f64, f64), radius: f64) -> Curve {
    circle(p(center.0, center.1), radius)
}

pub fn ccw_arc(center: Point2, a: Point2, b: Point2) -> Curve {
    Arc::new(center, a, b, true, T).unwrap().into()
}

fn arc_of(c: Point2, r: f64, a0: f64, sweep: f64, ccw: bool) -> Arc {
    let at = |a: f64| c + Vec2::new(a.cos(), a.sin()) * r;
    let a1 = if ccw { a0 + sweep } else { a0 - sweep };
    Arc::new(c, at(a0), at(a1), ccw, T).unwrap()
}

/// A segment, arc or circle inside a 20 m square, with radii up to 5 m.
pub fn any_curve() -> impl Strategy<Value = Curve> {
    let xy = || (-1e4..1e4f64, -1e4..1e4f64).prop_map(|(x, y)| Point2::new(x, y));
    prop_oneof![
        (xy(), xy()).prop_filter_map("long enough", |(a, b)| Seg::new(a, b, T).ok().map(Curve::from)),
        (xy(), 0.01..5e3f64, 0.0..TAU, 0.01..(TAU - 0.01), any::<bool>())
            .prop_map(|(c, r, a0, sw, ccw)| Curve::from(arc_of(c, r, a0, sw, ccw))),
        (xy(), 0.01..5e3f64).prop_map(|(c, r)| Curve::from(Circle::new(c, r, T).unwrap())),
    ]
}
