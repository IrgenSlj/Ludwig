//! Lines, planes and circles: the analytic primitives of stage K2.
//!
//! Each primitive keeps an orthonormal frame, so it has a parameter space:
//! a plane maps points to `(u, v)`, a circle to an angle. Edges on a face
//! keep their curve in that space as well as in 3D (`docs/KERNEL.md`,
//! principle 3); for these primitives both are closed-form.

use crate::interval::Box3;
use crate::num::{atan2, cos, normalize_angle, sin};
use crate::predicates::{Orientation, orient3d};
use crate::tol::{Side, Tol};
use crate::transform::Frame;
use crate::vec::{Dir2, Dir3, Point2, Point3, Vec2, Vec3};
use std::f64::consts::{PI, TAU};

/// Why a curve cannot be made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// A coordinate or the radius is not finite, or some point of the curve lies outside model space.
    OutOfSpace,
    /// The curve is no longer than the tolerance: a segment's or an arc's ends are the same point, or the radius is
    /// within the tolerance of zero. An arc whose ends meet is a circle.
    Degenerate,
    /// An arc's end is farther than the tolerance from the circle through its start, or a point given on an ellipse from it.
    OffCircle,
}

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

/// A part of a circle in space, less than the whole of it: from `frame.x()` counter-clockwise about `frame.z()` by
/// `sweep` radians. Its centre is the frame's origin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arc3 {
    pub circle: Circle3,
    /// Between 0 and 2π, neither included.
    pub sweep: f64,
}

impl Arc3 {
    /// The arc about `center`, counter-clockwise seen against `axis`, that starts at `from` and ends in the direction of
    /// `to`. `None` when either end lies on the axis or both lie in one direction from it.
    pub fn between(center: Point3, axis: Dir3, from: Point3, to: Point3) -> Option<Arc3> {
        let start = from - center;
        let start = start - axis.vec() * start.dot(axis.vec());
        let frame = Frame::new(center, axis, Some(Dir3::new(start)?));
        let sweep = Circle2 { center: Point2::ORIGIN, radius: 1.0 }.angle_of(frame.to_uv(to));
        let sweep = if sweep < 0.0 { sweep + TAU } else { sweep };
        (sweep > 0.0 && sweep < TAU).then_some(Arc3 { circle: Circle3 { frame, radius: start.length() }, sweep })
    }

    /// The point at an angle from the start, in radians.
    pub fn at(&self, angle: f64) -> Point3 {
        self.circle.at(angle)
    }

    pub fn ends(&self) -> [Point3; 2] {
        [self.at(0.0), self.at(self.sweep)]
    }

    pub fn middle(&self) -> Point3 {
        self.at(0.5 * self.sweep)
    }

    /// How far a part `angle` wide bows out from its chord.
    pub fn bow(&self, angle: f64) -> f64 {
        // 1 − cos, without the loss it has at small angles.
        let s = sin(0.25 * angle);
        2.0 * self.circle.radius * s * s
    }

    /// Whether the arc passes this direction from its centre, an angle from its start.
    pub fn spans(&self, angle: f64) -> bool {
        normalize_angle(angle) <= self.sweep
    }

    /// The angle from the start, from 0 to the sweep, that comes nearest to this one.
    pub fn within(&self, angle: f64) -> f64 {
        let x = normalize_angle(angle);
        if self.spans(x) {
            x
        } else if x - self.sweep < TAU - x {
            self.sweep
        } else {
            0.0
        }
    }

    pub fn distance(&self, p: Point3) -> f64 {
        let l = self.circle.frame.to_local(p);
        if self.spans(atan2(l.y, l.x)) {
            return Vec2::new(Vec2::new(l.x, l.y).length() - self.circle.radius, l.z).length();
        }
        let [a, b] = self.ends();
        p.distance(a).min(p.distance(b))
    }

