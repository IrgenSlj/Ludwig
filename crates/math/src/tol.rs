//! The numeric model: resolution, model space and per-entity tolerance.
//!
//! Lengths are millimetres in `f64`. Model space is a cube of half-size
//! [`EXTENT`] around the local origin; georeferencing is a separate map
//! conversion, so site coordinates never enter the kernel. At `EXTENT` one
//! unit in the last place is about 1.9e-9 mm, so [`RESOLUTION`] sits more
//! than 500 ulps above rounding noise everywhere in model space.
//!
//! There is no global epsilon. Each entity carries its own [`Tol`], at least
//! the resolution, and a decision between two entities uses their joined
//! tolerance. Parallelism is not judged by an angle: two unbounded primitives
//! are parallel when they do not meet inside model space.

use crate::vec::{Point2, Point3};

/// Smallest length the kernel distinguishes, in mm: two points closer than
/// this are the same point.
pub const RESOLUTION: f64 = 1e-6;

/// Half-size of model space in mm (10 km). Every coordinate lies in
/// `[-EXTENT, EXTENT]`.
pub const EXTENT: f64 = 1e7;

/// Longest straight run inside model space: the cube's diagonal, in mm.
pub const REACH: f64 = 2.0 * EXTENT * 1.732_050_807_568_877_2;

/// Largest tolerance an entity may carry, in mm. A looser entity is a
/// modelling error, not something to absorb.
pub const MAX_TOL: f64 = 1.0;

/// Linear tolerance of one entity, in mm: the entity is within this distance
/// of its true position.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Tol(f64);

impl Tol {
    /// The modelling resolution, the tolerance of exactly constructed entities.
    pub const RESOLUTION: Tol = Tol(RESOLUTION);

    /// A tolerance in mm, or `None` unless finite and within
    /// `[RESOLUTION, MAX_TOL]`.
    pub fn new(mm: f64) -> Option<Tol> {
        (mm.is_finite() && (RESOLUTION..=MAX_TOL).contains(&mm)).then_some(Tol(mm))
    }

    /// The tolerance in mm.
    pub fn mm(self) -> f64 {
        self.0
    }

    /// The tolerance for a decision between two entities: the regions where
    /// each may truly lie touch when their distance is at most the sum.
    pub fn join(self, other: Tol) -> Tol {
        Tol(self.0 + other.0)
    }

    /// This tolerance widened to cover `mm` more, or `None` beyond
    /// [`MAX_TOL`]: an entity that loose is a modelling error to report,
    /// and capping would claim a precision it does not have.
    pub fn widen(self, mm: f64) -> Option<Tol> {
        Tol::new(self.0 + mm.abs())
    }
}

impl Default for Tol {
    fn default() -> Tol {
        Tol::RESOLUTION
    }
}

/// Where a point lies relative to an oriented surface or line, within a
/// tolerance.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Side {
    Below,
    On,
    Above,
}

impl Side {
    /// Classify a signed distance: `On` within the tolerance, otherwise by sign.
    pub fn of(signed_distance: f64, tol: Tol) -> Side {
        if signed_distance.abs() <= tol.mm() {
            Side::On
        } else if signed_distance > 0.0 {
            Side::Above
        } else {
            Side::Below
        }
    }

    /// The side seen from the reversed orientation.
    pub fn flip(self) -> Side {
        match self {
            Side::Below => Side::Above,
            Side::On => Side::On,
            Side::Above => Side::Below,
        }
    }
}

/// Whether a value is a finite coordinate inside model space.
pub fn in_extent(x: f64) -> bool {
    x.is_finite() && x.abs() <= EXTENT
}

/// Whether a point of the plane lies inside model space.
pub fn in_plane(p: Point2) -> bool {
    in_extent(p.x) && in_extent(p.y)
}

/// Whether a point lies inside model space.
pub fn in_model_space(p: Point3) -> bool {
    in_extent(p.x) && in_extent(p.y) && in_extent(p.z)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tolerance_bounds() {
        assert!(Tol::new(RESOLUTION).is_some());
        assert!(Tol::new(0.5 * RESOLUTION).is_none());
        assert!(Tol::new(2.0).is_none());
        assert!(Tol::new(f64::NAN).is_none());
        assert_eq!(Tol::RESOLUTION.join(Tol::RESOLUTION).mm(), 2e-6);
        assert_eq!(Tol::RESOLUTION.widen(-1e-6).map(Tol::mm), Some(2e-6));
        assert_eq!(Tol::RESOLUTION.widen(5.0), None);
        assert_eq!(Tol::RESOLUTION.widen(f64::NAN), None);
    }

    #[test]
    fn resolution_is_far_above_rounding_at_the_edge_of_model_space() {
        let ulp = EXTENT.next_up() - EXTENT;
        assert!(RESOLUTION / ulp > 500.0);
    }

    #[test]
    fn side_classification() {
        let t = Tol::RESOLUTION;
        assert_eq!(Side::of(0.0, t), Side::On);
        assert_eq!(Side::of(-1e-6, t), Side::On);
        assert_eq!(Side::of(2e-6, t), Side::Above);
        assert_eq!(Side::of(-2e-6, t), Side::Below);
        assert_eq!(Side::Above.flip(), Side::Below);
    }
}
