//! Two round bodies of any size whose axes are at an angle. What they have in common is four arcs, always: a point of both lies so far
//! along the line square to the two axes, and there at one of two places on either circle. All four go over one stretch of that line,
//! and where the stretch ends with one of the bodies, two arcs go on into each other.
//!
//! On an arc the angle round either axis only grows or only falls, so each is an edge; where one ends the whole curve turns back round
//! one of the axes.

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

/// How two such bodies stand to each other.
pub(crate) enum Stand {
    /// No two round bodies with axes at an angle.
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

#[derive(Clone, Copy, Debug)]
pub(crate) struct Pipes {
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

impl Pipes {
    pub fn of(one: &Surface, two: &Surface, limit: f64) -> Stand {
        let (Surface::Cylinder(c), Surface::Cylinder(d)) = (one, two) else { return Stand::Other };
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
        Stand::Cross(Pipes {
            origin: c.axis.origin + u * (to.cross(v).dot(across) / sine),
            across,
            beside: u.cross(across),
            axis: u,
            cosine: u.dot(v),
            sine,
            middle: 0.5 * (low + high),
            half,
            beyond,
        })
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
    pub fn corners(&self) -> [Point3; 4] {
        let end = |t: f64, which: fn(&Beyond) -> f64| {
            // The body that ends there is on neither side of its own axis.
            let first = which(&self.beyond[0]) == 0.0;
            [1.0, -1.0].map(|s| self.at(if first { [1.0, s] } else { [s, 1.0] }, t).at)
        };
        let ([a, b], [c, d]) = (end(0.0, |b| b.start), end(PI, |b| b.end));
        [a, b, c, d]
    }

    /// The four arcs, as near as edges are made. `None` when one is too sharp or too long to be told.
    pub fn turns(&self) -> Option<[Turn; 4]> {
        let [a, b, c, d] = SIDES.map(|s| Fitted::to(|t| self.at(s, t), [0.0, PI], NEAR).map(Turn::fitted));
        Some([a?, b?, c?, d?])
    }

    /// The points near one arc, by how far along it they are.
    pub fn along(&self, arc: usize, points: impl Iterator<Item = (usize, Point3, f64)>) -> Vec<usize> {
        let mut all: Vec<(f64, usize)> = points
            .filter_map(|(n, p, limit)| {
                let t = self.place(SIDES[arc], p);
                (self.at(SIDES[arc], t).at.distance(p) <= limit).then_some((t, n))
            })
            .collect();
        sort_by(&mut all, |a, b| a.0.total_cmp(&b.0));
        all.into_iter().map(|a| a.1).collect()
    }

    /// The edge from one point to another on the arc that has both and passes nearest to where `old` did. `None` where none has, or where
    /// it would run the other way.
    pub fn between(&self, [p, q]: [Point3; 2], old: &Fitted, limit: f64) -> Option<Fitted> {
        let was = old.at(0.5 * old.whole());
        let on = |arc: [f64; 2]| {
            let [s, t] = [p, q].map(|p| self.place(arc, p));
            let holds = [(s, p), (t, q)].iter().all(|(t, p)| self.at(arc, *t).at.distance(*p) <= limit);
            holds.then(|| (self.at(arc, 0.5 * (s + t)).at.distance(was), arc, s, t))
        };
        let (_, arc, s, t) = SIDES.into_iter().filter_map(on).min_by(|a, b| a.0.total_cmp(&b.0))?;
        let along = self.at(arc, 0.5 * (s + t)).speed * (t - s);
        if along.dot(old.speed(0.5 * old.whole())) <= 0.0 {
            return None;
        }
        let curve = Fitted::to(|t| self.at(arc, t), [s.min(t), s.max(t)], NEAR)?;
        Some(if t > s { curve } else { curve.reversed() })
    }

    /// The places half way from one point to another on each arc that has both.
    pub fn middles(&self, a: Point3, b: Point3, limit: f64) -> Vec<Point3> {
        let on = |arc: [f64; 2]| {
            let [s, t] = [a, b].map(|p| {
                let t = self.place(arc, p);
                (self.at(arc, t).at.distance(p) <= limit).then_some(t)
            });
            Some(self.at(arc, 0.5 * (s? + t?)).at)
        };
        SIDES.into_iter().filter_map(on).collect()
    }
}