    /// The least and the greatest of `n · (p − centre)` over the arc.
    pub fn reach(&self, n: Vec3) -> (f64, f64) {
        let f = &self.circle.frame;
        let (a, b) = (n.dot(f.x().vec()), n.dot(f.y().vec()));
        let along = |angle: f64| self.circle.radius * (a * cos(angle) + b * sin(angle));
        let (from, to) = (along(0.0), along(self.sweep));
        let (top, most) = (atan2(b, a), self.circle.radius * Vec2::new(a, b).length());
        let low = if self.spans(top + PI) { -most } else { from.min(to) };
        let high = if self.spans(top) { most } else { from.max(to) };
        (low, high)
    }

    /// The smallest box along the axes that holds the arc.
    pub fn bounds(&self) -> Box3 {
        let c = self.circle.frame.origin;
        let [x, y, z] = [Dir3::X, Dir3::Y, Dir3::Z].map(|n| self.reach(n.vec()));
        Box3 { min: Point3::new(c.x + x.0, c.y + y.0, c.z + z.0), max: Point3::new(c.x + x.1, c.y + y.1, c.z + z.1) }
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
    fn an_arc_runs_counter_clockwise_about_its_axis() {
        // The crown of the arched frame: 1200 wide, 150 high.
        let (from, to) = (Point3::new(1200.0, 1450.0, 90.0), Point3::new(0.0, 1450.0, 90.0));
        let center = Point3::new(600.0, 325.0, 90.0);
        let crown = Arc3::between(center, Dir3::Z, from, to).unwrap();
        assert!(crown.middle().distance(Point3::new(600.0, 1600.0, 90.0)) < 1e-9);
        assert!((crown.bow(crown.sweep) - 150.0).abs() < 1e-9);
        assert_eq!(crown.distance(Point3::new(600.0, 1600.0, 97.0)), 7.0);
        // Below its ends an end is nearest; about the other axis it is the rest of the circle.
        assert!((crown.distance(Point3::new(1200.0, 1440.0, 90.0)) - 10.0).abs() < 1e-9);
        let rest = Arc3::between(center, -Dir3::Z, from, to).unwrap();
        assert!((rest.sweep + crown.sweep - TAU).abs() < 1e-12);
        assert!((rest.bounds().min.y + 950.0).abs() < 1e-9 && (rest.bounds().max.x - 1875.0).abs() < 1e-9);
        // Past its ends an angle is the nearer end's.
        let half = 0.5 * crown.sweep;
        let ends = [half - TAU, crown.sweep + 0.1, -0.1].map(|a| crown.within(a));
        assert!((ends[0] - half).abs() < 1e-12 && ends[1..] == [crown.sweep, 0.0]);
        // Neither end need be level with the centre, and the second may lie at any distance.
        let far = Arc3::between(center, Dir3::Z, from + Dir3::Z * 800.0, Point3::new(-600.0, 2575.0, 5.0)).unwrap();
        assert!((far.sweep - crown.sweep).abs() < 1e-12 && (far.circle.radius - 1275.0).abs() < 1e-9);
        for (a, b) in [(from, from), (center, to), (from, center + Dir3::Z * 4.0)] {
            assert_eq!(Arc3::between(center, Dir3::Z, a, b), None);
        }
        // A tenth of a millimetre of a circle ten kilometres wide still bows, by 2.5e-10 mm.
        let wide = Arc3 { circle: Circle3 { frame: Frame::WORLD, radius: 5e6 }, sweep: 2e-8 };
        assert!((wide.bow(wide.sweep) / 2.5e-10 - 1.0).abs() < 1e-9);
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

/// A way in space that a region is carried along, square to it.
#[derive(Clone, Debug, PartialEq)]
pub struct Way3 {
    pub from: Point3,
    /// Where the region's y goes at the start, as near as lies square to the way.
    pub up: Dir3,
    pub runs: Vec<Run>,
}

/// How a way in space goes on from where it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Run {
    /// Straight to a point.
    Line(Point3),
    /// Round a centre to a point, counter-clockwise seen against `axis`.
    Arc { center: Point3, axis: Dir3, to: Point3 },
    /// Round the axis through `center` by `angle` in radians, counter-clockwise seen against it, and `climb` along it for each. It may go
    /// round many times.
    Helix { center: Point3, axis: Dir3, angle: f64, climb: f64 },
}
