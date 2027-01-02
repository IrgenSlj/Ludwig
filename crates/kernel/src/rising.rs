//! Faces that rise as they turn: the top of a ramp, the side of a spring. Each point carried back round the axis to the
//! frame's x, and down by what it climbed on the way, comes to lie on the meridian: so what is asked of the surface is
//! asked in that half plane. What rises evenly with it comes to one point there, or one line, as with a turned face. The half plane
//! may lean back about its way out, and then a point is carried back until it comes to lie in it.

use crate::body::Course;
use crate::draft::{Meridian, Rising, Surface, Turned};
use crate::surface::SLANT;
use crate::turned::{half, lifted, spoke};
use ludwig_math::helix::Helix;
use ludwig_math::num::{atan2, bracketed_root, cos, sin};
use ludwig_math::sorted::sort_by;
use ludwig_math::tol::Tol;
use ludwig_math::transform::Frame;
use ludwig_math::vec::{Dir2, Dir3, Point2, Point3, Vec2, Vec3};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// In so many parts one looks for the places where a rising tube is farthest out one way.
const PARTS: u32 = 48;

/// A ray is halved until a part is this short, mm, or until it has been halved so often that it runs along the surface.
const SHORT: f64 = 1e-3;
const OFTEN: usize = 20_000;
/// So often at the most the angle is mended by which a point lies ahead of its half plane.
const MENDS: usize = 40;

/// What is known of the surface all through a ball, for a ray that goes through its middle.
struct Room {
    /// Whether all of it lies on this one turn of the surface; and how near to the axis, at the least.
    whole: bool,
    near: f64,
    /// How fast a point comes nearer in the half plane, for each mm it goes, and how much that may change.
    speed: f64,
    turns: f64,
}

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

impl Rising {
    /// How the half plane lies at an angle: its way out, its way up, and the way it is carried on.
    pub(crate) fn sides(&self, angle: f64) -> [Vec3; 3] {
        let (z, out) = (self.of.axis.z(), spoke(&self.of.axis, angle));
        let (round, k, s) = (z.vec().cross(out), self.tilt.x(), self.tilt.y());
        [out, z * k - round * s, round * k + z * s]
    }

    /// How a place in the half plane goes on, for each radian: along the plane, and square to it.
    pub(crate) fn pace(&self, q: Point2) -> (Vec2, f64) {
        let (k, s) = (self.tilt.x(), self.tilt.y());
        (Vec2::new(q.y * s, self.climb * k - q.x * s), q.x * k + self.climb * s)
    }

    /// How far from the axis a place in the half plane lies.
    pub(crate) fn wide(&self, q: Point2) -> f64 {
        if self.tilt.y() == 0.0 { q.x } else { Vec2::new(q.x, q.y * self.tilt.y()).length() }
    }

    /// What a place in the half plane follows, from an angle of it on.
    pub(crate) fn helix(&self, q: Point2, from: f64, sweep: f64) -> Helix {
        let behind = if self.tilt.y() == 0.0 { 0.0 } else { atan2(q.y * self.tilt.y(), q.x) };
        let foot = q.y * self.tilt.x() + self.climb * from;
        Helix { axis: self.of.axis, radius: self.wide(q), foot, climb: self.climb, from: from - behind, sweep }
    }

    /// Where a point lies in the half plane once it is carried back, and the angle it was at.
    pub(crate) fn unwound(&self, p: Point3) -> (Point2, f64) {
        let (q, angle) = half(&self.of.axis, p);
        let up = q.y - self.climb * angle;
        if self.tilt.y() == 0.0 {
            return (Point2::new(q.x, up), angle);
        }
        // The plane that holds the point is `on` farther round than the point itself, so that r k sin(on) + c s on = s up. The left
        // side grows ever slower up to a quarter turn, so that each step stays short of the answer. Farther up or down than that no
        // such plane has the point on this side of the axis, and it counts as beside it.
        let (k, s, c) = (self.tilt.x(), self.tilt.y(), self.climb);
        let mut on: f64 = 0.0;
        for _ in 0..MENDS {
            let by = (s * up - q.x * k * sin(on) - c * s * on) / (q.x * k * cos(on) + c * s);
            on = (on + by).clamp(-FRAC_PI_2, FRAC_PI_2);
            if by.is_nan() || by.abs() <= 1e-15 || on.abs() == FRAC_PI_2 {
                break;
            }
        }
        let on = if on.is_nan() { 0.0 } else { on };
        (Point2::new(q.x * cos(on), k * (up - c * on) + s * q.x * sin(on)), angle + on)
    }

    /// The surface the meridian would sweep about its own way up from where it is at an angle: there the two are alike.
    fn laid(&self, angle: f64) -> Turned {
        let [out, up, _] = self.sides(angle);
        let axis = &self.of.axis;
        let foot = axis.origin + axis.z() * (self.climb * angle);
        let up = Dir3::new(up).unwrap_or(axis.z());
        Turned { axis: Frame::new(foot, up, Dir3::new(out)), meridian: self.of.meridian }
    }

