//! Whether a round face and another part can meet at all, by how high along its axis and how far from it both lie. Where a
//! surface meets another in a curve no edge can follow, this tells the everyday parts apart: a leg under a round top
//! with a rounded edge lies below that edge and nearer the axis.

use crate::between;
use crate::body::Course;
use crate::cells;
use crate::draft::{Meridian, Rising, Surface, Turned};
use crate::parts::Parts;
use crate::surface::{SLANT, corners, parallel};
use crate::turned::half;
use ludwig_math::curve::Plane;
use ludwig_math::vec::{Point3, Vec2};
use std::f64::consts::PI;

/// The heights a round face lies between, and its distances from the axis.
struct Band {
    of: Turned,
    z: (f64, f64),
    out: (f64, f64),
}

fn grown(r: (f64, f64), x: f64) -> (f64, f64) {
    (r.0.min(x), r.1.max(x))
}

/// How much of two ranges is common; below zero, how far apart they are.
fn common(a: (f64, f64), b: (f64, f64)) -> f64 {
    a.1.min(b.1) - a.0.max(b.0)
}

impl Band {
    fn new(parts: &Parts, f: usize) -> Option<Band> {
        let surface = &parts.body.faces[f].surface;
        let of = surface.round().or(surface.patch().map(|r| r.of))?;
        let none = (f64::INFINITY, f64::NEG_INFINITY);
        let from = of.axis.origin.to_vec().dot(of.axis.z().vec());
        let (low, high) = parts.body.reach(&parts.body.faces[f], &parts.flat[f], of.axis.z().vec());
        let out = match (&parts.body.faces[f].surface, &of.meridian) {
            // Of one that leans no closed form says how far out it gets.
            (Surface::Rising(r), _) if r.tilt.y() != 0.0 => return None,
            (Surface::Turned(t) | Surface::Rising(Rising { of: t, .. }), m) => {
                let (from, to) = corners(&parts.flat[f][0]);
                let mut out = [from.y, to.y].into_iter().map(|s| t.meridian.at(s).x).fold(none, grown);
                if let Meridian::Arc { circle, .. } = m {
                    // Where the arc turns back, out there or towards the axis: a half turn apart.
                    let half = PI * circle.radius;
                    let all = (from.y / half).ceil() as i64..=(to.y / half).floor() as i64;
                    out = all.map(|k| t.meridian.at(k as f64 * half).x).fold(out, grown);
                }
                out
            }
            (Surface::Cylinder(c), _) => (c.radius, c.radius),
            (Surface::Plane(_), _) => return None,
        };
        Some(Band { of, z: (low - from, high - from), out })
    }

    fn out(&self, p: Point3) -> f64 {
        half(&self.of.axis, p).0.x
    }

    /// At the most how far from the axis an edge gets.
    fn far(&self, edge: &Course) -> f64 {
        match edge {
            Course::Straight(ends) => ends.iter().fold(0.0, |far: f64, p| far.max(self.out(*p))),
            Course::Round(a) => self.out(a.circle.frame.origin) + a.circle.radius,
            Course::Oval(a) => self.out(a.center) + a.long.length(),
            Course::Fitted(f) => f.points().iter().fold(0.0, |far: f64, p| far.max(self.out(*p))),
            Course::Helix(h) => {
                let foot = h.axis.origin + h.axis.z() * h.foot;
                self.out(foot).max(self.out(foot + h.axis.z() * (h.climb * h.sweep))) + h.radius
            }
        }
    }

    fn heights(&self, edge: &Course) -> (f64, f64) {
        let from = self.of.axis.origin.to_vec().dot(self.of.axis.z().vec());
        let (low, high) = edge.reach(self.of.axis.z().vec());
        (low - from, high - from)
    }

    /// How far from the axis an upright flat face lies, seen along the axis: there it is a straight stretch.
    fn plan(&self, p: &Plane, other: &Parts, g: usize) -> f64 {
        let along = p.normal().vec().cross(self.of.axis.z().vec());
        let own = self.of.axis.origin.to_vec().dot(along);
        let (low, high) = other.body.reach(&other.body.faces[g], &other.flat[g], along);
        let aside = (low - own).max(own - high).max(0.0);
        Vec2::new(p.signed_distance(self.of.axis.origin), aside).length()
    }

    /// Whether another face keeps away, or touches it at a height that its own edges lie at, where they are asked.
    fn clear(&self, other: &Parts, g: usize, limit: f64) -> bool {
        let face = &other.body.faces[g];
        let z = self.of.axis.z();
        let edges = || face.loops.iter().cloned().flatten().map(|c| other.body.course(c));
        // A face reaches farthest up and down at its edges, unless it turns back between them.
        let (at_edges, near) = match &face.surface {
            Surface::Plane(p) => {
                let upright = p.normal().dot(z).abs() <= SLANT;
                (true, if upright { self.plan(p, other, g) } else { 0.0 })
            }
            Surface::Cylinder(c) => (parallel(c.axis.z(), z), 0.0),
            Surface::Turned(_) | Surface::Rising(_) => (false, 0.0),
        };
        let (low, high) = other.body.reach(face, &other.flat[g], z.vec());
        let from = self.of.axis.origin.to_vec().dot(z.vec());
        let shared = common(self.z, (low - from, high - from));
        if shared <= if at_edges { limit } else { -limit } || near > self.out.1 + limit {
            return true;
        }
        // Only of a flat face is it known that no place between its edges lies farther out than they do.
        matches!(face.surface, Surface::Plane(_)) && edges().all(|e| self.far(&e) < self.out.0 - limit)
    }
}

/// Whether an edge cannot meet a round face but at an end of its own, which is asked for itself.
pub(crate) fn misses(edge: &Course, parts: &Parts, f: usize, limit: f64) -> bool {
    let by_band = Band::new(parts, f).is_some_and(|b| {
        let shared = common(b.z, b.heights(edge));
        shared <= if let Course::Straight(_) = edge { limit } else { -limit } || b.far(edge) < b.out.0 - limit
    });
    by_band || between::edge(edge, parts, f, limit) || cells::edge(edge, parts, f, limit)
}

/// Whether two faces are known to keep clear of each other but at their edges.
pub(crate) fn apart(a: &Parts, f: usize, b: &Parts, g: usize, limit: f64) -> bool {
    let (one, two) = (&a.body.faces[f].surface, &b.body.faces[g].surface);
    a.beyond(f, two, limit)
        || b.beyond(g, one, limit)
        || Band::new(a, f).is_some_and(|band| band.clear(b, g, limit))
        || Band::new(b, g).is_some_and(|band| band.clear(a, f, limit))
        || between::faces(a, f, b, g, limit)
        || cells::face(a, f, b, g, limit)
        || cells::face(b, g, a, f, limit)
}
