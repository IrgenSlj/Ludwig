//! Random curves for the property tests.

use ludwig_math::tol::Tol;
use ludwig_math::vec::{Point2, Vec2};
use ludwig_plane::curve::{Arc, Circle, Curve, Seg};
use proptest::prelude::*;
use std::f64::consts::TAU;

const T: Tol = Tol::RESOLUTION;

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
