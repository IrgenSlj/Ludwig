//! Exact geometric predicates.
//!
//! Each function returns the sign of a determinant over the input
//! coordinates, evaluated by adaptive-precision arithmetic (Shewchuk 1997):
//! a fast floating-point estimate with a proven error bound, extended to
//! exact arithmetic only when the estimate is too close to zero to trust.
//! The sign is exact for any finite inputs: there is no tolerance here.
//! Inputs are taken as they are stored, so these decide about stored
//! points, never about points computed on the way.

use crate::vec::{Point2, Point3};
use robust::{Coord, Coord3D};

/// The sign of an exact determinant.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Orientation {
    Negative,
    Zero,
    Positive,
}

impl Orientation {
    fn of(det: f64) -> Orientation {
        if det > 0.0 {
            Orientation::Positive
        } else if det < 0.0 {
            Orientation::Negative
        } else {
            Orientation::Zero
        }
    }

    pub fn flip(self) -> Orientation {
        match self {
            Orientation::Negative => Orientation::Positive,
            Orientation::Zero => Orientation::Zero,
            Orientation::Positive => Orientation::Negative,
        }
    }
}

/// Where a point lies relative to a circle or sphere.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Containment {
    Inside,
    On,
    Outside,
}

fn c2(p: Point2) -> Coord<f64> {
    Coord { x: p.x, y: p.y }
}

fn c3(p: Point3) -> Coord3D<f64> {
    Coord3D { x: p.x, y: p.y, z: p.z }
}

/// `Positive` when `c` lies left of the directed line `a → b` (the three
/// turn counter-clockwise), `Negative` when right, `Zero` when collinear.
pub fn orient2d(a: Point2, b: Point2, c: Point2) -> Orientation {
    Orientation::of(robust::orient2d(c2(a), c2(b), c2(c)))
}

/// `Positive` when `d` lies on the side of the plane through `a`, `b`, `c`
/// that the normal `(b − a) × (c − a)` points to, `Negative` on the other
/// side, `Zero` when the four are coplanar.
pub fn orient3d(a: Point3, b: Point3, c: Point3, d: Point3) -> Orientation {
    // The underlying routine is positive on the opposite side.
    Orientation::of(robust::orient3d(c3(a), c3(b), c3(c), c3(d))).flip()
}

/// Where `d` lies relative to the circle through `a`, `b`, `c`, in either
/// winding. `None` when `a`, `b`, `c` are collinear (no circle).
pub fn in_circle(a: Point2, b: Point2, c: Point2, d: Point2) -> Option<Containment> {
    let turn = orient2d(a, b, c);
    if turn == Orientation::Zero {
        return None;
    }
    let s = Orientation::of(robust::incircle(c2(a), c2(b), c2(c), c2(d)));
    let s = if turn == Orientation::Positive { s } else { s.flip() };
    Some(match s {
        Orientation::Positive => Containment::Inside,
        Orientation::Zero => Containment::On,
        Orientation::Negative => Containment::Outside,
    })
}

/// Where `e` lies relative to the sphere through `a`, `b`, `c`, `d`, in any
/// order. `None` when the four are coplanar (no sphere).
pub fn in_sphere(a: Point3, b: Point3, c: Point3, d: Point3, e: Point3) -> Option<Containment> {
    let raw_turn = Orientation::of(robust::orient3d(c3(a), c3(b), c3(c), c3(d)));
    if raw_turn == Orientation::Zero {
        return None;
    }
    let s = Orientation::of(robust::insphere(c3(a), c3(b), c3(c), c3(d), c3(e)));
    let s = if raw_turn == Orientation::Positive { s } else { s.flip() };
    Some(match s {
        Orientation::Positive => Containment::Inside,
        Orientation::Zero => Containment::On,
        Orientation::Negative => Containment::Outside,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orient2d_conventions() {
        let (a, b) = (Point2::new(0.0, 0.0), Point2::new(1.0, 0.0));
        assert_eq!(orient2d(a, b, Point2::new(0.5, 1.0)), Orientation::Positive);
        assert_eq!(orient2d(a, b, Point2::new(0.5, -1.0)), Orientation::Negative);
        assert_eq!(orient2d(a, b, Point2::new(7.0, 0.0)), Orientation::Zero);
    }

    #[test]
    fn orient2d_is_exact_where_naive_arithmetic_fails() {
        // Points on the line y = x, far from the origin, nudged by one ulp.
        let a = Point2::new(0.5, 0.5);
        let b = Point2::new(12.0, 12.0);
        let c = Point2::new(24.0, 24.0);
        assert_eq!(orient2d(a, b, c), Orientation::Zero);
        let above = Point2::new(24.0, 24f64.next_up());
        assert_eq!(orient2d(a, b, above), Orientation::Positive);
        let below = Point2::new(24.0, 24f64.next_down());
        assert_eq!(orient2d(a, b, below), Orientation::Negative);
    }

    #[test]
    fn orient3d_follows_the_normal() {
        let (a, b, c) = (Point3::ORIGIN, Point3::new(1.0, 0.0, 0.0), Point3::new(0.0, 1.0, 0.0));
        assert_eq!(orient3d(a, b, c, Point3::new(0.2, 0.2, 1.0)), Orientation::Positive);
        assert_eq!(orient3d(a, b, c, Point3::new(0.2, 0.2, -1.0)), Orientation::Negative);
        assert_eq!(orient3d(a, b, c, Point3::new(5.0, -3.0, 0.0)), Orientation::Zero);
    }

    #[test]
    fn circle_and_sphere_containment_ignore_winding() {
        let (a, b, c) = (Point2::new(1.0, 0.0), Point2::new(0.0, 1.0), Point2::new(-1.0, 0.0));
        for (p, q, r) in [(a, b, c), (c, b, a)] {
            assert_eq!(in_circle(p, q, r, Point2::new(0.0, 0.0)), Some(Containment::Inside));
            assert_eq!(in_circle(p, q, r, Point2::new(0.0, -1.0)), Some(Containment::On));
            assert_eq!(in_circle(p, q, r, Point2::new(2.0, 0.0)), Some(Containment::Outside));
        }
        assert_eq!(in_circle(a, Point2::new(2.0, 0.0), Point2::new(3.0, 0.0), b), None);

        let s = [
            Point3::new(1.0, 0.0, 0.0),
            Point3::new(0.0, 1.0, 0.0),
            Point3::new(-1.0, 0.0, 0.0),
            Point3::new(0.0, 0.0, 1.0),
        ];
        for [p, q, r, t] in [s, [s[1], s[0], s[2], s[3]]] {
            assert_eq!(in_sphere(p, q, r, t, Point3::ORIGIN), Some(Containment::Inside));
            assert_eq!(in_sphere(p, q, r, t, Point3::new(0.0, 0.0, -1.0)), Some(Containment::On));
            assert_eq!(in_sphere(p, q, r, t, Point3::new(0.0, 0.0, 2.0)), Some(Containment::Outside));
        }
    }
}
