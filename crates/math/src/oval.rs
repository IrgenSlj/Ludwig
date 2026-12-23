//! Where a whole ellipse meets a line or another ellipse, in closed form but for the last step of each root.
//!
//! In the other curve's own measure a point of the first goes round by its cosine and sine, so how far it is outside is a
//! sum of the second degree in both. By the tangent of the half angle that is a polynomial of the fourth degree, on two
//! halves of the ellipse where the tangent stays within 1.

use crate::curve::Line2;
use crate::free::{Free, Way};
use crate::interval::Box3;
use crate::num::{atan2, bracketed_root, cos, normalize_angle, sin};
use crate::sorted::sort_by;
use crate::vec::{Dir3, Point2, Point3, Vec2, Vec3};
use std::f64::consts::{PI, TAU};

/// A whole ellipse: `long` goes from its centre to an end of one axis, the other is `ratio` times as long. A circle has 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Oval {
    pub center: Point2,
    pub long: Vec2,
    pub ratio: f64,
}

/// What an ellipse is asked to meet.
#[derive(Clone, Copy, Debug)]
pub enum Other {
    Line(Line2),
    Oval(Oval),
}

/// Every place where a cubic, by its ends and the two control points between them, may cross or touch the other.
pub fn cubic_meets(points: &[Point2; 4], other: &Other) -> Vec<Point2> {
    // One coordinate of the cubic as a polynomial, its constant first, over -1 to 1.
    let along = |of: &dyn Fn(Point2) -> f64| {
        let [p, a, b, q] = points.map(of);
        let (a, b) = (3.0 * a, 3.0 * b);
        [p + a + b + q, 3.0 * (q - p) + b - a, 3.0 * (p + q) - a - b, a - b + q - p].map(|c| 0.125 * c)
    };
    let mut poly = vec![0.0; 7];
    match other {
        Other::Line(l) => {
            let n = l.dir.vec().perp();
            poly.truncate(4);
            poly.copy_from_slice(&along(&|p| (p - l.origin).dot(n)));
        }
        Other::Oval(o) => {
            for w in o.axes().map(|v| v * (1.0 / v.length_squared())) {
                let own = along(&|p| (p - o.center).dot(w));
                for (i, a) in own.iter().enumerate() {
                    for (j, b) in own.iter().enumerate() {
                        poly[i + j] += a * b;
                    }
                }
            }
            poly[0] -= 1.0;
        }
    }
    let mut at = vec![];
    places(&poly, &mut at);
    let [x, y] = [along(&|p| p.x), along(&|p| p.y)];
    let value = |c: &[f64; 4], t: f64| c.iter().rev().fold(0.0, |sum, c| sum * t + c);
    at.into_iter().map(|t| Point2::new(value(&x, t), value(&y, t))).collect()
}

impl Oval {
    /// The half axes.
    fn axes(&self) -> [Vec2; 2] {
        [self.long, self.long.perp() * self.ratio]
    }

    /// Every place where it may cross or touch the other: all where it does are among them, with a few where the two only
    /// come nearest. Ask each how far off it lies.
    pub fn meets(&self, other: &Other) -> Vec<Point2> {
        let [x, y] = self.axes();
        // How far outside: a cos² + b sin cos + c sin² + d cos + e sin + f.
        let [a, b, c, d, e, f] = match other {
            Other::Line(l) => {
                let n = l.dir.vec().perp();
                [0.0, 0.0, 0.0, x.dot(n), y.dot(n), (self.center - l.origin).dot(n)]
            }
            Other::Oval(o) => {
                let own = o.axes().map(|v| v * (1.0 / v.length_squared()));
                let [m, u, v] = [self.center - o.center, x, y].map(|p| Vec2::new(p.dot(own[0]), p.dot(own[1])));
                [
                    u.length_squared(),
                    2.0 * u.dot(v),
                    v.length_squared(),
                    2.0 * m.dot(u),
                    2.0 * m.dot(v),
                    m.length_squared() - 1.0,
                ]
            }
        };
        round([a, b, c, d, e, f]).into_iter().map(|(cos, sin)| self.center + x * cos + y * sin).collect()
    }
}