    /// The point at an angle and a place on the meridian.
    pub(crate) fn at(&self, angle: f64, s: f64) -> Point3 {
        self.wound(self.of.meridian.at(s), angle)
    }

    /// The point at an angle that a place in the half plane is carried to.
    pub(crate) fn wound(&self, q: Point2, angle: f64) -> Point3 {
        let (axis, out) = (&self.of.axis, spoke(&self.of.axis, angle));
        let up = q.y * self.tilt.x() + self.climb * angle;
        axis.origin + out * q.x + axis.z() * up - axis.z().vec().cross(out) * (q.y * self.tilt.y())
    }

    /// How far off it a point close to it lies, positive on the side of the solid: less than in the half plane, as it
    /// leans.
    pub(crate) fn within(&self, p: Point3) -> f64 {
        let (q, _) = self.unwound(p);
        self.of.meridian.within(q) / Vec2::new(1.0, self.lean(q)).length()
    }

    /// How much the way out of the solid leans back against the way on, for one out in the half plane.
    fn lean(&self, q: Point2) -> f64 {
        let (along, on) = self.pace(q);
        self.of.meridian.front(q).dot(along) / on
    }

    /// Which way it looks at a point of it, out of the solid.
    pub(crate) fn front(&self, p: Point3) -> Vec3 {
        let (q, angle) = self.unwound(p);
        let (n, steep) = self.slope(q, angle);
        n * (1.0 / steep)
    }

    /// The same where the point lies in the half plane, and how much longer than one it is left.
    fn slope(&self, q: Point2, angle: f64) -> (Vec3, f64) {
        let (n, lean, [out, up, on]) = (self.of.meridian.front(q), self.lean(q), self.sides(angle));
        (out * n.x + up * n.y - on * lean, Vec2::new(1.0, lean).length())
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
        let laid = self.laid(self.unwound(middle).1);
        let on = laid.axis.y().vec();
        let ((low, high), own) = (edge.reach(on), laid.axis.origin.to_vec().dot(on));
        laid.strays(edge).max((low - own).abs()).max((high - own).abs())
    }

    /// Where an edge meets it, for a helix that rises with it or an edge in one of its half planes; `None` for any other. The inner `None` is an edge that keeps to it all along.
    pub(crate) fn meets(&self, edge: &Course, limit: f64, tol: Tol) -> Option<Option<Vec<Point3>>> {
        if let Course::Helix(h) = edge {
            // It lies on the surface or beside it, for as far as this one turn goes, and then again beyond.
            let on = |angle: &f64| self.within(h.at(*angle)).abs() <= limit;
            let parts = || self.turns(h).into_iter().filter(on).map(|angle| h.at(angle)).collect();
            return self.beside(h, limit).then(|| Some(parts()));
        }
        let out = |p: &Point3| half(&self.of.axis, *p).0.x;
        let far = [edge.middle(), edge.at(0.0)].into_iter().max_by(|a, b| out(a).total_cmp(&out(b)))?;
        let laid = self.laid(self.unwound(far).1);
        let (curve, turn) = laid.upright(edge, limit)?;
        let hits = self.of.meridian.meets(&curve, tol);
        Some(hits.map(|all| all.into_iter().map(|q| lifted(&laid.axis, q, turn)).collect()))
    }

