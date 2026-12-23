//! Curves that are neither straight nor round: a piece of an ellipse, and a cubic with two control points.
//!
//! Each runs over `t` in `[0, 1]` and returns its stored ends exactly there, as a segment and an arc do, but its `t` is
//! not the share of its length: an ellipse's follows its own angle, a cubic's is its own parameter. A piece cut off
//! keeps an even share of it, so a place named by its parameter is found again on the piece.
//!
//! What has no closed form is found on [`Free::stretches`], on each of which the curve turns little and about keeps its pace.

use crate::area::arc_sweep;
use crate::curve::Refusal;
use crate::interval::Box2;
use crate::num::{Roots, atan2, bracketed_root, cos, quadratic, sin};
use crate::tol::{Tol, in_plane};
use crate::vec::{Dir2, Point2, Vec2};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// How far a stretch may turn: the cosine of 30 degrees.
const TURN: f64 = 0.866_025_403_784_438_6;
/// How much faster a stretch may run at one place than at another.
const PACE: f64 = 2.0;
/// Halvings of the parameter: beyond them lies a cusp, where a curve turns at once.
const HALVINGS: u8 = 24;
/// Parts of a stretch looked at for a nearest point of their own.
const LOOKS: u8 = 4;
/// The places and weights of the five-point Gauss rule on `[-1, 1]`, its middle first.
const GAUSS: [(f64, f64); 3] = [
    (0.0, 0.568_888_888_888_888_9),
    (0.538_469_310_105_683_1, 0.478_628_670_499_366_47),
    (0.906_179_845_938_664, 0.236_926_885_056_189_08),
];

/// What a free curve follows between its ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Way {
    /// An ellipse about `center`: `long` goes from there to an end of one axis, and the other axis is `ratio` times as
    /// long. It runs counter-clockwise or clockwise.
    Ellipse { center: Point2, long: Vec2, ratio: f64, ccw: bool },
    /// A cubic that leaves its start towards `a` and comes to its end from `b`.
    Cubic { a: Point2, b: Point2 },
}

/// A checked piece of such a curve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Free {
    start: Point2,
    end: Point2,
    way: Way,
    /// An ellipse's angle at the start, and how far it turns from there, clockwise below 0.
    from: f64,
    sweep: f64,
}

/// The other axis of an ellipse.
fn short(long: Vec2, ratio: f64) -> Vec2 {
    long.perp() * ratio
}

/// `p` in an ellipse's own measure, where the ellipse is the unit circle.
fn unit(p: Point2, center: Point2, long: Vec2, ratio: f64) -> Point2 {
    let (d, across) = (p - center, short(long, ratio));
    Point2::new(d.dot(long) / long.length_squared(), d.dot(across) / across.length_squared())
}

impl Free {
    pub fn new(start: Point2, way: Way, end: Point2, tol: Tol) -> Result<Free, Refusal> {
        let bent = match way {
            Way::Ellipse { center, long, .. } => in_plane(center) && in_plane(center + long),
            Way::Cubic { a, b } => in_plane(a) && in_plane(b),
        };
        if !in_plane(start) || !in_plane(end) || !bent {
            return Err(Refusal::OutOfSpace);
        }
        if start.distance(end) <= tol.mm() {
            return Err(Refusal::Degenerate);
        }
        let (mut from, mut sweep) = (0.0, 0.0);
        if let Way::Ellipse { center, long, ratio, ccw } = way {
            let (a, b) = (long.length(), long.length() * ratio);
            // The first also refuses a ratio that is no number.
            if !(b > tol.mm() && a > tol.mm()) {
                return Err(Refusal::Degenerate);
            }
            let [u, v] = [start, end].map(|p| unit(p, center, long, ratio));
            // How far off the ellipse a point lies, by how fast its own measure grows there.
            let off = |u: Point2| {
                let r = u.distance(Point2::ORIGIN);
                (r - 1.0).abs() * r / Vec2::new(u.x / a, u.y / b).length()
            };
            // A point at the centre is no number of mm off, and off all the same.
            if ![u, v].into_iter().all(|u| off(u) <= tol.mm()) {
                return Err(Refusal::OffCircle);
            }
            (from, sweep) = (atan2(u.y, u.x), arc_sweep(u, v, Point2::ORIGIN, ccw));
        }
        let made = Free { start, end, way, from, sweep };
        let b = made.bbox();
        if in_plane(b.min) && in_plane(b.max) { Ok(made) } else { Err(Refusal::OutOfSpace) }
    }

