//! Lines, planes and circles: the analytic primitives of stage K2.
//!
//! Each primitive keeps an orthonormal frame, so it has a parameter space:
//! a plane maps points to `(u, v)`, a circle to an angle. Edges on a face
//! keep their curve in that space as well as in 3D (`docs/KERNEL.md`,
//! principle 3); for these primitives both are closed-form.

use crate::num::{atan2, cos, sin};
use crate::predicates::{Orientation, orient3d};
use crate::tol::{Side, Tol};
use crate::transform::Frame;
use crate::vec::{Dir2, Dir3, Point2, Point3};

/// An unbounded line in the plane: `origin + t · dir`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line2 {
    pub origin: Point2,
    pub dir: Dir2,
}

impl Line2 {
    /// The line through two points; `None` if they coincide.
    pub fn through(a: Point2, b: Point2) -> Option<Line2> {
        Dir2::new(b - a).map(|dir| Line2 { origin: a, dir })
    }

    pub fn at(&self, t: f64) -> Point2 {
        self.origin + self.dir * t
    }

    /// Parameter of the foot of the perpendicular from `p`.
    pub fn param(&self, p: Point2) -> f64 {
        (p - self.origin).dot(self.dir.vec())
    }

    /// Signed distance from the line, positive on the left.
    pub fn signed_distance(&self, p: Point2) -> f64 {
        self.dir.vec().cross(p - self.origin)
    }
}

/// A circle in the plane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Circle2 {
    pub center: Point2,
    pub radius: f64,
}

impl Circle2 {
    /// Point at an angle in radians, counter-clockwise from +x.
    pub fn at(&self, angle: f64) -> Point2 {
        Point2::new(self.center.x + self.radius * cos(angle), self.center.y + self.radius * sin(angle))
    }

    /// Angle of `p` seen from the centre, in `(-π, π]`.
    pub fn angle_of(&self, p: Point2) -> f64 {
        let d = p - self.center;
        atan2(d.y, d.x)
    }
}

/// An unbounded line in space: `origin + t · dir`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line3 {
    pub origin: Point3,
    pub dir: Dir3,
}

impl Line3 {
    /// The line through two points; `None` if they coincide.
    pub fn through(a: Point3, b: Point3) -> Option<Line3> {
        Dir3::new(b - a).map(|dir| Line3 { origin: a, dir })
    }

    pub fn at(&self, t: f64) -> Point3 {
        self.origin + self.dir * t
    }

    pub fn param(&self, p: Point3) -> f64 {
        (p - self.origin).dot(self.dir.vec())
    }

    pub fn distance(&self, p: Point3) -> f64 {
        (p - self.origin).cross(self.dir.vec()).length()
    }
}

/// An oriented plane: the `xy` plane of its frame, facing `frame.z()`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plane {
    pub frame: Frame,
}

impl Plane {
    pub fn new(origin: Point3, normal: Dir3) -> Plane {
        Plane { frame: Frame::new(origin, normal, None) }
    }

    /// The plane through three points, facing `(b − a) × (c − a)`, with `x`
    /// along `a → b`. `None` if the points are exactly collinear.
    pub fn through(a: Point3, b: Point3, c: Point3) -> Option<Plane> {
        let n = Dir3::new((b - a).cross(c - a))?;
        Some(Plane { frame: Frame::new(a, n, Dir3::new(b - a)) })
    }

    pub fn normal(&self) -> Dir3 {
        self.frame.z()
    }

    pub fn origin(&self) -> Point3 {
        self.frame.origin
    }

    /// Signed distance, positive on the side the normal faces.
    pub fn signed_distance(&self, p: Point3) -> f64 {
        (p - self.frame.origin).dot(self.normal().vec())
    }

    pub fn side(&self, p: Point3, tol: Tol) -> Side {
        Side::of(self.signed_distance(p), tol)
    }

    pub fn project(&self, p: Point3) -> Point3 {
        p - self.normal() * self.signed_distance(p)
    }

    pub fn to_uv(&self, p: Point3) -> Point2 {
        self.frame.to_uv(p)
    }

