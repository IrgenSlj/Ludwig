//! Two equal round bodies whose axes meet at an angle: they cross in two ellipses, in the planes that halve the two angles between
//! the axes. The ellipses cross each other in two places, square to both axes, where the bodies touch: no edge finds those.

use crate::check::{Way, meets};
use crate::draft::{Cylinder, Surface};
use crate::oval::Turn;
use crate::parts::Parts;
use ludwig_math::curve::Plane;
use ludwig_math::vec::{Dir3, Point3};

/// What two such cylinders have in common.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Crossing {
    /// The first of the two.
    on: Cylinder,
    /// The two ellipses, each running as the first one's face unrolled does.
    pub turns: [Turn; 2],
    pub planes: [Plane; 2],
    /// Where the ellipses cross each other.
    pub touches: [Point3; 2],
}

impl Crossing {
    /// Of two cylinders, as wide as each other and with axes that meet, both within `limit`.
    pub fn of(one: &Surface, two: &Surface, limit: f64) -> Option<Crossing> {
        let (Surface::Cylinder(c), Surface::Cylinder(d)) = (one, two) else { return None };
        let (u, v) = (c.axis.z().vec(), d.axis.z().vec());
        let square = Dir3::new(u.cross(v))?;
        let sine = u.cross(v).length();
        let to = d.axis.origin - c.axis.origin;
        let apart = to.dot(square.vec());
        if apart.abs() + (c.radius - d.radius).abs() > limit {
            return None;
        }
        // The place on the first axis nearest to the second.
        let middle = c.axis.origin + u * (to.cross(v).dot(square.vec()) / sine);
        let plane = |n| Dir3::new(n).map(|n| Plane::new(middle, n));
        let planes = [plane(u - v)?, plane(u + v)?];
        let turn = |p: &Plane| {
            let turn = Turn::cut(c, p)?;
            let back = (p.normal().dot(c.axis.z()) > 0.0) == c.hollow;
            Some(Turn { axis: if back { -turn.axis } else { turn.axis }, ..turn })
        };
        let turns = [turn(&planes[0])?, turn(&planes[1])?];
        Some(Crossing { on: *c, turns, planes, touches: [1.0, -1.0].map(|s| middle + square * (s * c.radius)) })
    }

    /// How far along the axis a line that passes a place where the two touch by this much meets an ellipse, at the most.
    pub fn reach(&self, line: usize, by: f64) -> f64 {
        by * (1.0 + 1.0 / self.planes[line].normal().dot(self.on.axis.z()).abs())
    }

    /// How far a point of the first cylinder lies along it from an ellipse.
    pub fn along(&self, line: usize, p: Point3) -> f64 {
        let plane = &self.planes[line];
        (plane.signed_distance(p) / plane.normal().dot(self.on.axis.z())).abs()
    }

    /// Whether a point of the first cylinder is within the second: it is farther along the second axis than along its own.
    pub fn within(&self, p: Point3) -> bool {
        self.planes[0].signed_distance(p) * self.planes[1].signed_distance(p) < 0.0
    }

    /// The places on both cylinders half way round from one point to another, either way.
    pub fn middles(&self, a: Point3, b: Point3) -> Vec<Point3> {
        let half = |t: &Turn| [(a, b), (b, a)].map(|(a, b)| t.between(a, b).map(|e| e.middle()));
        self.turns.iter().flat_map(half).flatten().collect()
    }
}

/// Where an edge meets a cylinder that one of its own faces crosses: in the planes of the two ellipses. `None` when neither does.
///
/// Beside a place where the two touch the edge is near the other all along, and only the planes tell the two crossings; one that
/// passes through that place crosses there alone.
pub(crate) fn crossed(parts: &Parts, e: usize, surface: &Surface, limit: f64) -> Option<Way> {
    let own = parts.joints[e].faces.into_iter();
    let crossing = own.filter_map(|f| Crossing::of(&parts.body.faces[f].surface, surface, limit)).next()?;
    let edge = parts.course(e);
    let mut all: Vec<Point3> = crossing.touches.into_iter().filter(|t| edge.distance(*t) <= limit).collect();
    let through = all.len();
    for (line, plane) in crossing.planes.into_iter().enumerate() {
        let Way::At(places) = meets(&edge, &Surface::Plane(plane), limit) else { return Some(Way::On) };
        let fresh = |p: &Point3| all[..through].iter().all(|t| t.distance(*p) > crossing.reach(line, limit));
        let places: Vec<Point3> = places.into_iter().filter(fresh).collect();
        all.extend(places);
    }
    Some(Way::At(all))
}
