//! Curves that are neither straight nor round: a piece of an ellipse, and a cubic with two control points.
//!
//! Each runs over `t` in `[0, 1]` and returns its stored ends exactly there, as a segment and an arc do, but its `t` is
//! not the share of its length: an ellipse's follows its own angle, a cubic's is its own parameter. A piece cut off
//! keeps an even share of it, so a place named by its parameter is found again on the piece.
//!
//! What has no closed form is found on [`Free::stretches`], on each of which the curve turns little and about keeps its pace.

use crate::area::{arc_sweep, theta_minus_sin};
use crate::curve::Refusal;
use crate::interval::Box2;
use crate::num::{Roots, atan2, bracketed_root, cos, quadratic, sin};
use crate::tol::{Tol, in_plane};
use crate::vec::{Dir2, Point2, Vec2};
use std::f64::consts::{FRAC_PI_2, FRAC_PI_8, PI, TAU};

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

impl Way {
    /// How far from an ellipse a point lies, by how fast the ellipse's own measure grows there. A cubic goes from any point.
    pub fn off(self, p: Point2) -> f64 {
        let Way::Ellipse { center, long, ratio, .. } = self else { return 0.0 };
        let (u, a) = (unit(p, center, long, ratio), long.length());
        let r = u.distance(Point2::ORIGIN);
        (r - 1.0).abs() * r / Vec2::new(u.x / a, u.y / (a * ratio)).length()
    }

    /// A box that a curve on it from `start` to `end` never leaves.
    pub fn hull(self, start: Point2, end: Point2) -> Box2 {
        match self {
            Way::Ellipse { center, long, ratio, .. } => {
                let short = long.perp() * ratio;
                let half = Vec2::new(Vec2::new(long.x, short.x).length(), Vec2::new(long.y, short.y).length());
                Box2 { min: center - half, max: center + half }.with(start).with(end)
            }
            Way::Cubic { a, b } => Box2 { min: start, max: start }.with(a).with(b).with(end),
        }
    }

    /// The same from the other end.
    pub fn reversed(self) -> Way {
        match self {
            Way::Ellipse { center, long, ratio, ccw } => Way::Ellipse { center, long, ratio, ccw: !ccw },
            Way::Cubic { a, b } => Way::Cubic { a: b, b: a },
        }
    }

