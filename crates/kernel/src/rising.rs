//! Faces that rise as they turn: the top of a ramp, the side of a spring. Each point carried back round the axis to the
//! frame's x, and down by what it climbed on the way, comes to lie on the meridian: so what is asked of the surface is
//! asked in that half plane. What rises evenly with it comes to one point there, or one line, as with a turned face.

use crate::body::Course;
use crate::draft::{Meridian, Rising, Surface, Turned};
use crate::surface::SLANT;
use crate::turned::{half, lifted, spoke};
use ludwig_math::curve::{Circle2, Line2};
use ludwig_math::helix::Helix;
use ludwig_math::num::{atan2, bracketed_root, cos, sin};
use ludwig_math::sorted::sort_by;
use ludwig_math::tol::Tol;
use ludwig_math::vec::{Point2, Point3, Vec2, Vec3};
use std::f64::consts::{PI, TAU};

/// In so many parts one looks for the places where a rising tube is farthest out one way.
const PARTS: u32 = 48;

/// A ray is halved until a part is this short, mm, or until it has been halved so often that it runs along the surface.
const SHORT: f64 = 1e-3;
const OFTEN: usize = 20_000;

impl Surface {
    /// What a face that is one patch lies on: a turned one rises by nothing.
    pub(crate) fn patch(&self) -> Option<Rising> {
        match self {
            Surface::Plane(_) | Surface::Cylinder(_) => None,
            Surface::Turned(of) => Some((*of).into()),
            Surface::Rising(r) => Some(*r),
        }
    }
}

impl Meridian {
    /// The same curve higher up.
    fn raised(&self, by: f64) -> Meridian {
        let up = Vec2::new(0.0, by);
        match self {
            Meridian::Line(l) => Meridian::Line(Line2 { origin: l.origin + up, ..*l }),
            Meridian::Arc { circle, ccw } => {
                Meridian::Arc { circle: Circle2 { center: circle.center + up, ..*circle }, ccw: *ccw }
            }
        }
    }
}

impl Rising {
    /// Where a point lies in the half plane once it is carried back, and the angle it was at.
    pub(crate) fn unwound(&self, p: Point3) -> (Point2, f64) {
        let (q, angle) = half(&self.of.axis, p);
        (Point2::new(q.x, q.y - self.climb * angle), angle)
    }

    /// The point at an angle and a place on the meridian.
    pub(crate) fn at(&self, angle: f64, s: f64) -> Point3 {
        self.wound(self.of.meridian.at(s), angle)
    }

    /// The point at an angle that a place in the half plane is carried to.
    pub(crate) fn wound(&self, q: Point2, angle: f64) -> Point3 {
        lifted(&self.of.axis, Point2::new(q.x, q.y + self.climb * angle), angle)
    }

    /// How far off it a point close to it lies, positive on the side of the solid: less than in the half plane, as it
    /// leans.
    pub(crate) fn within(&self, p: Point3) -> f64 {
        let (q, _) = self.unwound(p);
        self.of.meridian.within(q) / Vec2::new(1.0, self.lean(q)).length()
    }

    /// How much the way out of the solid leans back against the way round, for one out in the half plane.
    fn lean(&self, q: Point2) -> f64 {
        self.climb * self.of.meridian.front(q).y / q.x
    }

    /// Which way it looks at a point of it, out of the solid.
    pub(crate) fn front(&self, p: Point3) -> Vec3 {
        let (q, angle) = self.unwound(p);
        let (n, lean, axis) = (self.of.meridian.front(q), self.lean(q), &self.of.axis);
        let round = axis.z().vec().cross(spoke(axis, angle));
        (spoke(axis, angle) * n.x + axis.z() * n.y - round * lean) * (1.0 / Vec2::new(1.0, lean).length())
    }

    /// Whether a helix winds round the same axis and rises as fast.
    fn beside(&self, helix: &Helix, limit: f64) -> bool {
        self.of.beside(&helix.axis, limit) && (self.climb - helix.climb).abs() * PI <= limit
    }