    pub fn start(&self) -> Point2 {
        self.start
    }

    pub fn end(&self) -> Point2 {
        self.end
    }

    pub fn way(&self) -> Way {
        self.way
    }

    /// The point at `t`, which is clamped to `[0, 1]`.
    pub fn at(&self, t: f64) -> Point2 {
        if t <= 0.0 {
            self.start
        } else if t >= 1.0 {
            self.end
        } else {
            match self.way {
                Way::Ellipse { center, long, ratio, .. } => center + self.turned(long, short(long, ratio), t),
                Way::Cubic { a, b } => halved(self.start, a, b, self.end, t)[2],
            }
        }
    }

    /// `x` and `y` by the cosine and the sine of an ellipse's angle at `t`.
    fn turned(&self, x: Vec2, y: Vec2, t: f64) -> Vec2 {
        let angle = self.from + self.sweep * t;
        x * cos(angle) + y * sin(angle)
    }

    /// How fast the point moves as `t` grows, and which way.
    pub fn speed(&self, t: f64) -> Vec2 {
        match self.way {
            Way::Ellipse { long, ratio, .. } => self.turned(short(long, ratio), -long, t) * self.sweep,
            Way::Cubic { .. } => self.pace(t, t),
        }
    }

    /// The middle control vector of a cubic's speed from `s` to `t`; its speed at `t` when they are one.
    fn pace(&self, s: f64, t: f64) -> Vec2 {
        let Way::Cubic { a, b } = self.way else { return self.speed(s) };
        let [u, v, w] = [a - self.start, b - a, self.end - b];
        let (first, second) = (u * (1.0 - s) + v * s, v * (1.0 - s) + w * s);
        (first * (1.0 - t) + second * t) * 3.0
    }

    /// The direction of travel at `t`. Where the curve stands still, as with a control point on its end, it is the way it
    /// leaves or comes.
    pub fn tangent(&self, t: f64) -> Dir2 {
        let t = t.clamp(0.0, 1.0);
        let still = 1e-9 * self.start.distance(self.end);
        let speed = self.speed(t);
        if speed.length() > still
            && let Some(way) = Dir2::new(speed)
        {
            return way;
        }
        let mut step = 1e-6;
        while step < 1.0 {
            let (s, e) = ((t - step).max(0.0), (t + step).min(1.0));
            if let Some(way) = Dir2::new(self.at(e) - self.at(s)) {
                return way;
            }
            step *= 8.0;
        }
        Dir2::new(self.end - self.start).expect("its ends lie apart")
    }

    /// The parameters that part the curve in stretches, 0 and 1 among them: on each it turns by less than 30 degrees and
    /// about keeps its pace.
    pub fn stretches(&self) -> Vec<f64> {
        let mut out = vec![0.0];
        self.part(0.0, 1.0, HALVINGS, &mut out);
        out
    }

    fn part(&self, s: f64, t: f64, halvings: u8, out: &mut Vec<f64>) {
        let ways = [self.speed(s), self.pace(s, t), self.speed(t)];
        let near = |u: Vec2, v: Vec2| u.dot(v) >= TURN * u.length() * v.length();
        let [u, v, w] = ways.map(Vec2::length);
        let gentle = near(ways[0], ways[1])
            && near(ways[1], ways[2])
            && near(ways[0], ways[2])
            && u.max(v).max(w) <= PACE * u.min(v).min(w);
        if halvings == 0 || gentle && (self.sweep * (t - s)).abs() <= FRAC_PI_2 {
            return out.push(t);
        }
        let mid = 0.5 * (s + t);
        self.part(s, mid, halvings - 1, out);
        self.part(mid, t, halvings - 1, out);
    }

    /// Its length up to `t`.
    pub fn length_to(&self, t: f64) -> f64 {
        let mut sum = 0.0;
        for w in self.stretches().windows(2) {
            let (s, e) = (w[0].min(t), w[1].min(t));
            // Each stretch in four: a hair's turn of the speed, which the rule then sums to the last digits.
            let half = (e - s) / 8.0;
            for k in 0..4 {
                let mid = s + half * f64::from(2 * k + 1);
                for (at, weight) in GAUSS {
                    let one = self.speed(mid + half * at).length();
                    let two = if at == 0.0 { 0.0 } else { self.speed(mid - half * at).length() };
                    sum += (one + two) * weight * half;
                }
            }
        }
        sum
    }

    pub fn length(&self) -> f64 {
        self.length_to(1.0)
    }

