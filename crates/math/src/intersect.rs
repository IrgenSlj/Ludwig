//! Closed-form intersections of lines, planes and circles.
//!
//! Every function decides first and constructs second. The decision (do
//! they meet, touch, coincide) compares a distance with the caller's
//! tolerance. Unbounded primitives are parallel when they do not meet inside
//! model space, so no angular epsilon is needed. The construction (where
//! they meet) is plain floating point and is within the tolerance of both
//! inputs.

use crate::curve::{Circle2, Circle3, Line2, Line3, Plane};
use crate::num::{acos, atan2, normalize_angle};
use crate::tol::{EXTENT, REACH, Side, Tol, in_extent, in_model_space};
use crate::vec::{Dir3, Point2, Point3};

/// Line against plane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LinePlane {
    /// They meet at `line.at(t)`.
    Point { t: f64, at: Point3 },
    /// They do not meet inside model space.
    Parallel,
    /// The line lies in the plane throughout model space.
    Contained,
}

pub fn line_plane(line: &Line3, plane: &Plane, tol: Tol) -> LinePlane {
    let s0 = plane.signed_distance(line.origin);
    let rate = line.dir.vec().dot(plane.normal().vec());
    if s0.abs() + rate.abs() * REACH <= tol.mm() {
        return LinePlane::Contained;
    }
    if rate == 0.0 {
        return LinePlane::Parallel;
    }
    let t = -s0 / rate;
    let at = line.at(t);
    if in_model_space(at) { LinePlane::Point { t, at } } else { LinePlane::Parallel }
}

/// Which end of a segment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Start,
    End,
}

/// Segment against plane, decided by the sides of its two ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SegmentPlane {
    /// Both ends off the plane, on this side.
    Apart(Side),
    /// The ends lie on opposite sides; the segment crosses at fraction `t`.
    Crossing { t: f64, at: Point3 },
    /// One end lies on the plane; the other is on side `other`.
    Touches { end: End, other: Side },
    /// Both ends lie on the plane.
    Contained,
}

/// The segment `a → b` against a plane. Signed distance is affine along a
/// segment, so the ends decide everything and the crossing fraction is a
/// ratio of their distances, which always lies in `(0, 1)`.
pub fn segment_plane(a: Point3, b: Point3, plane: &Plane, tol: Tol) -> SegmentPlane {
    let (da, db) = (plane.signed_distance(a), plane.signed_distance(b));
    match (Side::of(da, tol), Side::of(db, tol)) {
        (Side::On, Side::On) => SegmentPlane::Contained,
        (Side::On, other) => SegmentPlane::Touches { end: End::Start, other },
        (other, Side::On) => SegmentPlane::Touches { end: End::End, other },
        (sa, sb) if sa == sb => SegmentPlane::Apart(sa),
        _ => {
            let t = da / (da - db);
            SegmentPlane::Crossing { t, at: a.lerp(b, t) }
        }
    }
}

/// Plane against plane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PlanePlane {
    /// They meet in this line; its origin is the point of the line nearest
    /// the first plane's origin, which may lie outside model space, and its
    /// direction is `n₁ × n₂`.
    Line(Line3),
    /// They do not meet inside model space.
    Parallel,
    /// They are the same plane throughout model space.
    Coincident { same_facing: bool },
}

pub fn plane_plane(p: &Plane, q: &Plane, tol: Tol) -> PlanePlane {
    let (n1, n2) = (p.normal().vec(), q.normal().vec());
    let cross = n1.cross(n2);
    let s2 = cross.length_squared();
    let gap = q.signed_distance(p.origin());
    if gap.abs() + s2.sqrt() * REACH <= tol.mm() {
        return PlanePlane::Coincident { same_facing: n1.dot(n2) > 0.0 };
    }
    let Some(dir) = Dir3::new(cross) else { return PlanePlane::Parallel };
    // Step from p's origin within p, perpendicular to the line, onto q.
    let c = n1.dot(n2);
    let line = Line3 { origin: p.origin() + (n2 - n1 * c) * (-gap / s2), dir };
    if enters_model_space(&line) { PlanePlane::Line(line) } else { PlanePlane::Parallel }
}