    /// The farthest an edge gets from it, when both its ends are on it. Only helices about its axis and meridians count
    /// as on it.
    pub(crate) fn strays(&self, edge: &Course) -> f64 {
        let middle = edge.middle();
        if let Course::Helix(h) = edge {
            // As far as in its middle, and what it drifts from there.
            let slower = (self.climb - h.climb).abs() * 0.5 * h.sweep;
            return if self.of.beside(&h.axis, f64::INFINITY) {
                self.within(middle).abs() + slower
            } else {
                f64::INFINITY
            };
        }
        let axis = &self.of.axis;
        let angle = half(axis, middle).1;
        let Some(level) = edge.lifted(axis.z() * (-self.climb * angle)) else { return f64::INFINITY };
        let (low, high) = edge.reach(axis.z().vec().cross(spoke(axis, angle)));
        let own = axis.origin.to_vec().dot(axis.z().vec().cross(spoke(axis, angle)));
        self.of.strays(&level).max((low - own).abs()).max((high - own).abs())
    }

    /// Where an edge meets it, for a helix that rises with it or an edge in a half plane of its axis; `None` for any
    /// other. The inner `None` is an edge that keeps to it all along.
    pub(crate) fn meets(&self, edge: &Course, limit: f64, tol: Tol) -> Option<Option<Vec<Point3>>> {
        if let Course::Helix(h) = edge {
            // It lies on the surface or beside it, for as far as this one turn goes, and then again beyond.
            let on = |angle: &f64| self.within(h.at(*angle)).abs() <= limit;
            let parts = || self.turns(h).into_iter().filter(on).map(|angle| h.at(angle)).collect();
            return self.beside(h, limit).then(|| Some(parts()));
        }
        let (curve, angle) = self.of.upright(edge, limit)?;
        let up = self.climb * angle;
        let hits = self.of.meridian.meets(&curve.raised(-up), tol);
        let back = |q: Point2| lifted(&self.of.axis, Point2::new(q.x, q.y + up), angle);
        Some(hits.map(|all| all.into_iter().map(back).collect()))
    }

    /// The middle of each part of a helix that goes round with one turn of the surface.
    fn turns(&self, h: &Helix) -> Vec<f64> {
        let start = half(&self.of.axis, h.at(h.from)).1;
        let first = if self.of.axis.z().dot(h.axis.z()) > 0.0 { PI - start } else { PI + start };
        let mut all = vec![];
        let (mut from, mut to) = (0.0, first);
        while from < h.sweep {
            all.push(h.from + 0.5 * (from + to.min(h.sweep)));
            (from, to) = (to, to + TAU);
        }
        all
    }

    /// Whether it meets another surface only in lines that no face holds a whole round of. Two that rise together meet
    /// in helices, and one with a cylinder about its axis too; one with a plane through its axis, in a meridian.
    pub(crate) fn ends(&self, other: &Surface, limit: f64) -> bool {
        match other {
            Surface::Plane(p) => {
                let off = p.signed_distance(self.of.axis.origin).abs();
                p.normal().dot(self.of.axis.z()).abs() <= SLANT && off <= limit
            }
            Surface::Cylinder(c) => self.of.beside(&c.axis, limit),
            Surface::Turned(_) => false,
            Surface::Rising(r) => self.of.beside(&r.of.axis, limit) && (self.climb - r.climb).abs() * PI <= limit,
        }
    }

    /// The points half way between two of its points: along the meridian and round with it, either way along a round
    /// one.
    pub(crate) fn middles(&self, a: Point3, b: Point3) -> Vec<Point3> {
        let m = &self.of.meridian;
        let [(p, from), (q, to)] = [a, b].map(|p| self.unwound(p));
        let s = m.place(p, 0.0);
        let s = 0.5 * (s + m.place(q, s));
        let both = [s, s + 0.5 * m.round()].into_iter().filter(|s| s.is_finite());
        both.map(|s| self.at(0.5 * (from + to), s)).collect()
    }

