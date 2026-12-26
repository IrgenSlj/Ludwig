//! A helix: what a point follows that goes round an axis and climbs evenly. The corners of a ramp and of a spring run on one.

use crate::interval::Box3;
use crate::num::{acos, asin, atan2, bracketed_root, cos, sin};
use crate::sorted::sort_by;
use crate::transform::Frame;
use crate::vec::{Dir3, Point3, Vec2, Vec3};
use std::f64::consts::{PI, TAU};

/// Round the frame's z from the angle `from` on through `sweep`, which is above zero and may be more than a turn: `foot` high along
/// the axis where it starts, and `climb` higher a radian, or lower where that is below zero.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Helix {
    pub axis: Frame,
    pub radius: f64,
    pub foot: f64,
    pub climb: f64,
    pub from: f64,
    pub sweep: f64,
}

impl Helix {
    fn height(&self, angle: f64) -> f64 {
        self.foot + self.climb * (angle - self.from)
    }

    pub fn at(&self, angle: f64) -> Point3 {
        self.axis.to_world(Point3::new(self.radius * cos(angle), self.radius * sin(angle), self.height(angle)))
    }

    pub fn ends(&self) -> [Point3; 2] {
        [self.at(self.from), self.at(self.from + self.sweep)]
    }

    pub fn middle(&self) -> Point3 {
        self.at(self.from + 0.5 * self.sweep)
    }

    /// The angle within it at which it comes nearest to `p`.
    pub fn nearest(&self, p: Point3) -> f64 {
        let l = self.axis.to_local(p);
        let (out, way) = (Vec2::new(l.x, l.y).length(), atan2(l.y, l.x));
        let pull = self.radius * out;
        // Half the square of the distance, but for what is alike everywhere, and what that grows by with the angle.
        let far = |t: f64| 0.5 * (self.height(t) - l.z) * (self.height(t) - l.z) - pull * cos(t - way);
        let slope = |t: f64| pull * sin(t - way) + self.climb * (self.height(t) - l.z);
        // The slope itself turns round where `pull · cos + climb²` is nothing: between two such places it is nothing once at most.
        let turn = if pull > 0.0 { -self.climb * self.climb / pull } else { -1.0 };
        let mut stops = vec![self.from, self.from + self.sweep];
        if turn > -1.0 {
            let aside = acos(turn);
            stops.extend(self.each(way + aside).chain(self.each(way - aside)));
        }
        sort_by(&mut stops, f64::total_cmp);
        let still = stops.windows(2).filter_map(|w| bracketed_root(slope, w[0], w[1], 1e-14));
        let ends = [self.from, self.from + self.sweep];
        still.chain(ends).min_by(|s, t| far(*s).total_cmp(&far(*t))).unwrap_or(self.from)
    }

    /// Every angle within it that points the way this one does.
    fn each(&self, angle: f64) -> impl Iterator<Item = f64> + use<> {
        let (from, to) = (self.from, self.from + self.sweep);
        let first = angle + ((from - angle) / TAU).ceil() * TAU;
        (0..).map(move |k| first + TAU * f64::from(k)).take_while(move |t| *t <= to)
    }

    pub fn distance(&self, p: Point3) -> f64 {
        self.at(self.nearest(p)).distance(p)
    }

    /// How far a part `angle` wide bows out from its chord, at the most.
    pub fn bow(&self, angle: f64) -> f64 {
        0.125 * self.radius * angle * angle
    }

    /// The least and the greatest of `n · (p − the frame's origin)` over it.
    pub fn reach(&self, n: Vec3) -> (f64, f64) {
        let along = self.still(n).into_iter().map(|t| (self.at(t) - self.axis.origin).dot(n));
        along.fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), x| (low.min(x), high.max(x)))
    }

    /// The angles within it, ascending, where `n · (p − the frame's origin) + level` is zero or stands still, and both
    /// ends.
    pub fn stops(&self, n: Vec3, level: f64) -> Vec<f64> {
        let still = self.still(n);
        let off = |t: f64| (self.at(t) - self.axis.origin).dot(n) + level;
        let zero = still.windows(2).filter_map(|w| bracketed_root(off, w[0], w[1], 1e-14));
        let mut all: Vec<f64> = zero.chain(still.iter().copied()).collect();
        sort_by(&mut all, f64::total_cmp);
        all.dedup();
        all
    }

    /// The angles within it, ascending, where it goes neither along `n` nor against it, and both ends.
    pub fn still(&self, n: Vec3) -> Vec<f64> {
        let axis = &self.axis;
        let [a, b, up] = [axis.x() * self.radius, axis.y() * self.radius, axis.z().vec()].map(|d| n.dot(d));
        let (most, top) = (Vec2::new(a, b).length(), atan2(b, a));
        // It stands still that way where the way round takes back what the climb gives.
        let steep = up * self.climb;
        let turns = (steep.abs() < most).then(|| asin(steep / most));
        let still = turns.into_iter().flat_map(|t| self.each(top + t).chain(self.each(top + PI - t)));
        let mut all: Vec<f64> = still.chain([self.from, self.from + self.sweep]).collect();
        sort_by(&mut all, f64::total_cmp);
        all
    }

    /// Which way it goes at an angle, of length one, and how it bends there: to its axis, by one over the radius of its bend.
    pub fn bends(&self, angle: f64) -> [Vec3; 2] {
        let (x, y) = (self.axis.x(), self.axis.y());
        let long = Vec2::new(self.radius, self.climb).length();
        let on = (y * cos(angle) - x * sin(angle)) * self.radius + self.axis.z() * self.climb;
        [on * (1.0 / long), -(x * cos(angle) + y * sin(angle)) * (self.radius / (long * long))]
    }

    /// The smallest box along the axes that holds it.
    pub fn bounds(&self) -> Box3 {
        let c = self.axis.origin;
        let [x, y, z] = [Dir3::X, Dir3::Y, Dir3::Z].map(|n| self.reach(n.vec()));
        Box3 { min: Point3::new(c.x + x.0, c.y + y.0, c.z + z.0), max: Point3::new(c.x + x.1, c.y + y.1, c.z + z.1) }
    }

    pub fn length(&self) -> f64 {
        self.sweep * Vec2::new(self.radius, self.climb).length()
    }
}