/// Whether some point of the line lies inside model space.
fn enters_model_space(line: &Line3) -> bool {
    let (o, d) = (line.origin, line.dir.vec());
    let (mut from, mut to) = (f64::NEG_INFINITY, f64::INFINITY);
    for (o, d) in [(o.x, d.x), (o.y, d.y), (o.z, d.z)] {
        if d == 0.0 {
            if !in_extent(o) {
                return false;
            }
        } else {
            let (a, b) = ((-EXTENT - o) / d, (EXTENT - o) / d);
            (from, to) = (from.max(a.min(b)), to.min(a.max(b)));
        }
    }
    from <= to
}

/// The point common to three planes, or `None` if they do not meet in
/// exactly one point inside model space. Decided as the line of `p` and `q`
/// against `r`, with the same tolerances as [`plane_plane`] and
/// [`line_plane`]: three planes that share a line within the tolerance
/// (two coplanar faces and a third through their edge) have no corner,
/// however the rounding of their normals falls.
pub fn three_planes(p: &Plane, q: &Plane, r: &Plane, tol: Tol) -> Option<Point3> {
    let PlanePlane::Line(line) = plane_plane(p, q, tol) else { return None };
    match line_plane(&line, r, tol) {
        LinePlane::Point { at, .. } => Some(at),
        LinePlane::Parallel | LinePlane::Contained => None,
    }
}

/// Nearest approach of two lines in space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LineLine3 {
    /// `first.at(t1)` and `second.at(t2)` are nearest, `distance` apart.
    Nearest { t1: f64, t2: f64, distance: f64 },
    /// The lines do not approach inside model space; `distance` is between
    /// them measured from the first line's origin.
    Parallel { distance: f64 },
}

pub fn line_line_3d(l1: &Line3, l2: &Line3) -> LineLine3 {
    let (d1, d2) = (l1.dir.vec(), l2.dir.vec());
    let w = l1.origin - l2.origin;
    let den = d1.cross(d2).length_squared();
    let (b, d, e) = (d1.dot(d2), d1.dot(w), d2.dot(w));
    if den > 0.0 {
        let (t1, t2) = ((b * e - d) / den, (e - b * d) / den);
        let (p1, p2) = (l1.at(t1), l2.at(t2));
        if in_model_space(p1) && in_model_space(p2) {
            return LineLine3::Nearest { t1, t2, distance: p1.distance(p2) };
        }
    }
    LineLine3::Parallel { distance: l2.distance(l1.origin) }
}

/// Line against line in the plane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LineLine2 {
    Point { t1: f64, t2: f64, at: Point2 },
    Parallel,
    Coincident,
}

pub fn line_line_2d(l1: &Line2, l2: &Line2, tol: Tol) -> LineLine2 {
    let (d1, d2) = (l1.dir.vec(), l2.dir.vec());
    let den = d1.cross(d2);
    if l1.signed_distance(l2.origin).abs() + den.abs() * REACH <= tol.mm() {
        return LineLine2::Coincident;
    }
    if den == 0.0 {
        return LineLine2::Parallel;
    }
    let w = l2.origin - l1.origin;
    let (t1, t2) = (w.cross(d2) / den, w.cross(d1) / den);
    let at = l1.at(t1);
    if in_extent(at.x) && in_extent(at.y) { LineLine2::Point { t1, t2, at } } else { LineLine2::Parallel }
}

/// Intersection of two curves in the plane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hits2 {
    None,
    /// They touch within the tolerance at one point.
    Tangent(Point2),
    /// They cross at two points, in the order stated by the function.
    Two(Point2, Point2),
    /// The curves are the same.
    Coincident,
}

