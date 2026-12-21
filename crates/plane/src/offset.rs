//! Offsets: the curve at a distance to one side of another, a segment parallel and an arc concentric.
//!
//! A distance is measured to the left of the way the curve runs, so a negative one lies on its right. Run backwards on
//! the other side a curve has the same offset, to the bit.

use crate::curve::{Arc, Circle, Curve, Refusal, Seg};
use ludwig_math::tol::Tol;
use ludwig_math::vec::Dir2;
use std::f64::consts::PI;

/// Why a curve has no offset at a distance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// Nothing is left of it: an arc or a circle on its inner side, at or past its radius or shorter than the tolerance.
    Collapsed,
    /// The offset is not a curve the plane keeps.
    Refused(Refusal),
}

impl From<Refusal> for Fault {
    fn from(why: Refusal) -> Self {
        Self::Refused(why)
    }
}

/// The curve `d` mm to the left of `c`, or to its right when `d` is negative; it runs the same way.
pub fn curve(c: &Curve, d: f64, tol: Tol) -> Result<Curve, Fault> {
    if !d.is_finite() {
        return Err(Refusal::OutOfSpace.into());
    }
    if d == 0.0 {
        return Ok(*c);
    }
    match c {
        Curve::Seg(s) => {
            let across = s.tangent(0.0).perp() * d;
            Ok(Seg::new(s.a() + across, s.b() + across, tol)?.into())
        }
        Curve::Arc(a) => {
            // The left of a counter-clockwise arc is its inner side. Each end moves along its own ray, so neither end is
            // worked out from the other and the arc is the same from both.
            let out = if a.ccw() { -d } else { d };
            let ends = [a.start(), a.end()];
            if ends.iter().any(|p| p.distance(a.center()) + out <= tol.mm()) {
                return Err(Fault::Collapsed);
            }
            let [start, end] = ends.map(|p| p + Dir2::new(p - a.center()).expect("a radius has a direction") * out);
            match Arc::new(a.center(), start, end, a.ccw(), tol) {
                // The ends meet: nothing is left of a short arc, while a nearly whole one has only closed its gap.
                Err(Refusal::Degenerate) if a.sweep().abs() < PI => Err(Fault::Collapsed),
                made => Ok(made?.into()),
            }
        }
        Curve::Circle(c) => {
            let radius = c.radius() - d;
            if radius <= tol.mm() {
                return Err(Fault::Collapsed);
            }
            Ok(Circle::new(c.center(), radius, tol)?.into())
        }
    }
}
