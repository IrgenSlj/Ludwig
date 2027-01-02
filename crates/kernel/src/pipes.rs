//! Two round bodies of any size whose axes are at an angle. What they have in common is four arcs, always: a point of both lies so far
//! along the line square to the two axes, and there at one of two places on either circle. All four go over one stretch of that line,
//! and where the stretch ends with one of the bodies, two arcs go on into each other.
//!
//! On an arc the angle round either axis only grows or only falls, so each is an edge; where one ends the whole curve turns back round
//! one of the axes.

use crate::bores::{Bore, Bored};
use crate::draft::{Cylinder, Surface};
use crate::fitted::NEAR;
use crate::oval::{STEEP, Turn};
use crate::surface::parallel;
use ludwig_math::fitted::{Fitted, Place};
use ludwig_math::num::{atan2, cos, sin};
use ludwig_math::sorted::sort_by;
use ludwig_math::vec::{Dir3, Point3, Vec3};
use std::cmp::Ordering;
use std::f64::consts::PI;

/// On which side of each axis an arc lies.
const SIDES: [[f64; 2]; 4] = [[1.0, 1.0], [1.0, -1.0], [-1.0, 1.0], [-1.0, -1.0]];

/// How two round bodies stand to each other.
pub(crate) enum Stand {
    /// No two bars with axes at an angle, and no bar and a cone with two axes.
    Other,
    Apart,
    /// They touch in a point, or cross in a figure of eight, or nearly so; or they lean too little to be told.
    Untold,
    Cross(Pipes),
}

/// How far one of the circles reaches beyond the stretch, at its start and at its end: nothing where the stretch ends with it.
#[derive(Clone, Copy, Debug)]
struct Beyond {
    start: f64,
    end: f64,
}

/// The curve two round bodies meet in, parted into arcs that go one way round both axes.
#[derive(Clone, Debug)]
pub(crate) enum Pipes {
    Bars(Bars),
    Bore(Box<Bore>),
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Bars {
    /// On the first axis, nearest to the second.
    origin: Point3,
    /// Square to both axes, from the first to the second by the way they turn.
    across: Vec3,
    /// Square to the first axis and to `across`.
    beside: Vec3,
    axis: Vec3,
    cosine: f64,
    sine: f64,
    /// The stretch along `across`: its middle and half its length.
    middle: f64,
    half: f64,
    beyond: [Beyond; 2],
}

impl Bars {
    fn of(c: &Cylinder, d: &Cylinder, limit: f64) -> Stand {
        // The same bits whichever is asked about first.
        let own = |c: &Cylinder| {
            let (o, z) = (c.axis.origin, c.axis.z().vec());
            [c.radius, o.x, o.y, o.z, z.x, z.y, z.z]
        };
        let first = own(c).iter().zip(&own(d)).map(|(a, b)| a.total_cmp(b)).find(|o| o.is_ne());
        let (c, d) = if first == Some(Ordering::Greater) { (d, c) } else { (c, d) };
        if parallel(c.axis.z(), d.axis.z()) {
            return Stand::Other;
        }
        let (u, v) = (c.axis.z().vec(), d.axis.z().vec());
        let normal = u.cross(v);
        let (Some(across), sine) = (Dir3::new(normal), normal.length()) else { return Stand::Other };
        let across = across.vec();
        let to = d.axis.origin - c.axis.origin;
        let off = to.dot(across);
        let low = (-c.radius).max(off - d.radius);
        let high = c.radius.min(off + d.radius);
        let half = 0.5 * (high - low);
        if half < -0.5 * limit {
            return Stand::Apart;
        }
        let beyond = [
            Beyond { start: low + c.radius, end: c.radius - high },
            Beyond { start: low - (off - d.radius), end: off + d.radius - high },
        ];
        let eight = |end: fn(&Beyond) -> f64| beyond.iter().map(end).fold(0.0, f64::max) <= limit;
        if half <= limit || sine * STEEP < 1.0 || eight(|b| b.start) || eight(|b| b.end) {
            return Stand::Untold;
        }
        Stand::Cross(Pipes::Bars(Bars {
            origin: c.axis.origin + u * (to.cross(v).dot(across) / sine),
            across,
            beside: u.cross(across),
            axis: u,
            cosine: u.dot(v),
            sine,
            middle: 0.5 * (low + high),
            half,
            beyond,
        }))
    }

