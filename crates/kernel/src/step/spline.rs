//! The curves of a STEP file that no closed form of ours holds, as cubics end to end: a spline of any degree, with weights or
//! without, and the open curves of a cone. One of degree three or less without weights comes over as it is.

use super::read::{Told, Unread};
use super::solid::Space;
use super::text::Value;
use crate::fitted::NEAR;
use ludwig_math::fitted::{Fitted, Place};
use ludwig_math::transform::Frame;
use ludwig_math::vec::{Point3, Vec3};

/// No program writes a higher degree.
const DEGREE: usize = 25;

/// A point times its weight, and the weight.
type Weighed = [f64; 4];

struct Spline {
    degree: usize,
    points: Vec<Weighed>,
    /// Every knot as often as it counts.
    knots: Vec<f64>,
    weighed: bool,
}

/// What a spline's line says, whether it is told in one piece or in several.
pub(super) fn spline(space: &Space, id: usize) -> Result<Fitted, Unread> {
    let file = space.file;
    let knotted = file.of(id, "B_SPLINE_CURVE_WITH_KNOTS").map_err(|_| file.unknown(id))?;
    let (form, first, many) = match file.of(id, "B_SPLINE_CURVE") {
        Ok(form) => (form, 0, 0),
        Err(_) => (knotted, 1, 6),
    };
    let degree = form.number(first)?;
    let degree = (1..=DEGREE).find(|d| *d as f64 == degree).ok_or(form.wanted("a degree"))?;
    let places: Vec<Point3> = form.all(first + 1)?.into_iter().map(|p| space.point(p)).collect::<Result<_, _>>()?;
    let weights = match file.of(id, "RATIONAL_B_SPLINE_CURVE") {
        Ok(told) => numbers(told, 0)?,
        Err(_) => vec![1.0; places.len()],
    };
    if weights.len() != places.len() || weights.iter().any(|w| *w <= 0.0) {
        return Err(form.wanted("a weight for every point"));
    }
    let wanted = || knotted.wanted("knots that fit its points");
    let (many, at) = (numbers(knotted, many)?, numbers(knotted, many + 1)?);
    if many.len() != at.len() || at.windows(2).any(|w| w[0] >= w[1]) {
        return Err(wanted());
    }
    let mut knots = vec![];
    for (many, at) in many.iter().zip(&at) {
        // More than one end takes bounds the sum too.
        let many = (1..=degree + 1).find(|n| *n as f64 == *many).ok_or_else(wanted)?;
        knots.extend(std::iter::repeat_n(*at, many));
    }
    if places.len() <= degree || knots.len() != places.len() + degree + 1 {
        return Err(wanted());
    }
    let weighed = weights.iter().any(|w| *w != weights[0]);
    let points = places.iter().zip(&weights).map(|(p, w)| {
        let w = if weighed { *w } else { 1.0 };
        [p.x * w, p.y * w, p.z * w, w]
    });
    let points = points.collect();
    Spline { degree, points, knots, weighed }.fitted().ok_or(form.wanted("a curve without a halt"))
}

fn numbers(told: Told, i: usize) -> Result<Vec<f64>, Unread> {
    let one = |v: &Value| if let Value::Number(x) = v { Ok(*x) } else { Err(told.wanted("a list of numbers")) };
    told.list(i)?.iter().map(one).collect()
}

/// The branch of a hyperbola that lies on the way of its frame's x, `long` from its middle, between two places.
pub(super) fn hyperbola(at: &Frame, [long, wide]: [f64; 2], ends: [Point3; 2]) -> Option<Fitted> {
    open(at, ends, |y| {
        let far = (1.0 + (y / wide) * (y / wide)).sqrt();
        [long * far, long * y / (wide * wide * far)]
    })
}

/// A parabola round the way of its frame's x, its focus so far from its top, between two places.
pub(super) fn parabola(at: &Frame, focus: f64, ends: [Point3; 2]) -> Option<Fitted> {
    open(at, ends, |y| [0.25 * y * y / focus, 0.5 * y / focus])
}

/// A curve told by how far along x it is at each y, and how fast that grows.
fn open(at: &Frame, ends: [Point3; 2], x: impl Fn(f64) -> [f64; 2]) -> Option<Fitted> {
    let place = |y: f64| {
        let [far, grows] = x(y);
        Place { at: at.to_world(Point3::new(far, y, 0.0)), speed: at.x() * grows + at.y().vec() }
    };
    let [from, to] = ends.map(|p| at.to_local(p).y);
    if from < to {
        return Fitted::to(place, [from, to], NEAR);
    }
    Some(Fitted::to(place, [to, from], NEAR)?.reversed())
}

impl Spline {
    /// The polar form of the piece that starts at knot `k`: linear in each of its places, and with all of them one the curve itself.
    /// (De Boor's steps, each with a place of its own.)
    fn polar(&self, k: usize, places: impl Fn(usize) -> f64) -> Weighed {
        let p = self.degree;
        let mut own = [[0.0; 4]; DEGREE + 1];
        own[..=p].copy_from_slice(&self.points[k - p..=k]);
        for r in 1..=p {
            let t = places(r - 1);
            for j in (r..=p).rev() {
                let (low, high) = (self.knots[j + k - p], self.knots[j + k + 1 - r]);
                let share = (t - low) / (high - low);
                // At an end it is the one point or the other, to the bit.
                own[j] = [0, 1, 2, 3].map(|i| own[j - 1][i] * (1.0 - share) + own[j][i] * share);
            }
        }
        own[p]
    }

    fn fitted(&self) -> Option<Fitted> {
        let mut points: Vec<Point3> = vec![];
        for k in self.degree..self.points.len() {
            let ends = [self.knots[k], self.knots[k + 1]];
            if ends[0] < ends[1] {
                let piece = self.piece(k, ends)?;
                points.extend(&piece[usize::from(!points.is_empty())..]);
            }
        }
        Fitted::new(points)
    }

    /// The control points from one knot to the next.
    fn piece(&self, k: usize, [a, b]: [f64; 2]) -> Option<Vec<Point3>> {
        // So many of the places at the far end and the others at the near one.
        let corner = |n: usize| {
            let [x, y, z, _] = self.polar(k, |i| if i < self.degree - n { a } else { b });
            Point3::new(x, y, z)
        };
        if !self.weighed && self.degree <= 3 {
            return Some(match self.degree {
                1 => {
                    let (p, q) = (corner(0), corner(1));
                    vec![p, p.lerp(q, 1.0 / 3.0), p.lerp(q, 2.0 / 3.0), q]
                }
                2 => {
                    let [p, m, q] = [0, 1, 2].map(corner);
                    vec![p, p.lerp(m, 2.0 / 3.0), q.lerp(m, 2.0 / 3.0), q]
                }
                _ => [0, 1, 2, 3].map(corner).into(),
            });
        }
        let last = self.degree - 1;
        let place = |t: f64| {
            let [low, high] = [a, b].map(|end| self.polar(k, |i| if i == last { end } else { t }));
            let share = (t - a) / (b - a);
            let on = [0, 1, 2, 3].map(|i| low[i] * (1.0 - share) + high[i] * share);
            let at = Vec3::new(on[0], on[1], on[2]) * (1.0 / on[3]);
            let grows = [0, 1, 2, 3].map(|i| (high[i] - low[i]) * (self.degree as f64 / (b - a)));
            let speed = (Vec3::new(grows[0], grows[1], grows[2]) - at * grows[3]) * (1.0 / on[3]);
            Place { at: Point3::ORIGIN + at, speed }
        };
        Some(Fitted::to(place, [a, b], NEAR)?.points().to_vec())
    }
}