    /// Whether all of it is known to lie farther than this from a point; `None` where the point lies so far round that another turn of it
    /// would begin.
    pub(crate) fn keeps_off(&self, p: Point3, reach: f64) -> Option<bool> {
        let (q, angle) = self.unwound(p);
        let room = self.room(p, (q, angle), None, reach);
        let clear = room.whole && self.of.meridian.within(q).abs() > room.speed * reach;
        (room.whole || room.near == 0.0).then_some(clear)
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
        let (k, s) = (self.tilt.x(), self.tilt.y());
        let looks = |angle: f64| Vec2::new(out * cos(angle - way), z * k + s * out * sin(angle - way));
        let slope = |angle: f64, sign: f64| {
            let (d, aside) = (looks(angle), -out * sin(angle - way));
            let (l, up) = (d.length(), s * d.x);
            let round = sign * circle.radius * d.x * aside + sign * circle.radius * d.y * up;
            circle.center.x * aside + circle.center.y * up + self.climb * z + if l > 0.0 { round / l } else { 0.0 }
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

    /// Where one with a straight meridian lies level to `n` all along that, as a point of each such place.
    pub(crate) fn level(&self, n: Vec3) -> Vec<Point3> {
        let (axis, Meridian::Line(line)) = (&self.of.axis, &self.of.meridian) else { return vec![] };
        // How far a step along the meridian gets along `n` goes up and down once a turn: it is nothing both here and close by only where
        // that is farthest up or down.
        let way = atan2(axis.y().vec().dot(n), axis.x().vec().dot(n));
        let on = atan2(line.dir.y() * self.tilt.y(), line.dir.x());
        let at = |half: f64| self.wound(line.origin, way + on + half);
        [at(0.0), at(PI)].into_iter().filter(|p| self.front(*p).cross(n).length() <= 1e-6).collect()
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
        let (mut all, mut open) = (vec![], vec![(0.0, far)]);
        for _ in 0..OFTEN {
            let Some((a, b)) = open.pop() else { return Some(all) };
            let (middle, reach) = (0.5 * (a + b), 0.5 * (b - a));
            let at = p + along * middle;
            let (q, angle) = self.unwound(at);
            let by = self.of.meridian.within(q);
            let Room { whole, near, speed, turns } = self.room(at, (q, angle), Some(swing), reach);
            if whole && by.abs() > speed * reach {
                continue;
            }
            // How fast it comes nearer, and how much that may change: the ray bends in the half plane, and an arc bends too.
            let round = match &self.of.meridian {
                Meridian::Line(_) => 0.0,
                Meridian::Arc { circle, .. } => 1.0 / (circle.radius - by.abs() - speed * reach).max(0.0),
            };
            let bends = speed * speed * round + turns;
            if whole && bends.is_finite() {
                let rate = self.slope(q, angle).0.dot(along).abs();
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

    /// What holds within `reach` of the point `p`, which comes back to `q` in the half plane at `angle`. A ray goes round the axis by
    /// `swing` over the square of its distance from it; without one it may go any way.
    fn room(&self, p: Point3, (q, angle): (Point2, f64), swing: Option<f64>, reach: f64) -> Room {
        let leans = self.tilt.y() != 0.0;
        let (out, angle) = if leans { half(&self.of.axis, p) } else { (q, angle) };
        let near = (out.x - reach).max(0.0);
        let turn = match swing {
            _ if near == 0.0 => f64::INFINITY,
            Some(swing) => swing / (near * near),
            None => 1.0 / near,
        };
        // Behind the axis the surface ends, and another turn of it would begin.
        let whole = self.climb == 0.0 || angle.abs() + turn * reach < PI;
        if !leans {
            let speed = 1.0 + self.climb.abs() * turn;
            return Room { whole, near, speed, turns: (1.0 + 2.0 * self.climb.abs() * turn) / near };
        }
        let (k, s, c) = (self.tilt.x(), self.tilt.y().abs(), self.climb.abs());
        let past = s * (out.y - self.climb * angle).abs() - (out.x * k + c * s * FRAC_PI_2);
        if near > 0.0 && past > Vec2::new(k, s * Vec2::new(1.0, c / near).length()).length() * reach {
            // So far up or down the half plane reaches none of it on this side of the axis: it is clear of the surface.
            return Room { whole, near, speed: 0.0, turns: f64::INFINITY };
        }
        // A point comes nearer by no more than this where it stays as near to where it began as this lets it get: close by that holds
        // for little more than how fast it does here, farther off for half as much again.
        let (along, on) = self.pace(q);
        let here = Vec2::new(1.0, along.length() / on).length();
        let holds = |speed: &f64| {
            let (far, least) = (speed * reach, on - k * speed * reach);
            least > 0.0 && Vec2::new(1.0, (along.length() + s * far) / least).length() <= *speed
        };
        let speed = Some(1.1 * here).filter(holds).unwrap_or(1.5 * here);
        // Where the half plane ends at the axis what lies beyond counts as beside it, and goes up and down by no more than this.
        let inside = q.x > speed * reach;
        let speed = if inside { speed } else { speed.max(Vec2::new(1.0, k * c / near).length()) };
        let far = speed * reach;
        let least = on - k * far;
        let steep = (along.length() + s * far) / least;
        if !(least > 0.0 && Vec2::new(1.0, steep).length() <= speed) {
            return Room { whole: false, near: 0.0, speed, turns: f64::INFINITY };
        }
        let turns = if inside { (1.0 + k * steep * (1.0 + speed) + s * speed) / least } else { f64::INFINITY };
        Room { whole, near, speed, turns }
    }
}

impl Course {
    /// No part of it is longer than this share of it.
    pub(crate) fn longest(&self) -> f64 {
        match self {
            Course::Straight([a, b]) => a.distance(*b),
            Course::Round(arc) => arc.circle.radius * arc.sweep,
            Course::Oval(arc) => arc.long.length().max(arc.short.length()) * arc.sweep.abs(),
            Course::Helix(h) => h.length(),
            Course::Fitted(f) => {
                let legs = f.points().windows(2).map(|w| w[0].distance(w[1]));
                3.0 * f.whole() * legs.fold(0.0, f64::max)
            }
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
        Rising { of, climb: 0.0, tilt: Dir2::X }
    }
}