    /// Where an arc is at `t`, from 0 to π: so told, it leaves each of its ends as smoothly as it passes between them.
    fn at(&self, [a, b]: [f64; 2], t: f64) -> Place {
        let (c, s) = (cos(0.5 * t), sin(0.5 * t));
        let wide = 2.0 * self.half;
        // How far aside of an axis, and how fast that grows.
        let aside = |b: &Beyond| {
            let root = |beyond: f64, part: f64| {
                let root = (beyond + wide * part * part).sqrt();
                (root, if beyond == 0.0 { 1.0 / wide.sqrt() } else { part / root })
            };
            let ((p, c_by_p), (q, s_by_q)) = (root(b.end, c), root(b.start, s));
            (p * q, self.half * (c * p * s_by_q - s * q * c_by_p))
        };
        let ((y, dy), (w, dw)) = (aside(&self.beyond[0]), aside(&self.beyond[1]));
        let along = |y: f64, w: f64| (b * w - a * y * self.cosine) / self.sine;
        let x = self.middle - self.half * (c - s) * (c + s);
        Place {
            at: self.origin + self.across * x + self.beside * (a * y) + self.axis * along(y, w),
            speed: self.across * (wide * s * c) + self.beside * (a * dy) + self.axis * along(dy, dw),
        }
    }

    /// Where on an arc a point comes nearest.
    fn place(&self, arc: [f64; 2], p: Point3) -> f64 {
        let c = ((self.middle - (p - self.origin).dot(self.across)) / self.half).clamp(-1.0, 1.0);
        let mut t = atan2(((1.0 - c) * (1.0 + c)).sqrt(), c);
        for _ in 0..8 {
            let here = self.at(arc, t);
            t = (t + (p - here.at).dot(here.speed) / here.speed.length_squared()).clamp(0.0, PI);
        }
        t
    }

    /// The ends of the arcs, two at each end of the stretch: there the curve turns back, and no edge of either body finds them.
    fn corners(&self) -> Vec<Point3> {
        let end = |t: f64, which: fn(&Beyond) -> f64| {
            // The body that ends there is on neither side of its own axis.
            let first = which(&self.beyond[0]) == 0.0;
            [1.0, -1.0].map(|s| self.at(if first { [1.0, s] } else { [s, 1.0] }, t).at)
        };
        [end(0.0, |b| b.start), end(PI, |b| b.end)].concat()
    }
}

impl Pipes {
    pub fn of(one: &Surface, two: &Surface, limit: f64) -> Stand {
        match (one, two) {
            (Surface::Cylinder(c), Surface::Cylinder(d)) => Bars::of(c, d, limit),
            (Surface::Cylinder(c), Surface::Turned(t)) | (Surface::Turned(t), Surface::Cylinder(c)) => {
                match Bore::of(c, t, limit) {
                    None => Stand::Other,
                    Some(Bored::Apart) => Stand::Apart,
                    Some(Bored::Untold) => Stand::Untold,
                    Some(Bored::Through(bore)) => Stand::Cross(Pipes::Bore(bore)),
                }
            }
            _ => Stand::Other,
        }
    }

    fn arcs(&self) -> std::ops::Range<usize> {
        match self {
            Pipes::Bars(_) => 0..SIDES.len(),
            Pipes::Bore(b) => 0..b.arcs(),
        }
    }

