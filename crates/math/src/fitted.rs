//! A curve in space that no equation of the second degree gives, as cubics end to end. It is fitted to the curve it stands for
//! within a tolerance, and from then on it is what it is: seen from anywhere it is cubics again, a box round its control points
//! holds it, and where it meets a plane or a round surface is one polynomial for each cubic.
//!
//! Its parameter goes from 0 to the number of its pieces, one for each.

use crate::interval::Box3;
use crate::num::Sum;
use crate::oval::{Form, stops_of};
use crate::transform::{Frame, Transform};
use crate::vec::{Point3, Vec3};
use std::sync::Arc;

/// So many halvings of the way; a curve that asks for more has a corner.
const HALVINGS: u32 = 16;

/// The control points of one piece: its ends and the two between them.
pub type Piece = [Point3; 4];

#[derive(Clone, Debug, PartialEq)]
pub struct Fitted {
    /// Three for each piece and the last end.
    points: Arc<[Point3]>,
}

/// A place on the curve to be fitted, and which way and how fast it goes on there as its own measure grows.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub at: Point3,
    pub speed: Vec3,
}

fn on([a, b, c, d]: &Piece, t: f64) -> Point3 {
    let s = 1.0 - t;
    // From the nearer end, so that the ends themselves are exact.
    if t <= 0.5 {
        *a + (*b - *a) * (3.0 * s * s * t) + (*c - *a) * (3.0 * s * t * t) + (*d - *a) * (t * t * t)
    } else {
        *d + (*a - *d) * (s * s * s) + (*b - *d) * (3.0 * s * s * t) + (*c - *d) * (3.0 * s * t * t)
    }
}

fn speed([a, b, c, d]: &Piece, t: f64) -> Vec3 {
    let s = 1.0 - t;
    ((*b - *a) * (s * s) + (*c - *b) * (2.0 * s * t) + (*d - *c) * (t * t)) * 3.0
}

/// The part of a piece from one parameter to another.
fn part(piece: &Piece, [from, to]: [f64; 2]) -> Piece {
    let third = (to - from) / 3.0;
    let [a, d] = [from, to].map(|t| on(piece, t));
    [a, a + speed(piece, from) * third, d - speed(piece, to) * third, d]
}

/// One coordinate of a piece as a polynomial, its constant first, over -1 to 1.
pub(crate) fn along([p, a, b, q]: [f64; 4]) -> [f64; 4] {
    let (a, b) = (3.0 * a, 3.0 * b);
    [p + a + b + q, 3.0 * (q - p) + b - a, 3.0 * (p + q) - a - b, a - b + q - p].map(|c| 0.125 * c)
}

/// Nearer than this to the end of a piece, as a share of it, a parameter is that end.
const EDGE: f64 = 1e-9;

impl Fitted {
    /// The curve with these control points: three for each piece and the last end.
    pub fn new(points: Vec<Point3>) -> Option<Fitted> {
        let fits = points.len() >= 4 && points.len() % 3 == 1 && points.iter().all(|p| p.is_finite());
        fits.then(|| Fitted { points: points.into() })
    }

    /// The curve `of` a measure from one value of it to another, as near as `limit` all along. `None` where it has a corner or
    /// stands still.
    pub fn to(of: impl Fn(f64) -> Place, [from, to]: [f64; 2], limit: f64) -> Option<Fitted> {
        let mut points = vec![of(from).at];
        fit(&of, [from, to], limit, HALVINGS, &mut points)?;
        // One that goes right round comes back to its start but for a rounding.
        let (first, last) = (points[0], points.len() - 1);
        if first.distance(points[last]) <= 1e-3 * limit {
            points[last] = first;
        }
        Fitted::new(points)
    }

    pub fn points(&self) -> &[Point3] {
        &self.points
    }

    pub fn count(&self) -> usize {
        self.points.len() / 3
    }

    /// The whole of its parameter.
    pub fn whole(&self) -> f64 {
        self.count() as f64
    }