    /// The parameter that far along the curve.
    pub fn along(&self, length: f64) -> f64 {
        bracketed_root(|t| self.length_to(t) - length, 0.0, 1.0, 1e-14).unwrap_or(if length > 0.0 { 1.0 } else { 0.0 })
    }

    /// The parameters inside where the curve runs square to `axis`.
    fn square_to(&self, axis: Vec2) -> [Option<f64>; 2] {
        let two = match self.way {
            Way::Ellipse { long, ratio, .. } => {
                let angle = atan2(short(long, ratio).dot(axis), long.dot(axis));
                [angle, angle + PI].map(|a| {
                    let turn = (a - self.from) * self.sweep.signum();
                    let turn = turn - TAU * (turn / TAU).floor();
                    Some(turn / self.sweep.abs())
                })
            }
            Way::Cubic { a, b } => {
                let [u, v, w] = [a - self.start, b - a, self.end - b].map(|d| d.dot(axis));
                match quadratic(u - 2.0 * v + w, 2.0 * (v - u), u) {
                    Roots::None => [None, None],
                    Roots::One(t) => [Some(t), None],
                    Roots::Two(s, t) => [Some(s), Some(t)],
                }
            }
        };
        two.map(|t| t.filter(|t| (0.0..=1.0).contains(t)))
    }

    /// The ends, and each place inside where it turns back in x or y.
    pub fn bbox(&self) -> Box2 {
        let mut b = Box2 { min: self.start, max: self.start }.with(self.end);
        for axis in [Dir2::X, Dir2::Y] {
            for t in self.square_to(axis.vec()).into_iter().flatten() {
                b = b.with(self.at(t));
            }
        }
        b
    }

    /// The same curve run from its end to its start.
    pub fn reversed(&self) -> Free {
        let way = match self.way {
            Way::Ellipse { center, long, ratio, ccw } => Way::Ellipse { center, long, ratio, ccw: !ccw },
            Way::Cubic { a, b } => Way::Cubic { a: b, b: a },
        };
        Free { start: self.end, end: self.start, way, from: self.from + self.sweep, sweep: -self.sweep }
    }

    /// The parameter and point nearest to `p`, the first of several as near.
    pub fn nearest(&self, p: Point2) -> (f64, Point2) {
        // Below 0 while the curve comes nearer.
        let leaving = |t: f64| (self.at(t) - p).dot(self.speed(t));
        let mut best = (0.0, self.start);
        let mut offer = |t: f64| {
            let at = self.at(t);
            if at.distance(p) < best.1.distance(p) {
                best = (t, at);
            }
        };
        for w in self.stretches().windows(2) {
            let look = |k: u8| w[0] + (w[1] - w[0]) * f64::from(k) / f64::from(LOOKS);
            let mut was = leaving(w[0]);
            for k in 1..=LOOKS {
                let is = leaving(look(k));
                if was < 0.0
                    && is >= 0.0
                    && let Some(t) = bracketed_root(leaving, look(k - 1), look(k), 1e-16)
                {
                    offer(t);
                }
                was = is;
            }
            offer(w[1]);
        }
        best
    }

    /// The two pieces either side of `t`; they share the point at `t` exactly. Refused when a piece would be no longer
    /// than the tolerance.
    pub fn split(&self, t: f64, tol: Tol) -> Result<(Free, Free), Refusal> {
        let m = self.at(t);
        if self.start.distance(m) <= tol.mm() || m.distance(self.end) <= tol.mm() {
            return Err(Refusal::Degenerate);
        }
        let (one, two) = match self.way {
            Way::Cubic { a, b } => {
                let [first, second, _, third, fourth] = halved(self.start, a, b, self.end, t);
                (Way::Cubic { a: first, b: second }, Way::Cubic { a: third, b: fourth })
            }
            way => (way, way),
        };
        let turned = self.sweep * t;
        Ok((
            Free { end: m, way: one, sweep: turned, ..*self },
            Free { start: m, way: two, from: self.from + turned, sweep: self.sweep - turned, ..*self },
        ))
    }
}

/// A cubic cut at `t`: the first piece's two control points, the point itself, and the second piece's two.
fn halved(start: Point2, a: Point2, b: Point2, end: Point2, t: f64) -> [Point2; 5] {
    let (first, mid, fourth) = (start.lerp(a, t), a.lerp(b, t), b.lerp(end, t));
    let (second, third) = (first.lerp(mid, t), mid.lerp(fourth, t));
    [first, second, second.lerp(third, t), third, fourth]
}