    /// How far its own measure goes along an arc.
    fn whole(&self) -> f64 {
        if let Pipes::Bars(_) = self { PI } else { 1.0 }
    }

    fn at(&self, arc: usize, t: f64) -> Place {
        match self {
            Pipes::Bars(b) => b.at(SIDES[arc], t),
            Pipes::Bore(b) => b.at(arc, t),
        }
    }

    /// Where on an arc a point comes nearest.
    fn place(&self, arc: usize, p: Point3) -> f64 {
        match self {
            Pipes::Bars(b) => b.place(SIDES[arc], p),
            Pipes::Bore(b) => b.place(arc, p),
        }
    }

    /// The same, for a point of the arc.
    fn holds(&self, arc: usize, p: Point3, limit: f64) -> Option<f64> {
        let t = self.place(arc, p);
        (self.at(arc, t).at.distance(p) <= limit).then_some(t)
    }

    /// A part of an arc, as near as edges are made. `None` when it is too sharp or too long to be told.
    fn fitted(&self, arc: usize, ends: [f64; 2]) -> Option<Fitted> {
        let curve = Fitted::to(|t| self.at(arc, t), ends, NEAR)?;
        if let Pipes::Bore(b) = self { curve.parted(|piece| b.wide(piece)) } else { Some(curve) }
    }

    /// The ends of the arcs: there the curve turns back, and no edge of either body finds them.
    pub fn corners(&self) -> Vec<Point3> {
        if let Pipes::Bars(b) = self {
            return b.corners();
        }
        let mut all: Vec<Point3> = vec![];
        for p in self.arcs().flat_map(|arc| [0.0, 1.0].map(|t| self.at(arc, t).at)) {
            // Two arcs go on into each other there.
            if all.iter().all(|q| q.distance(p) > NEAR) {
                all.push(p);
            }
        }
        all
    }

    /// The arcs, as near as edges are made.
    pub fn turns(&self) -> Option<Vec<Turn>> {
        self.arcs().map(|arc| self.fitted(arc, [0.0, self.whole()]).map(Turn::fitted)).collect()
    }

    /// The points near one arc, by how far along it they are.
    pub fn along(&self, arc: usize, points: impl Iterator<Item = (usize, Point3, f64)>) -> Vec<usize> {
        let mut all: Vec<(f64, usize)> =
            points.filter_map(|(n, p, limit)| Some((self.holds(arc, p, limit)?, n))).collect();
        sort_by(&mut all, |a, b| a.0.total_cmp(&b.0));
        all.into_iter().map(|a| a.1).collect()
    }

    /// The edge from one point to another on the arc that has both and passes nearest to where `old` did. `None` where none has, or where
    /// it would run the other way.
    pub fn between(&self, [p, q]: [Point3; 2], old: &Fitted, limit: f64) -> Option<Fitted> {
        let was = old.at(0.5 * old.whole());
        let on = |arc: usize| {
            let (s, t) = (self.holds(arc, p, limit)?, self.holds(arc, q, limit)?);
            Some((self.at(arc, 0.5 * (s + t)).at.distance(was), arc, s, t))
        };
        let (_, arc, s, t) = self.arcs().filter_map(on).min_by(|a, b| a.0.total_cmp(&b.0))?;
        let along = self.at(arc, 0.5 * (s + t)).speed * (t - s);
        if along.dot(old.speed(0.5 * old.whole())) <= 0.0 {
            return None;
        }
        let curve = self.fitted(arc, [s.min(t), s.max(t)])?;
        Some(if t > s { curve } else { curve.reversed() })
    }

    /// The places half way from one point to another on each arc that has both.
    pub fn middles(&self, a: Point3, b: Point3, limit: f64) -> Vec<Point3> {
        let on = |arc: usize| Some(self.at(arc, 0.5 * (self.holds(arc, a, limit)? + self.holds(arc, b, limit)?)).at);
        self.arcs().filter_map(on).collect()
    }
}
