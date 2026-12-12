//! Materials for drawings, stage M1: section hatches.
//!
//! - [`angle`]: a family's direction from its angle in degrees, without platform trigonometry.
//! - [`pattern`]: patterns as line families, and the common hatch-pattern text format (with units and space).
//! - [`hatch`]: the exact clip of a pattern to a region with holes, giving dashes and dots in model units.
//! - [`catalogue`]: the section catalogue (metric, DIN 1356-1 practice), densities and hatch pens.
//!
//! A drafting pattern is measured in paper millimetres and scales with the drawing; a model pattern is measured in
//! model millimetres and stays fixed to the building. Geometry uses only `+ − × ÷ √`, so results match on every
//! target, wasm included. Depends on no crate.

#![forbid(unsafe_code)]

pub mod angle;
pub mod catalogue;
pub mod hatch;
pub mod pattern;

/// A point or vector, mm.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct P2 {
    pub x: f64,
    pub y: f64,
}

impl P2 {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
    pub fn plus(self, o: P2) -> P2 {
        P2::new(self.x + o.x, self.y + o.y)
    }
    pub fn minus(self, o: P2) -> P2 {
        P2::new(self.x - o.x, self.y - o.y)
    }
    pub fn scale(self, k: f64) -> P2 {
        P2::new(self.x * k, self.y * k)
    }
    pub fn dot(self, o: P2) -> f64 {
        self.x * o.x + self.y * o.y
    }
    pub fn cross(self, o: P2) -> f64 {
        self.x * o.y - self.y * o.x
    }
    pub fn dist(self, o: P2) -> f64 {
        let d = self.minus(o);
        d.dot(d).sqrt()
    }
    pub fn lerp(self, o: P2, t: f64) -> P2 {
        self.plus(o.minus(self).scale(t))
    }
    /// A quarter turn counter-clockwise (y up).
    pub fn perp(self) -> P2 {
        P2::new(-self.y, self.x)
    }
    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }
}