/// Where a cos² + b sin cos + c sin² + d cos + e sin + f is zero or stands still, by cosine and sine.
fn round([a, b, c, d, e, f]: [f64; 6]) -> Vec<(f64, f64)> {
    let mut found = vec![];
    for side in [1.0, -1.0] {
        let (d, e) = (d * side, e * side);
        let p = [a + d + f, 2.0 * (b + e), 2.0 * (2.0 * c - a + f), 2.0 * (e - b), a - d + f];
        let mut at = vec![];
        places(&p, &mut at);
        found.extend(at.into_iter().map(|t| {
            let k = side / (1.0 + t * t);
            ((1.0 - t) * (1.0 + t) * k, 2.0 * t * k)
        }));
    }
    found
}

/// Where the polynomial, its constant first, is zero or stands still between -1 and 1: ascending, both ends among them.
fn places(p: &[f64], out: &mut Vec<f64>) {
    let mut still = vec![];
    if p.len() > 2 {
        let slope: Vec<f64> = p.iter().zip(0u8..).skip(1).map(|(c, k)| c * f64::from(k)).collect();
        places(&slope, &mut still);
    } else {
        still.extend([-1.0, 1.0]);
    }
    let value = |t: f64| p.iter().rev().fold(0.0, |sum, c| sum * t + c);
    for w in still.windows(2) {
        out.push(w[0]);
        // Between two such places it only rises or only falls.
        out.extend(bracketed_root(value, w[0], w[1], 1e-16).filter(|t| w[0] < *t && *t < w[1]));
    }
    out.extend(still.last());
}

/// A surface of the second degree at most, by what is zero on it: with `q` the way there from `origin`, the sum of
/// `k (w · q)²` over the squares, and `line · q + level`.
#[derive(Clone, Debug)]
pub struct Form {
    pub origin: Point3,
    pub squares: Vec<(f64, Vec3)>,
    pub line: Vec3,
    pub level: f64,
}

/// A part of an ellipse in space: from `center` by `long · cos + short · sin`, the two square to each other, from the angle
/// `from` on through `sweep`, which is above zero.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OvalArc {
    pub center: Point3,
    pub long: Vec3,
    pub short: Vec3,
    pub from: f64,
    pub sweep: f64,
}

impl OvalArc {
    pub fn at(&self, angle: f64) -> Point3 {
        self.center + self.long * cos(angle) + self.short * sin(angle)
    }

    pub fn ends(&self) -> [Point3; 2] {
        [self.at(self.from), self.at(self.from + self.sweep)]
    }

    pub fn middle(&self) -> Point3 {
        self.at(self.from + 0.5 * self.sweep)
    }

    /// The angle of the point of the whole ellipse nearest to `p`, from 0 to 2π.
    pub fn foot(&self, p: Point3) -> f64 {
        self.nearest_in(p, 0.0, TAU)
    }

    /// The angle within the arc at which it comes nearest to `p`.
    pub fn nearest(&self, p: Point3) -> f64 {
        self.nearest_in(p, self.from, self.sweep)
    }

    fn nearest_in(&self, p: Point3, from: f64, sweep: f64) -> f64 {
        let (a, b, d) = (self.long.length(), self.short.length(), p - self.center);
        let [u, v] = [d.dot(self.long) / a, d.dot(self.short) / b];
        let far = |t: f64| Vec2::new(a * cos(t) - u, b * sin(t) - v).length_squared();
        // Half of what that grows by with the angle.
        let still = round([0.0, (b - a) * (b + a), 0.0, -b * v, a * u, 0.0]);
        let within = still.into_iter().map(|(cos, sin)| normalize_angle(atan2(sin, cos) - from));
        let stops = within.filter(|t| *t <= sweep).chain([0.0, sweep]).map(|t| from + t);
        stops.min_by(|s, t| far(*s).total_cmp(&far(*t))).unwrap_or(from)
    }