    /// Where it reaches farthest along `n` or against it, but for its edges. A straight meridian does at its ends
    /// alone.
    pub(crate) fn tops(&self, n: Vec3) -> Vec<Point3> {
        let Meridian::Arc { circle, .. } = &self.of.meridian else { return vec![] };
        let axis = &self.of.axis;
        let [x, y, z] = [axis.x(), axis.y(), axis.z()].map(|a| a.vec().dot(n));
        let (out, way) = (Vec2::new(x, y).length(), atan2(y, x));
        // At each angle the arc reaches farthest where it looks as `n` does there. How that goes on with the angle:
        let looks = |angle: f64| Vec2::new(out * cos(angle - way), z);
        let slope = |angle: f64, sign: f64| {
            let (d, aside) = (looks(angle), -out * sin(angle - way));
            let l = d.length();
            circle.center.x * aside
                + self.climb * z
                + if l > 0.0 { sign * circle.radius * d.x * aside / l } else { 0.0 }
        };
        let at = |k: u32| -PI + TAU * f64::from(k) / f64::from(PARTS);
        let mut all = vec![];
        for sign in [1.0, -1.0] {
            for k in 0..PARTS {
                let Some(angle) = bracketed_root(|t| slope(t, sign), at(k), at(k + 1), 1e-12) else { continue };
                let d = looks(angle);
                if d.length() > 0.0 {
                    all.push(self.wound(circle.center + d * (sign * circle.radius / d.length()), angle));
                }
            }
        }
        all
    }

    /// Where a ray strikes it, no farther than `far`, as distances along the unit vector `along`; `None` when it grazes
    /// it. There is no closed form: the ray is halved, and a part is left out once it cannot reach the surface.
    pub(crate) fn struck(&self, p: Point3, along: Vec3, far: f64) -> Option<Vec<f64>> {
        let mut all = vec![];
        for [a, b] in self.closing(p, along, far)? {
            let found = self.passed(p, along, [a, b]).map(|(t, _)| t);
            let at = p + along * found.unwrap_or(0.5 * (a + b));
            // By the axis itself there is no telling, nor where it only grazes the surface.
            if self.unwound(at).0.x <= 0.5 * SHORT || self.front(at).dot(along).abs() < 1e-3 {
                return None;
            }
            all.extend(found);
        }
        Some(all)
    }

    /// The same for a line of sight, nearest first, each with whether the ray comes out of the solid there. One that it only touches does
    /// not count.
    pub(crate) fn pierced(&self, p: Point3, along: Vec3, far: f64) -> Vec<(f64, bool)> {
        let parts = self.closing(p, along, far).unwrap_or_default();
        let mut all: Vec<_> = parts.into_iter().filter_map(|part| self.passed(p, along, part)).collect();
        sort_by(&mut all, |a, b| a.0.total_cmp(&b.0));
        all
    }

    /// Where a ray goes through the surface between two places of it, and whether out of the solid.
    fn passed(&self, p: Point3, along: Vec3, [a, b]: [f64; 2]) -> Option<(f64, bool)> {
        let within = |t: f64| self.of.meridian.within(self.unwound(p + along * t).0);
        let [from, to] = [a, b].map(|t| within(t) < 0.0);
        (from != to).then(|| bracketed_root(within, a, b, 1e-9)).flatten().map(|t| (t, to))
    }