/// Line against circle. Two hits are ordered by the line parameter.
pub fn line_circle_2d(line: &Line2, circle: &Circle2, tol: Tol) -> Hits2 {
    let r = circle.radius;
    let d = line.signed_distance(circle.center).abs();
    let foot = line.at(line.param(circle.center));
    if (d - r).abs() <= tol.mm() {
        return Hits2::Tangent(foot);
    }
    if d > r {
        return Hits2::None;
    }
    let h = ((r - d) * (r + d)).sqrt();
    Hits2::Two(foot - line.dir * h, foot + line.dir * h)
}

/// Circle against circle. Two hits are ordered left of `c1 → c2` first.
pub fn circle_circle_2d(c1: &Circle2, c2: &Circle2, tol: Tol) -> Hits2 {
    let (r1, r2) = (c1.radius, c2.radius);
    let v = c2.center - c1.center;
    let d = v.length();
    if d <= tol.mm() {
        return if (r1 - r2).abs() <= tol.mm() { Hits2::Coincident } else { Hits2::None };
    }
    let u = v * (1.0 / d);
    let (outer, inner) = (r1 + r2, (r1 - r2).abs());
    let contact = |side1, side2| {
        let p = c1.center + u * (side1 * r1);
        let q = c2.center + u * (side2 * r2);
        // The two radial endpoints are at most one tolerance apart.
        // The crossing's chord midpoint can be far from both rims near internal tangency.
        Hits2::Tangent(p + (q - p) * 0.5)
    };
    if (d - outer).abs() <= tol.mm() {
        return contact(1.0, -1.0);
    }
    if (d - inner).abs() <= tol.mm() {
        let side = if r1 >= r2 { 1.0 } else { -1.0 };
        return contact(side, side);
    }
    if d > outer || d < inner {
        return Hits2::None;
    }
    // Distance from c1 along u to the chord through the hits.
    let a = 0.5 * (d + (r1 - r2) * (r1 + r2) / d);
    let h = ((r1 - a) * (r1 + a)).max(0.0).sqrt();
    let base = c1.center + u * a;
    Hits2::Two(base + u.perp() * h, base - u.perp() * h)
}

/// Plane against circle in space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PlaneCircle {
    None,
    /// The plane touches the circle at this angle and point.
    Tangent {
        angle: f64,
        at: Point3,
    },
    /// The plane cuts the circle at two angles in `[0, 2π)`, ascending.
    Two {
        angles: (f64, f64),
        at: (Point3, Point3),
    },
    /// The circle lies in the plane.
    Contained,
}

/// Along the circle the signed distance to the plane is
/// `s + r·m·cos(θ − φ)`; its extremes decide, and the angles come out
/// directly in the circle's own parameter.
pub fn plane_circle(plane: &Plane, circle: &Circle3, tol: Tol) -> PlaneCircle {
    let n = plane.normal().vec();
    let f = &circle.frame;
    let s = plane.signed_distance(f.origin);
    let (a, b) = (n.dot(f.x().vec()), n.dot(f.y().vec()));
    let amp = circle.radius * libm::hypot(a, b);
    if s.abs() + amp <= tol.mm() {
        return PlaneCircle::Contained;
    }
    let closest = s.abs() - amp;
    if closest > tol.mm() {
        return PlaneCircle::None;
    }
    let phi = atan2(b, a);
    if closest >= -tol.mm() {
        // The extreme nearest zero: θ = φ + π when s > 0, θ = φ when s < 0.
        let angle = normalize_angle(if s > 0.0 { phi + std::f64::consts::PI } else { phi });
        return PlaneCircle::Tangent { angle, at: circle.at(angle) };
    }
    let spread = acos((-s / amp).clamp(-1.0, 1.0));
    let (t1, t2) = (normalize_angle(phi - spread), normalize_angle(phi + spread));
    let (t1, t2) = if t1 <= t2 { (t1, t2) } else { (t2, t1) };
    PlaneCircle::Two { angles: (t1, t2), at: (circle.at(t1), circle.at(t2)) }
}

#[cfg(test)]
mod tests;
