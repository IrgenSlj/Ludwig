//! A face's surface with coordinates of its own. A plane's are its own; a cylinder's are the angle times the radius and
//! the height, the cylinder unrolled. There its level arcs and upright edges are straight, so a face on either is a
//! flat region bounded by lines and arcs, seen from outside the solid.

use crate::body::{Body, Course, Face};
use crate::draft::{Cylinder, Surface};
use ludwig_math::area::{Span, loop_winding};
use ludwig_math::curve::Arc3;
use ludwig_math::num::atan2;
use ludwig_math::tol::{REACH, RESOLUTION};
use ludwig_math::vec::{Dir3, Point2, Point3, Vec2};
use std::f64::consts::TAU;

/// Two directions at a smaller angle than this keep their distance all across model space, within a thousandth of a mm.
pub(crate) const SLANT: f64 = 1e3 * RESOLUTION / REACH;

/// Whether two directions are the same or opposite.
pub(crate) fn parallel(a: Dir3, b: Dir3) -> bool {
    a.vec().cross(b.vec()).length() <= SLANT
}

/// A loop in its surface's coordinates. Edge `i` runs from point `i` to the next.
#[derive(Clone, Debug, Default)]
pub(crate) struct Flat {
    pub points: Vec<Point2>,
    pub spans: Vec<Span>,
    /// Whether it comes back to where it started, and not a turn farther round.
    pub closed: bool,
}

impl Cylinder {
    /// How far a point lies from the axis.
    pub(crate) fn out(&self, p: Point3) -> f64 {
        self.axis.to_uv(p).to_vec().length()
    }

    /// The direction of a point from the axis, as an angle from the frame's x.
    pub(crate) fn angle(&self, p: Point3) -> f64 {
        let q = self.axis.to_uv(p);
        atan2(q.y, q.x)
    }

    /// Which way the unrolled face runs: seen from the axis, angles grow to the left.
    pub(crate) fn way(&self) -> f64 {
        if self.hollow { -1.0 } else { 1.0 }
    }

    /// One turn, unrolled.
    pub(crate) fn round(&self) -> f64 {
        TAU * self.radius
    }

    /// A point's place on the unrolled cylinder, in the turn whose middle is nearest to `x`.
    fn unrolled(&self, p: Point3, x: f64) -> Point2 {
        let own = self.angle(p) * self.radius * self.way();
        Point2::new(own + ((x - own) / self.round()).round() * self.round(), self.axis.to_local(p).z)
    }
}

impl Surface {
    /// How far a point lies off the surface, on either side.
    pub(crate) fn off(&self, p: Point3) -> f64 {
        match self {
            Surface::Plane(plane) => plane.signed_distance(p).abs(),
            Surface::Cylinder(c) => (c.out(p) - c.radius).abs(),
        }
    }
}

impl Body {
    /// A face's loops in its surface's coordinates.
    pub(crate) fn flat(&self, face: &Face) -> Vec<Flat> {
        let mut middle = None;
        face.loops
            .iter()
            .map(|l| {
                let flat = match &face.surface {
                    Surface::Plane(plane) => self.on_plane(l.clone(), |p| plane.to_uv(p), plane.normal().vec()),
                    Surface::Cylinder(c) => self.on_cylinder(l.clone(), c, middle.unwrap_or(0.0)),
                };
                // The holes go in the same turn as the outline.
                middle.get_or_insert_with(|| across(&flat).map_or(0.0, |(a, b)| 0.5 * (a + b)));
                flat
            })
            .collect()
    }

    fn on_plane(
        &self,
        l: std::ops::Range<usize>,
        uv: impl Fn(Point3) -> Point2,
        normal: ludwig_math::vec::Vec3,
    ) -> Flat {
        let points = self.ring(&l).map(|v| uv(self.vertices[v].at)).collect();
        let span = |c: usize| match self.course(c) {
            Course::Straight(_) => Span::Line,
            Course::Round(arc) => {
                let frame = &arc.circle.frame;
                Span::Arc { center: uv(frame.origin), ccw: (frame.z().vec().dot(normal) > 0.0) == self.along(c) }
            }
        };
        Flat { points, spans: l.map(span).collect(), closed: true }
    }

    fn on_cylinder(&self, l: std::ops::Range<usize>, c: &Cylinder, near: f64) -> Flat {
        let mut points: Vec<Point2> = vec![];
        let mut x = c.unrolled(self.vertices[self.coedges[l.start].from].at, near).x;
        for i in l.clone() {
            points.push(c.unrolled(self.vertices[self.coedges[i].from].at, x));
            x = points[points.len() - 1].x;
            if let Course::Round(arc) = self.course(i) {
                let up = arc.circle.frame.z().dot(c.axis.z()) > 0.0;
                x += arc.sweep * c.radius * c.way() * if up == self.along(i) { 1.0 } else { -1.0 };
            }
        }
        let closed = (x - points[0].x).abs() < 0.5 * c.round();
        Flat { spans: vec![Span::Line; points.len()], points, closed }
    }
}

/// The least and the greatest x of a loop's points.
pub(crate) fn across(l: &Flat) -> Option<(f64, f64)> {
    l.points.iter().fold(None, |r, p| Some(r.map_or((p.x, p.x), |(a, b): (f64, f64)| (a.min(p.x), b.max(p.x)))))
}

/// A face's coordinates, for its points and edges: a round one's in the turn its outline lies in.
pub(crate) struct Chart<'a> {
    surface: &'a Surface,
    middle: f64,
}

impl<'a> Chart<'a> {
    pub fn new(surface: &'a Surface, outline: &Flat) -> Chart<'a> {
        Chart { surface, middle: across(outline).map_or(0.0, |(a, b)| 0.5 * (a + b)) }
    }

    pub fn flat(&self, p: Point3) -> Point2 {
        match self.surface {
            Surface::Plane(plane) => plane.to_uv(p),
            Surface::Cylinder(c) => c.unrolled(p, self.middle),
        }
    }

    /// The point of the surface at these coordinates.
    pub fn solid(&self, q: Point2) -> Point3 {
        match self.surface {
            Surface::Plane(plane) => plane.at_uv(q),
            Surface::Cylinder(c) => rolled(c, q),
        }
    }

    /// An arc on the surface, by whether it is followed the way it is stored.
    pub fn span(&self, arc: &Arc3, along: bool) -> Span {
        match self.surface {
            Surface::Plane(plane) => {
                let up = arc.circle.frame.z().dot(plane.normal()) > 0.0;
                Span::Arc { center: plane.to_uv(arc.circle.frame.origin), ccw: up == along }
            }
            Surface::Cylinder(_) => Span::Line,
        }
    }
}

/// Whether a point of a face's surface lies within its outline and in no hole, by its flat loops.
pub(crate) fn covers(surface: &Surface, flat: &[Flat], p: Point3) -> bool {
    holds(flat, Chart::new(surface, &flat[0]).flat(p))
}

pub(crate) fn holds(flat: &[Flat], q: Point2) -> bool {
    flat.iter().map(|l| loop_winding(&l.points, &l.spans, q)).sum::<i32>() != 0
}

/// A point of the unrolled cylinder, in space.
pub(crate) fn rolled(c: &Cylinder, q: Point2) -> Point3 {
    let angle = q.x / c.radius * c.way();
    let out = Vec2::new(ludwig_math::num::cos(angle), ludwig_math::num::sin(angle)) * c.radius;
    c.axis.to_world(Point3::new(out.x, out.y, q.y))
}
