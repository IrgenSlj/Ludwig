//! Where a whole ellipse meets a line or another ellipse, in closed form but for the last step of each root.
//!
//! In the other curve's own measure a point of the first goes round by its cosine and sine, so how far it is outside is a
//! sum of the second degree in both. By the tangent of the half angle that is a polynomial of the fourth degree, on two
//! halves of the ellipse where the tangent stays within 1.

use crate::curve::Line2;
use crate::free::{Free, Way};
use crate::num::{bracketed_root, cos, sin};
use crate::vec::{Point2, Point3, Vec2, Vec3};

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
        let mut found = vec![];
        for side in [1.0, -1.0] {
            let (d, e) = (d * side, e * side);
            let p = [a + d + f, 2.0 * (b + e), 2.0 * (2.0 * c - a + f), 2.0 * (e - b), a - d + f];
            let mut at = vec![];
            places(&p, &mut at);
            found.extend(at.into_iter().map(|t| {
                let k = side / (1.0 + t * t);
                self.center + x * ((1.0 - t) * (1.0 + t) * k) + y * (2.0 * t * k)
            }));
        }
        found
    }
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