    pub fn pieces(&self) -> impl Iterator<Item = Piece> + '_ {
        (0..self.count()).map(|i| self.piece(i))
    }

    fn piece(&self, i: usize) -> Piece {
        [0, 1, 2, 3].map(|k| self.points[3 * i + k])
    }

    /// The piece a parameter is in, and how far in.
    fn piece_at(&self, t: f64) -> (usize, f64) {
        let i = (t.max(0.0) as usize).min(self.count() - 1);
        (i, (t - i as f64).clamp(0.0, 1.0))
    }

    pub fn at(&self, t: f64) -> Point3 {
        let (i, t) = self.piece_at(t);
        on(&self.piece(i), t)
    }

    /// Which way and how fast it goes on as the parameter grows.
    pub fn speed(&self, t: f64) -> Vec3 {
        let (i, t) = self.piece_at(t);
        speed(&self.piece(i), t)
    }

    /// Which way it goes at a parameter, of length one, and how it bends there: to where it turns about, by one over the radius of
    /// its bend.
    pub fn bends(&self, t: f64) -> [Vec3; 2] {
        let (i, t) = self.piece_at(t);
        let piece = self.piece(i);
        let [a, b, c, d] = piece;
        let on = speed(&piece, t);
        let way = on * (1.0 / on.length());
        let pace = ((a - b) + (c - b)) * (6.0 * (1.0 - t)) + ((b - c) + (d - c)) * (6.0 * t);
        [way, (pace - way * pace.dot(way)) * (1.0 / on.length_squared())]
    }

    pub fn ends(&self) -> [Point3; 2] {
        [self.points[0], self.points[self.points.len() - 1]]
    }

    pub fn middle(&self) -> Point3 {
        self.at(0.5 * self.whole())
    }

    /// Whether it comes back to where it starts.
    pub fn closed(&self) -> bool {
        let [a, b] = self.ends();
        a == b
    }

    /// The part from one parameter to a greater one. One that comes back to its start goes on beyond it.
    pub fn part(&self, ends: [f64; 2]) -> Option<Fitted> {
        // A rounding past the end of a piece is that end: a piece of no length has no way to go.
        let [from, to] = ends.map(|t| if (t - t.round()).abs() <= EDGE { t.round() } else { t });
        if to <= from {
            if !self.closed() {
                return None;
            }
            let whole = self.whole();
            // At the start or the end itself there is one part alone.
            let (head, tail) = (self.part([from, whole]), self.part([0.0, to]));
            return match (head, tail) {
                (Some(a), Some(b)) => a.then(&b),
                (one, other) => one.or(other),
            };
        }
        Fitted::new(self.stretch([from, to]))
    }

    /// The control points between two parameters, the greater one last; none where they are one.
    fn stretch(&self, [from, to]: [f64; 2]) -> Vec<Point3> {
        let ((i, s), (j, t)) = (self.piece_at(from), self.piece_at(to));
        let mut points = vec![];
        for k in i..=j {
            let ends = [if k == i { s } else { 0.0 }, if k == j { t } else { 1.0 }];
            if ends[0] < ends[1] {
                let piece = if ends == [0.0, 1.0] { self.piece(k) } else { part(&self.piece(k), ends) };
                points.extend(&piece[usize::from(!points.is_empty())..]);
            }
        }
        points
    }

    /// This curve and one that goes on from its end, which is where the other starts but for a rounding.
    pub fn then(&self, next: &Fitted) -> Option<Fitted> {
        Fitted::new(self.points.iter().chain(&next.points[1..]).copied().collect())
    }

    /// The same curve with its pieces halved while they are `wide`. `None` when one is so however short it gets.
    pub fn parted(&self, wide: impl Fn(&Piece) -> bool) -> Option<Fitted> {
        let mut points = vec![self.points[0]];
        for piece in self.pieces() {
            let mut open = vec![(piece, HALVINGS)];
            while let Some((piece, left)) = open.pop() {
                if wide(&piece) {
                    let left = left.checked_sub(1)?;
                    let [a, b] = [[0.0, 0.5], [0.5, 1.0]].map(|half| part(&piece, half));
                    open.extend([(b, left), (a, left)]);
                } else {
                    points.extend(&piece[1..]);
                }
            }
        }
        Fitted::new(points)
    }

    /// The same from its other end.
    pub fn reversed(&self) -> Fitted {
        Fitted { points: self.points.iter().rev().copied().collect() }
    }

    /// The same curve in a frame's own coordinates.
    pub fn within(&self, frame: &Frame) -> Fitted {
        Fitted { points: self.points.iter().map(|p| frame.to_local(*p)).collect() }
    }

    pub fn placed(&self, by: &Transform) -> Fitted {
        Fitted { points: self.points.iter().map(|p| by.apply_point(*p)).collect() }
    }

    /// The parameters, ascending, where a form is zero or stands still, and both ends.
    pub fn stops(&self, form: &Form) -> Vec<f64> {
        let mut all = vec![];
        for (i, piece) in self.pieces().enumerate() {
            let from = piece.map(|p| p - form.origin);
            let mut sum = [0.0; 7];
            let add = |sum: &mut [f64; 7], own: &[f64; 4]| sum.iter_mut().zip(own).for_each(|(s, c)| *s += c);
            add(&mut sum, &along(from.map(|v| form.line.dot(v))));
            sum[0] += form.level;
            for (k, w) in &form.squares {
                let own = along(from.map(|v| w.dot(v)));
                for (a, i) in own.iter().zip(0..) {
                    own.iter().zip(i..).for_each(|(b, n)| sum[n] += k * a * b);
                }
            }
            let sum = if form.squares.is_empty() { &sum[..4] } else { &sum[..] };
            let own = stops_of(sum).into_iter().map(|t| i as f64 + 0.5 * (t + 1.0));
            all.extend(own.filter(|t| i == 0 || *t > i as f64));
        }
        all
    }

    /// The least and the greatest of `n · p` along it.
    pub fn reach(&self, n: Vec3) -> (f64, f64) {
        let o = self.points[0];
        let form = Form { origin: o, squares: vec![], line: n, level: 0.0 };
        let far = self.stops(&form).into_iter().map(|t| n.dot(self.at(t) - o));
        let (low, high) = far.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), x| (a.min(x), b.max(x)));
        let at = n.dot(o.to_vec());
        (at + low, at + high)
    }

    /// The box round its control points, which holds it.
    pub fn bounds(&self) -> Box3 {
        Box3::around(self.points.iter().copied()).expect("four points at the least")
    }

    /// The parameter where it comes nearest to a point.
    pub fn nearest(&self, p: Point3) -> f64 {
        // As far as this it is at most: the ends of the pieces lie on it.
        let ends = self.points.iter().step_by(3).map(|q| q.distance(p));
        let (mut far, mut best) = (f64::INFINITY, 0.0);
        for (i, d) in ends.enumerate() {
            if d < far {
                (far, best) = (d, i as f64);
            }
        }
        for (i, piece) in self.pieces().enumerate() {
            let hull = Box3::around(piece).expect("four points");
            let off = |x: f64, low: f64, high: f64| (low - x).max(x - high).max(0.0);
            let aside = Vec3::new(
                off(p.x, hull.min.x, hull.max.x),
                off(p.y, hull.min.y, hull.max.y),
                off(p.z, hull.min.z, hull.max.z),
            );
            if aside.length() >= far {
                continue;
            }
            // Half of what the square of the distance grows by is zero where it stands still.
            let own = piece.map(|q| q - p);
            let mut sum = [0.0; 7];
            for c in [own.map(|v| v.x), own.map(|v| v.y), own.map(|v| v.z)].map(along) {
                for (a, i) in c.iter().zip(0..) {
                    c.iter().zip(i..).for_each(|(b, n)| sum[n] += a * b);
                }
            }
            for t in stops_of(&sum) {
                let t = 0.5 * (t + 1.0);
                let d = on(&piece, t).distance(p);
                if d < far {
                    (far, best) = (d, i as f64 + t);
                }
            }
        }
        best
    }

    pub fn distance(&self, p: Point3) -> f64 {
        self.at(self.nearest(p)).distance(p)
    }

    /// The chord of the part between two parameters, and how far the curve gets from it at the most.
    pub fn chord(&self, [from, to]: [f64; 2]) -> ([Point3; 2], f64) {
        let ends = [self.at(from), self.at(to)];
        let way = ends[1] - ends[0];
        let long = way.length_squared();
        let off = |p: &Point3| {
            let t = if long > 0.0 { ((*p - ends[0]).dot(way) / long).clamp(0.0, 1.0) } else { 0.0 };
            ends[0].lerp(ends[1], t).distance(*p)
        };
        // The part lies within its control points, two of three of which stand a half farther out than the curve gets.
        (ends, self.stretch([from, to]).iter().map(off).fold(0.0, f64::max))
    }

    pub fn length(&self) -> f64 {
        let mut sum = Sum::default();
        for piece in self.pieces() {
            for (x, w) in FIVE {
                sum.add(0.5 * w * speed(&piece, 0.5 * (1.0 + x)).length());
            }
        }
        sum.value()
    }

    /// In how many chords each piece is drawn so that none lies farther off than `bow` or turns by more than `turn`.
    pub fn chords(&self, bow: f64, turn: f64) -> Vec<usize> {
        let each = |[a, b, c, d]: Piece| {
            let bent = ((a - b) + (c - b)).length().max(((b - c) + (d - c)).length());
            let slow = (b - a).length().min((d - c).length()).max(f64::MIN_POSITIVE);
            let by_bow = (0.75 * bent / bow).sqrt();
            by_bow.max(2.0 * bent / slow / turn).ceil().clamp(1.0, 4096.0) as usize
        };
        self.pieces().map(each).collect()
    }
}