    pub fn distance(&self, p: Point3) -> f64 {
        self.at(self.nearest(p)).distance(p)
    }

    /// Whether the arc passes this angle.
    pub fn spans(&self, angle: f64) -> bool {
        normalize_angle(angle - self.from) <= self.sweep
    }

    /// The angle within the arc that comes nearest to this one.
    pub fn within(&self, angle: f64) -> f64 {
        let on = normalize_angle(angle - self.from);
        let past = on > self.sweep;
        self.from
            + if !past {
                on
            } else if on - self.sweep < TAU - on {
                self.sweep
            } else {
                0.0
            }
    }

    /// How far a part `angle` wide bows out from its chord, at the most.
    pub fn bow(&self, angle: f64) -> f64 {
        let s = sin(0.25 * angle);
        2.0 * self.long.length() * s * s
    }

    /// The least and the greatest of `n · (p − centre)` over the arc.
    pub fn reach(&self, n: Vec3) -> (f64, f64) {
        let (a, b) = (n.dot(self.long), n.dot(self.short));
        let along = |t: f64| a * cos(t) + b * sin(t);
        let (from, to) = (along(self.from), along(self.from + self.sweep));
        let (top, most) = (atan2(b, a), Vec2::new(a, b).length());
        let low = if self.spans(top + PI) { -most } else { from.min(to) };
        let high = if self.spans(top) { most } else { from.max(to) };
        (low, high)
    }

    /// The smallest box along the axes that holds the arc.
    pub fn bounds(&self) -> Box3 {
        let c = self.center;
        let [x, y, z] = [Dir3::X, Dir3::Y, Dir3::Z].map(|n| self.reach(n.vec()));
        Box3 { min: Point3::new(c.x + x.0, c.y + y.0, c.z + z.0), max: Point3::new(c.x + x.1, c.y + y.1, c.z + z.1) }
    }

    /// The angles within the arc, ascending, where a form is zero or stands still, and both ends.
    pub fn stops(&self, form: &Form) -> Vec<f64> {
        let d = self.center - form.origin;
        let mut sum =
            [0.0, 0.0, 0.0, form.line.dot(self.long), form.line.dot(self.short), form.line.dot(d) + form.level];
        for (k, w) in &form.squares {
            let [m, u, v] = [d, self.long, self.short].map(|p| w.dot(p));
            let more = [u * u, 2.0 * u * v, v * v, 2.0 * m * u, 2.0 * m * v, m * m];
            sum.iter_mut().zip(more).for_each(|(s, x)| *s += k * x);
        }
        // What it grows by with the angle is zero where it stands still.
        let [a, b, c, d, e, _] = sum;
        let slope = round([b, 2.0 * (c - a), -b, e, -d, 0.0]);
        let all = round(sum).into_iter().chain(slope).map(|(cos, sin)| normalize_angle(atan2(sin, cos) - self.from));
        let mut all: Vec<f64> = all.filter(|t| *t < self.sweep).chain([0.0, self.sweep]).collect();
        sort_by(&mut all, f64::total_cmp);
        all.dedup();
        all.into_iter().map(|t| self.from + t).collect()
    }

    /// The same ellipse on a plane it lies in, whose coordinates `lay` gives.
    pub fn way(&self, center: Point2, lay: impl Fn(Vec3) -> Vec2) -> Way {
        let (long, short) = (lay(self.long), lay(self.short));
        Way::Ellipse { center, long, ratio: short.length() / long.length(), ccw: long.cross(short) > 0.0 }
    }

    pub fn length(&self) -> f64 {
        let (a, b) = (self.long.length(), self.short.length());
        let way = Way::Ellipse { center: Point2::ORIGIN, long: Vec2::new(a, 0.0), ratio: b / a, ccw: true };
        let [p, q] = [self.from, self.from + self.sweep].map(|t| Point2::new(a * cos(t), b * sin(t)));
        Free::stored(p, way, q, self.from, self.sweep).length()
    }
}