    pub fn at_uv(&self, uv: Point2) -> Point3 {
        self.frame.at_uv(uv)
    }

    /// The same plane facing the other way (`v` reversed, so `u × v` stays
    /// the normal).
    pub fn reversed(&self) -> Plane {
        let f = &self.frame;
        Plane { frame: Frame::new(f.origin, -f.z(), Some(f.x())) }
    }
}

/// Exact side of `d` relative to the plane through three stored points,
/// with the orientation of [`Plane::through`]. For decisions about input
/// vertices, where a tolerance would be a guess.
pub fn side_of_points(a: Point3, b: Point3, c: Point3, d: Point3) -> Option<Side> {
    if (b - a).cross(c - a).length_squared() == 0.0 {
        return None;
    }
    Some(match orient3d(a, b, c, d) {
        Orientation::Positive => Side::Above,
        Orientation::Zero => Side::On,
        Orientation::Negative => Side::Below,
    })
}

/// A circle in space: centre at the frame origin, in the frame's `xy` plane,
/// angle measured from `frame.x()` towards `frame.y()`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Circle3 {
    pub frame: Frame,
    pub radius: f64,
}

impl Circle3 {
    pub fn at(&self, angle: f64) -> Point3 {
        self.frame.at_uv(Point2::new(self.radius * cos(angle), self.radius * sin(angle)))
    }

    pub fn plane(&self) -> Plane {
        Plane { frame: self.frame }
    }

    /// The circle in its own parameter plane.
    pub fn local(&self) -> Circle2 {
        Circle2 { center: Point2::ORIGIN, radius: self.radius }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::FRAC_PI_2;

    #[test]
    fn plane_through_points() {
        let p = Plane::through(Point3::ORIGIN, Point3::new(1.0, 0.0, 0.0), Point3::new(0.0, 1.0, 0.0)).unwrap();
        assert_eq!(p.normal(), Dir3::Z);
        assert_eq!(p.signed_distance(Point3::new(3.0, 4.0, 45.0)), 45.0);
        assert_eq!(p.to_uv(Point3::new(3.0, 4.0, 45.0)), Point2::new(3.0, 4.0));
        assert_eq!(p.side(Point3::new(0.0, 0.0, 5e-7), Tol::RESOLUTION), Side::On);
        assert_eq!(p.reversed().normal(), -Dir3::Z);
        assert!(Plane::through(Point3::ORIGIN, Point3::new(1.0, 1.0, 1.0), Point3::new(2.0, 2.0, 2.0)).is_none());
    }

    #[test]
    fn exact_side_of_stored_points() {
        let (a, b, c) = (Point3::new(0.1, 0.2, 0.3), Point3::new(1.1, 0.2, 0.3), Point3::new(0.1, 1.2, 0.3));
        assert_eq!(side_of_points(a, b, c, Point3::new(5.0, 5.0, 0.3)), Some(Side::On));
        assert_eq!(side_of_points(a, b, c, Point3::new(5.0, 5.0, 0.3f64.next_up())), Some(Side::Above));
    }

    #[test]
    fn circle_parameterisation() {
        let c = Circle3 { frame: Frame::new(Point3::new(600.0, 325.0, 45.0), Dir3::Z, Some(Dir3::X)), radius: 1275.0 };
        assert!(c.at(FRAC_PI_2).distance(Point3::new(600.0, 1600.0, 45.0)) < 1e-9);
        let c2 = Circle2 { center: Point2::new(600.0, 325.0), radius: 1275.0 };
        assert_eq!(c2.angle_of(Point2::new(600.0, 1600.0)), FRAC_PI_2);
    }

    #[test]
    fn lines() {
        let l = Line2::through(Point2::new(0.0, 0.0), Point2::new(0.0, 10.0)).unwrap();
        assert_eq!(l.signed_distance(Point2::new(-3.0, 1.0)), 3.0);
        assert_eq!(l.param(Point2::new(-3.0, 4.0)), 4.0);
        let m = Line3::through(Point3::ORIGIN, Point3::new(0.0, 0.0, 2.0)).unwrap();
        assert_eq!(m.distance(Point3::new(3.0, 4.0, 9.0)), 5.0);
    }
}