    /// The same where a similarity puts each point; `over` when that turns the plane over.
    pub fn moved(self, point: impl Fn(Point2) -> Point2, over: bool) -> Way {
        match self {
            Way::Ellipse { center, long, ratio, ccw } => {
                let to = point(center);
                Way::Ellipse { center: to, long: point(center + long) - to, ratio, ccw: ccw != over }
            }
            Way::Cubic { a, b } => Way::Cubic { a: point(a), b: point(b) },
        }
    }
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
        if let Way::Ellipse { long, ratio, .. } = way {
            let (a, b) = (long.length(), long.length() * ratio);
            // The first also refuses a ratio that is no number.
            if !(b > tol.mm() && a > tol.mm()) {
                return Err(Refusal::Degenerate);
            }
        }
        // A point at the centre is no number of mm off, and off all the same.
        if ![start, end].into_iter().all(|p| way.off(p) <= tol.mm()) {
            return Err(Refusal::OffCircle);
        }
        let made = Free::through(start, way, end);
        let b = made.bbox();
        if in_plane(b.min) && in_plane(b.max) { Ok(made) } else { Err(Refusal::OutOfSpace) }
    }

    /// The curve between points already known to lie on it, unchecked.
    pub fn through(start: Point2, way: Way, end: Point2) -> Free {
        let (mut from, mut sweep) = (0.0, 0.0);
        if let Way::Ellipse { center, long, ratio, ccw } = way {
            let [u, v] = [start, end].map(|p| unit(p, center, long, ratio));
            (from, sweep) = (atan2(u.y, u.x), arc_sweep(u, v, Point2::ORIGIN, ccw));
        }
        Free { start, end, way, from, sweep }
    }

    /// The curve as it was stored, unchecked: for one read back from its exact bytes, since a cut piece keeps angles its
    /// new ends may not give to the bit.
    pub fn stored(start: Point2, way: Way, end: Point2, from: f64, sweep: f64) -> Free {
        Free { start, end, way, from, sweep }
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

    /// An ellipse's angle at the start, in its own measure; 0 for a cubic.
    pub fn from(&self) -> f64 {
        self.from
    }

    /// How far an ellipse turns in its own measure, counter-clockwise above 0; 0 for a cubic.
    pub fn sweep(&self) -> f64 {
        self.sweep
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
                Way::Cubic { a, b } => {
                    let (first, mid, last) = (self.start.lerp(a, t), a.lerp(b, t), b.lerp(self.end, t));
                    first.lerp(mid, t).lerp(mid.lerp(last, t), t)
                }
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

    /// A box the curve never leaves, at once: round the whole ellipse, or round a cubic's four points.
    pub fn hull(&self) -> Box2 {
        self.way.hull(self.start, self.end)
    }

    /// The parameters that part the curve where it turns back along `axis`, 0 and 1 among them: between two of them it
    /// only rises or only falls.
    pub fn turns(&self, axis: Vec2) -> impl Iterator<Item = f64> {
        let [mut s, mut t] = self.square_to(axis);
        if let (Some(a), Some(b)) = (s, t)
            && b < a
        {
            (s, t) = (t, s);
        }
        [Some(0.0), s, t, Some(1.0)].into_iter().flatten()
    }

    /// Where the curve, rising or falling along `axis` from `s` to `t`, reaches `height` on it.
    pub fn level(&self, axis: Vec2, height: f64, s: f64, t: f64) -> Point2 {
        let above = |t: f64| self.at(t).to_vec().dot(axis) - height;
        self.at(bracketed_root(above, s, t, 1e-16).unwrap_or(s))
    }

    /// The area between the curve and its chord, positive where it bows to the right of its way, and that area's first
    /// moment about the start.
    pub fn cap(&self) -> (f64, Vec2) {
        if let Way::Ellipse { center, long, ratio, .. } = self.way {
            let across = short(long, ratio);
            let scale = long.length() * across.length();
            let area = 0.5 * scale * theta_minus_sin(self.sweep);
            // As a circle's in the ellipse's own measure.
            let w = unit(self.end, center, long, ratio) - unit(self.start, center, long, ratio);
            let about_centre = (long * w.y - across * w.x) * (scale * w.length_squared() / 12.0);
            return (area, about_centre + (center - self.start) * area);
        }
        // Slivers from the start, each a triangle: a polynomial that the rule sums exactly.
        let (mut area, mut moment) = (0.0, Vec2::ZERO);
        for (at, weight) in GAUSS {
            for t in [0.5 - 0.5 * at, 0.5 + 0.5 * at] {
                let arm = self.at(t) - self.start;
                let sliver = arm.cross(self.speed(t)) * weight * if at == 0.0 { 0.125 } else { 0.25 };
                area += sliver;
                moment += arm * (sliver * 2.0 / 3.0);
            }
        }
        (area, moment)
    }

    /// The curve as cubics end to end, each by its two control points and its end, for what draws no ellipse. A cubic is
    /// its own; an ellipse's lie within a ten-millionth of its long axis.
    pub fn cubics(&self) -> Vec<[Point2; 3]> {
        if let Way::Cubic { a, b } = self.way {
            return vec![[a, b, self.end]];
        }
        let n = (self.sweep.abs() / FRAC_PI_8 - 1e-9).ceil().max(1.0) as u32;
        let step = 1.0 / f64::from(n);
        let angle = self.sweep.abs() * step / 4.0;
        // On the unit circle a handle is 4/3 tan(angle / 4) long, for a turn of one a second.
        let arm = 4.0 / 3.0 * sin(angle) / cos(angle) / self.sweep.abs();
        let piece = |k: u32| {
            let [s, e] = [k, k + 1].map(|k| f64::from(k) * step);
            [self.at(s) + self.speed(s) * arm, self.at(e) - self.speed(e) * arm, self.at(e)]
        };
        (0..n).map(piece).collect()
    }

    /// The points of a chain of chords inside the curve, each chord no farther than about `off` from it and turning by a
    /// degree at least.
    pub fn chords(&self, off: f64) -> Vec<Point2> {
        let stretches = self.stretches();
        let mut out = Vec::new();
        for w in stretches.windows(2) {
            // A stretch turns by half a radian at most: its bow is at most a sixteenth of its length, and shrinks with
            // the square of the count.
            let long = self.speed(0.5 * (w[0] + w[1])).length() * (w[1] - w[0]);
            let n = (long / (16.0 * off)).sqrt().ceil().clamp(1.0, 30.0) as u32;
            out.extend((1..=n).map(|k| self.at(w[0] + (w[1] - w[0]) * f64::from(k) / f64::from(n))));
        }
        out.pop();
        out
    }

    /// The same curve run from its end to its start.
    pub fn reversed(&self) -> Free {
        Free {
            start: self.end,
            end: self.start,
            way: self.way.reversed(),
            from: self.from + self.sweep,
            sweep: -self.sweep,
        }
    }

    /// The place on the curve where it has crossed itself: its two parameters, the smaller first. A cubic does so once
    /// at most, an ellipse never.
    pub fn crossing(&self) -> Option<[f64; 2]> {
        let Way::Cubic { a, b } = self.way else { return None };
        // The cubic as u t³ + v t² + w t from its start. Two parameters of one point have the sum s and the product p
        // with u (s² − p) + v s + w = 0.
        let (first, mid, last) = (a - self.start, b - a, self.end - b);
        let (u, v, w) = (last - mid * 2.0 + first, (mid - first) * 3.0, first * 3.0);
        let side = u.cross(v);
        let (sum, rest) = (-u.cross(w) / side, v.cross(w) / side);
        match quadratic(1.0, -sum, sum * sum - rest) {
            Roots::Two(s, t) if s >= 0.0 && t <= 1.0 => Some([s, t]),
            _ => None,
        }
    }

    /// How fast the speed changes at `t`.
    fn gain(&self, t: f64) -> Vec2 {
        match self.way {
            Way::Ellipse { long, ratio, .. } => self.turned(long, short(long, ratio), t) * (-self.sweep * self.sweep),
            Way::Cubic { a, b } => {
                let [u, v, w] = [a - self.start, b - a, self.end - b];
                ((v - u) * (1.0 - t) + (w - v) * t) * 6.0
            }
        }
    }

    /// How fast the direction turns over the length at `t`: one over the radius, above 0 to the left; 0 where the curve
    /// stands still.
    pub fn bend(&self, t: f64) -> f64 {
        let speed = self.speed(t);
        let pace = speed.length();
        if pace > 0.0 { speed.cross(self.gain(t)) / (pace * pace * pace) } else { 0.0 }
    }

    /// The point and the speed at `t`, an ellipse's from one sine and one cosine.
    fn place(&self, t: f64) -> (Point2, Vec2) {
        let Way::Ellipse { center, long, ratio, .. } = self.way else { return (self.at(t), self.speed(t)) };
        let (angle, wide) = (self.from + self.sweep * t, short(long, ratio));
        let (c, s) = (cos(angle), sin(angle));
        let at = if t <= 0.0 {
            self.start
        } else if t >= 1.0 {
            self.end
        } else {
            center + (long * c + wide * s)
        };
        (at, (wide * c + -long * s) * self.sweep)
    }

    /// The curve made ready to be asked for its nearest point many times.
    pub fn near(&self) -> Near<'_> {
        let mut parts = Vec::new();
        let look = |t: f64| {
            let (at, speed) = self.place(t);
            Look { t, at, speed, gain: self.gain(t) }
        };
        let mut before = look(0.0);
        for w in self.stretches().windows(2) {
            for k in 1..=LOOKS {
                let after = look(w[0] + (w[1] - w[0]) * f64::from(k) / f64::from(LOOKS));
                let (mid, speed) = self.place(0.5 * (before.t + after.t));
                // From its middle no place of a part is farther off: a stretch runs at most at twice the pace it has there.
                let reach = 0.5 * PACE * speed.length() * (after.t - before.t);
                parts.push(Part { ends: [before, after], mid, reach });
                before = after;
            }
        }
        Near { free: self, parts }
    }

    /// Where a line from `p` meets the curve at a right angle.
    pub fn square_from(&self, p: Point2) -> Vec<f64> {
        self.near().zeros(p, Vec2::dot, 1.0, f64::INFINITY)
    }

    /// Where a line from `p` touches the curve.
    pub fn touched_from(&self, p: Point2) -> Vec<f64> {
        self.near().zeros(p, Vec2::cross, 0.0, f64::INFINITY)
    }

    /// The parameter and point nearest to `p`, the first of several as near.
    pub fn nearest(&self, p: Point2) -> (f64, Point2) {
        self.near().nearest(p)
    }

    /// The piece from `s` to `t` between the points `a` and `b`, which lie there within the tolerance.
    pub fn piece(&self, [s, t]: [f64; 2], a: Point2, b: Point2) -> Free {
        let turned = |t: f64| self.from + self.sweep * t;
        let way = match self.way {
            Way::Cubic { .. } => {
                // Its speed at both ends, over the share it has of the parameter.
                let share = (t - s) / 3.0;
                Way::Cubic { a: a + self.speed(s) * share, b: b - self.speed(t) * share }
            }
            way => way,
        };
        Free { start: a, end: b, way, from: turned(s), sweep: self.sweep * (t - s) }
    }

    /// The two pieces either side of `t`; they share the point at `t` exactly. Refused when a piece would be no longer
    /// than the tolerance.
    pub fn split(&self, t: f64, tol: Tol) -> Result<(Free, Free), Refusal> {
        let m = self.at(t);
        if self.start.distance(m) <= tol.mm() || m.distance(self.end) <= tol.mm() {
            return Err(Refusal::Degenerate);
        }
        Ok((self.piece([0.0, t], self.start, m), self.piece([t, 1.0], m, self.end)))
    }
}