/// The places and weights of the five-point Gauss rule on -1 to 1.
const FIVE: [(f64, f64); 5] = [
    (0.0, 0.568_888_888_888_888_9),
    (0.538_469_310_105_683_1, 0.478_628_670_499_366_47),
    (-0.538_469_310_105_683_1, 0.478_628_670_499_366_47),
    (0.906_179_845_938_664, 0.236_926_885_056_189_08),
    (-0.906_179_845_938_664, 0.236_926_885_056_189_08),
];

/// Adds the pieces from one value of the measure to another. Each leaves and comes along the curve; how strongly is set so that it
/// also passes the curve in between, which for the same distance off needs far fewer pieces than the measure's own speeds.
fn fit(of: &impl Fn(f64) -> Place, [from, to]: [f64; 2], limit: f64, left: u32, out: &mut Vec<Point3>) -> Option<()> {
    let (a, b) = (of(from), of(to));
    let third = (to - from) / 3.0;
    let (out_a, back_b) = (a.speed * third, b.speed * -third);
    let made = |[p, q]: [f64; 2]| [a.at, a.at + out_a * p, b.at + back_b * q, b.at];
    // From a place on the piece to the curve, square to it; the curve's measure there is found from about `s`.
    let miss = |p: Point3, mut s: f64| {
        for _ in 0..4 {
            let c = of(s);
            let on = (p - c.at).dot(c.speed) / c.speed.length_squared();
            s = (s + on).clamp(from.min(to), from.max(to));
        }
        let c = of(s);
        let way = c.speed * (1.0 / c.speed.length());
        let square = move |v: Vec3| v - way * v.dot(way);
        (square(c.at - p), square)
    };
    let guess = |t: f64| from + (to - from) * t;
    let mut size = [1.0; 2];
    for _ in 0..4 {
        let piece = made(size);
        let (mut m, mut r) = ([[0.0; 2]; 2], [0.0; 2]);
        for t in [0.25, 0.5, 0.75] {
            // The angles between them are narrow, so what counts is the way the curve goes at the place found, not nearby.
            let (off, square) = miss(on(&piece, t), guess(t));
            let grows = [out_a * (3.0 * t * (1.0 - t) * (1.0 - t)), back_b * (3.0 * t * t * (1.0 - t))].map(square);
            for i in 0..2 {
                r[i] += grows[i].dot(off);
                (0..2).for_each(|j| m[i][j] += grows[i].dot(grows[j]));
            }
        }
        let det = m[0][0] * m[1][1] - m[0][1] * m[1][0];
        // A straight one passes in between however strongly it leaves.
        if det.abs() <= 1e-12 * m[0][0].max(m[1][1]) * m[0][0].max(m[1][1]) || !det.is_finite() {
            break;
        }
        let by = [(r[0] * m[1][1] - r[1] * m[0][1]) / det, (r[1] * m[0][0] - r[0] * m[1][0]) / det];
        size = [size[0] + by[0], size[1] + by[1]];
        if !size.iter().all(|s| (0.2..5.0).contains(s)) {
            size = [1.0; 2];
            break;
        }
    }
    let piece = made(size);
    let near = (1..8u8).all(|k| {
        let t = 0.125 * f64::from(k);
        miss(on(&piece, t), guess(t)).0.length() <= 0.5 * limit
    });
    if near {
        out.extend(&piece[1..]);
        return Some(());
    }
    let left = left.checked_sub(1)?;
    let middle = 0.5 * (from + to);
    fit(of, [from, middle], limit, left, out)?;
    fit(of, [middle, to], limit, left, out)
}