    /// The parts of a ray in each of which it may go through the surface, once but where a part is short; `None` when there are so many
    /// that it runs along it.
    fn closing(&self, p: Point3, along: Vec3, far: f64) -> Option<Vec<[f64; 2]>> {
        let axis = &self.of.axis;
        let [x, y] = [axis.x(), axis.y()].map(|a| a.vec());
        // The ray goes round the axis by this over the square of its distance from it.
        let swing = ((p - axis.origin).dot(x) * along.dot(y) - (p - axis.origin).dot(y) * along.dot(x)).abs();
        let off = |t: f64| {
            let (q, angle) = self.unwound(p + along * t);
            (self.of.meridian.within(q), q.x, angle)
        };
        let (mut all, mut open) = (vec![], vec![(0.0, far)]);
        for _ in 0..OFTEN {
            let Some((a, b)) = open.pop() else { return Some(all) };
            let (middle, reach) = (0.5 * (a + b), 0.5 * (b - a));
            let (by, out, angle) = off(middle);
            let near = (out - reach).max(0.0);
            let turn = if near > 0.0 { swing / (near * near) } else { f64::INFINITY };
            // Behind the axis the surface ends, and another turn of it would begin.
            let whole = self.climb == 0.0 || angle.abs() + turn * reach < PI;
            let speed = 1.0 + self.climb.abs() * turn;
            if whole && by.abs() > speed * reach {
                continue;
            }
            // How fast it comes nearer, and how much that may change: the ray bends in the half plane, and an arc bends too.
            let round = match &self.of.meridian {
                Meridian::Line(_) => 0.0,
                Meridian::Arc { circle, .. } => 1.0 / (circle.radius - by.abs() - speed * reach).max(0.0),
            };
            let bends = speed * speed * round + (1.0 + 2.0 * self.climb.abs() * turn) / near;
            if whole && bends.is_finite() {
                let at = p + along * middle;
                let rate = self.front(at).dot(along).abs() * Vec2::new(1.0, self.lean(self.unwound(at).0)).length();
                if by.abs() > (rate + 0.5 * bends * reach) * reach {
                    continue;
                }
                if rate > bends * reach {
                    all.push([a, b]);
                    continue;
                }
            }
            if b - a > SHORT {
                open.extend([(a, middle), (middle, b)]);
                continue;
            }
            // No face goes so far round.
            if whole || near == 0.0 {
                all.push([a, b]);
            }
        }
        None
    }
}

impl Course {
    /// The same edge farther along; a part of an ellipse or a helix is not asked.
    fn lifted(&self, by: Vec3) -> Option<Course> {
        match self {
            Course::Straight(ends) => Some(Course::Straight(ends.map(|p| p + by))),
            Course::Round(arc) => {
                let mut arc = *arc;
                arc.circle.frame.origin = arc.circle.frame.origin + by;
                Some(Course::Round(arc))
            }
            Course::Oval(_) | Course::Helix(_) => None,
        }
    }
}

/// Where a helix meets a flat face's plane, or a cylinder about its own axis; `None` for any other.
pub(crate) fn helix_meets(h: &Helix, surface: &Surface, limit: f64) -> Option<Option<Vec<Point3>>> {
    match surface {
        Surface::Plane(p) => {
            let all = h.stops(p.normal().vec(), p.signed_distance(h.axis.origin)).into_iter().map(|t| h.at(t));
            Some(Some(all.filter(|q| p.signed_distance(*q).abs() <= limit).collect()))
        }
        Surface::Cylinder(c) if c.turned().beside(&h.axis, limit) => {
            Some(if (h.radius - c.radius).abs() <= limit { None } else { Some(vec![]) })
        }
        Surface::Cylinder(_) | Surface::Turned(_) => None,
        Surface::Rising(_) => unreachable!("asked of the surface"),
    }
}

/// The farthest a helix gets from a surface that its ends lie on.
pub(crate) fn helix_strays(h: &Helix, surface: &Surface) -> f64 {
    match surface {
        Surface::Plane(p) => {
            let (low, high) = h.reach(p.normal().vec());
            let from = p.signed_distance(h.axis.origin);
            (from + low).abs().max((from + high).abs())
        }
        Surface::Cylinder(c) => {
            let ends = [h.axis.origin, h.axis.origin + h.axis.z() * (h.climb * h.sweep)];
            c.out(ends[0]).max(c.out(ends[1])) + (h.radius - c.radius).abs()
        }
        Surface::Turned(_) => f64::INFINITY,
        Surface::Rising(r) => r.strays(&Course::Helix(*h)),
    }
}

/// The turned surface a patch that does not rise lies on.
impl From<Turned> for Rising {
    fn from(of: Turned) -> Rising {
        Rising { of, climb: 0.0 }
    }
}