/// A place looked at, with how fast the speed changes there.
#[derive(Clone, Copy)]
struct Look {
    t: f64,
    at: Point2,
    speed: Vec2,
    gain: Vec2,
}

/// The curve between two places looked at. All of it lies within `reach` of `mid`.
struct Part {
    ends: [Look; 2],
    mid: Point2,
    reach: f64,
}

/// A curve with its parts looked at, to be asked for its nearest point many times.
pub struct Near<'a> {
    free: &'a Free,
    parts: Vec<Part>,
}

impl Near<'_> {
    /// Every parameter where `f`, told of the way there from `p` and the speed, passes 0, on the parts that come within `most`
    /// of `p`. Between two places looked at a pair of zeros may hide, and does only where the slope turns: there `f` is asked
    /// where it comes nearest to 0.
    fn zeros(&self, p: Point2, f: fn(Vec2, Vec2) -> f64, own: f64, most: f64) -> Vec<f64> {
        let of = |t: f64| {
            let (at, speed) = self.free.place(t);
            f(at - p, speed)
        };
        let slope = |at: Point2, speed: Vec2, gain: Vec2| f(at - p, gain) + own * speed.length_squared();
        let slope_at = |t: f64| {
            let (at, speed) = self.free.place(t);
            slope(at, speed, self.free.gain(t))
        };
        let mut out: Vec<f64> = Vec::new();
        let mut find = |s: f64, e: f64| {
            if let Some(t) = bracketed_root(of, s, e, 1e-16)
                && out.last() != Some(&t)
            {
                out.push(t);
            }
        };
        for Part { ends: [s, e], mid, reach } in &self.parts {
            if mid.distance(p) - reach > most {
                continue;
            }
            let (side, last) = (f(s.at - p, s.speed), f(e.at - p, e.speed));
            if side.signum() != last.signum() || side == 0.0 || last == 0.0 {
                find(s.t, e.t);
            } else if slope(s.at, s.speed, s.gain) * side.signum() < 0.0
                && slope(e.at, e.speed, e.gain) * side.signum() > 0.0
                && let Some(mid) = bracketed_root(slope_at, s.t, e.t, 1e-12)
            {
                find(s.t, mid);
                find(mid, e.t);
            }
        }
        out
    }

    /// Whether the curve may come within `most` of `p`.
    pub fn reaches(&self, p: Point2, most: f64) -> bool {
        self.parts.iter().any(|part| part.mid.distance(p) - part.reach <= most)
    }

    /// As [`Free::nearest`]. Only the parts that can come as near as the nearest middle are searched.
    pub fn nearest(&self, p: Point2) -> (f64, Point2) {
        let most = self.parts.iter().fold(f64::INFINITY, |m, part| m.min(part.mid.distance(p)));
        let mut best = (0.0, self.free.start);
        for t in self.zeros(p, Vec2::dot, 1.0, most).into_iter().chain([1.0]) {
            let at = self.free.at(t);
            if at.distance(p) < best.1.distance(p) {
                best = (t, at);
            }
        }
        best
    }
}
