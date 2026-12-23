//! Free curves of a file: an ellipse, a spline, and a circle or an arc in a copy that stretches it.
//!
//! A piece of an ellipse is one, and a spline up to the third degree without weights is a chain of cubics; both are
//! exact (F3). What we have no curve for, a spline with weights or of a higher degree, is drawn as arcs that lie within
//! [`ludwig_plane::biarc::WITHIN`] of it, and that is told (D2h). Its Bézier pieces, which stay exact when stretched,
//! are halved until two arcs, one running smoothly into the other, lie close enough.

use super::blocks::Map;
use super::{DAMAGED, FAR, Record, TILTED, Why, placed_at, point};
use crate::{Point2, Vec2};
use ludwig_math::num as maths;
use ludwig_math::tol::{EXTENT, RESOLUTION, Tol};
use ludwig_plane::biarc::{Biarc, FLAT, off_line};
use ludwig_plane::curve::{Free, Way};
use ludwig_plane::path::Span;
use std::f64::consts::{FRAC_PI_2, TAU};

/// Halvings of a piece: enough to bring one as wide as model space below the resolution.
const HALVINGS: u8 = 48;

/// A control point times its weight, then the weight.
type Held = [f64; 3];
/// The control points of a Bézier piece.
type Piece = Vec<Held>;

fn held(p: Point2) -> Held {
    [p.x, p.y, 1.0]
}

fn let_go([x, y, w]: Held) -> Point2 {
    Point2::new(x / w, y / w)
}

fn mix(a: Held, b: Held, t: f64) -> Held {
    [0, 1, 2].map(|i| a[i] * (1.0 - t) + b[i] * t)
}

fn left(v: Vec2) -> Vec2 {
    Vec2::new(-v.y, v.x)
}

/// Curves end to end as spans, from where they start.
pub(super) struct Drawn {
    pub start: Point2,
    at: Point2,
    pub spans: Vec<Span>,
    /// Whether arcs stand for some of it.
    pub near: bool,
}

impl Drawn {
    pub fn from(start: Point2) -> Drawn {
        Drawn { start, at: start, spans: Vec::new(), near: false }
    }

    pub fn line(&mut self, to: Point2) {
        if self.at.distance(to) > RESOLUTION {
            self.push(Span::Line { to });
        }
    }

    /// Follows the pieces, unless one has a point outside model space, where halving might not end.
    pub fn curve(&mut self, pieces: &[Piece]) -> Result<(), Why> {
        let near = |p: Point2| p.x.abs() < EXTENT && p.y.abs() < EXTENT;
        if !pieces.iter().flatten().all(|&p| near(let_go(p))) {
            return Err(FAR);
        }
        pieces.iter().for_each(|piece| self.exact(piece, HALVINGS));
        Ok(())
    }

    /// A piece as a cubic, or in two where it comes back to its start; as lines and arcs where it is straight, or not a
    /// cubic.
    fn exact(&mut self, piece: &[Held], halvings: u8) {
        let Some((a, b, to)) = cubic(piece) else { return self.piece(piece, HALVINGS) };
        let chord = to - self.at;
        let long = chord.length();
        if long <= RESOLUTION && [a, b].iter().any(|p| self.at.distance(*p) > RESOLUTION) && halvings > 0 {
            let (first, second) = halves(piece);
            self.exact(&first, halvings - 1);
            return self.exact(&second, halvings - 1);
        }
        let straight = [a, b].iter().all(|p| chord.cross(*p - self.at).abs() <= RESOLUTION * long);
        let way = Way::Cubic { a, b };
        if straight || Free::new(self.at, way, to, Tol::RESOLUTION).is_err() {
            return self.piece(piece, HALVINGS);
        }
        self.push(Span::Free { way, to });
    }

    /// Round `center` from `center` + `a` cos t + `b` sin t at one t to that at another, no more than once, and to `end`
    /// when that is known better.
    fn round(&mut self, center: Point2, a: Vec2, b: Vec2, from: f64, to: f64, end: Point2) -> Result<(), Why> {
        // The two radii may lie at a slant to each other; the axes are where the radius is longest and shortest.
        let turn = 0.5 * maths::atan2(2.0 * a.dot(b), a.dot(a) - b.dot(b));
        let (x, y) = (maths::cos(turn), maths::sin(turn));
        let (long, short) = (a * x + b * y, b * x - a * y);
        let (far, near, ccw) = (long.length(), short.length(), a.cross(b) > 0.0);
        // All the way round is two halves, the second from the point opposite.
        let opposite = center + (center - self.at);
        let ends = if end == self.at { vec![opposite, end] } else { vec![end] };
        let round = (far - near).abs() <= RESOLUTION / 2.0;
        let way = Way::Ellipse { center, long, ratio: near / far, ccw };
        if Free::new(self.at, way, ends[0], Tol::RESOLUTION).is_err() {
            // Too flat or too small for an ellipse, or outside model space.
            return self.curve(&turning(center, a, b, from, to, end));
        }
        for to in ends {
            self.push(if round { Span::Arc { center, to, ccw } } else { Span::Free { way, to } });
        }
        Ok(())
    }

    /// Ends where it starts, if it comes back there.
    pub fn close(&mut self) {
        let start = self.start;
        if self.at != start
            && self.at.distance(start) <= RESOLUTION
            && let Some(Span::Line { to } | Span::Arc { to, .. } | Span::Free { to, .. }) = self.spans.last_mut()
        {
            *to = start;
        }
    }

    fn push(&mut self, span: Span) {
        self.at = span.to();
        self.spans.push(span);
    }

    fn piece(&mut self, piece: &[Held], halvings: u8) {
        let points: Vec<Point2> = piece.iter().map(|&p| let_go(p)).collect();
        let (from, to) = (self.at, points[points.len() - 1]);
        // A curve lies within the outline of its control points.
        if halvings == 0 || points.iter().all(|&p| off_line(p, from, to) <= FLAT) {
            return self.line(to);
        }
        if let Some(arcs) = arcs(&points, from).filter(|a| a.fits(|t| along(piece, t))) {
            self.near = true;
            arcs.spans.into_iter().for_each(|span| self.push(span));
            return;
        }
        let (first, second) = halves(piece);
        self.piece(&first, halvings - 1);
        self.piece(&second, halvings - 1);
    }
}

/// A piece up to the third degree without weights as a cubic: its two inner control points and its end.
fn cubic(piece: &[Held]) -> Option<(Point2, Point2, Point2)> {
    let weight = piece[0][2];
    if piece.iter().any(|p| (p[2] - weight).abs() > 1e-12 * weight) {
        return None;
    }
    let (first, last) = (let_go(piece[0]), let_go(piece[piece.len() - 1]));
    match piece[1..piece.len() - 1] {
        [a] => {
            let third = |p: Point2| p + (let_go(a) - p) * (2.0 / 3.0);
            Some((third(first), third(last), last))
        }
        [a, b] => Some((let_go(a), let_go(b), last)),
        _ => None,
    }
}

/// The point halfway along a piece's parameter, by the piece's two halves.
fn halves(piece: &[Held]) -> (Piece, Piece) {
    let mut rest = piece.to_vec();
    let (mut first, mut second) = (Vec::new(), Vec::new());
    while let (Some(&a), Some(&b)) = (rest.first(), rest.last()) {
        first.push(a);
        second.push(b);
        rest = rest.windows(2).map(|w| mix(w[0], w[1], 0.5)).collect();
    }
    second.reverse();
    (first, second)
}

/// Two arcs for a piece whose points are `points`, from `from`, where it starts.
fn arcs(points: &[Point2], from: Point2) -> Option<Biarc> {
    let to = points[points.len() - 1];
    let unit = |v: Vec2| v * (1.0 / v.length());
    // A control point on the end says nothing of the direction there; the next one does.
    let out = unit(*points.iter().find(|p| p.distance(from) > RESOLUTION)? - from);
    let back = unit(to - *points.iter().rfind(|p| p.distance(to) > RESOLUTION)?);
    Biarc::new(from, out, to, back)
}

/// The point of a piece at `t`.
fn along(piece: &[Held], t: f64) -> Point2 {
    let mut rest = piece.to_vec();
    while rest.len() > 1 {
        rest = rest.windows(2).map(|w| mix(w[0], w[1], t)).collect();
    }
    let_go(rest[0])
}

/// The curve `center` + `a` cos t + `b` sin t from one t to another, where `last` is; at most a quarter turn to a piece.
fn turning(center: Point2, a: Vec2, b: Vec2, from: f64, to: f64, last: Point2) -> Vec<Piece> {
    let count = ((to - from) / FRAC_PI_2).ceil().max(1.0);
    let step = (to - from) / count;
    let at = |t: f64| a * maths::cos(t) + b * maths::sin(t);
    let end = |n: f64| held(if n == count { last } else { center + at(from + step * n) });
    (0..count as u8)
        .map(|n| {
            let n = f64::from(n);
            let weight = maths::cos(step / 2.0);
            let corner = center.to_vec() * weight + at(from + step * (n + 0.5));
            vec![end(n), [corner.x, corner.y, weight], end(n + 1.0)]
        })
        .collect()
}

/// The curve `center` + `a` cos t + `b` sin t between two parameters, all the way round when they are one place.
pub(super) fn turned_part(center: Point2, a: Vec2, b: Vec2, from: f64, to: f64) -> Result<Drawn, Why> {
    let round = (to - from).rem_euclid(TAU);
    let whole = round.min(TAU - round) < 1e-6;
    let at = |t: f64| center + a * maths::cos(t) + b * maths::sin(t);
    let mut out = Drawn::from(at(from));
    let to = from + if whole { TAU } else { round };
    let end = if whole { out.start } else { at(to) };
    out.round(center, a, b, from, to, end)?;
    out.close();
    Ok(out)
}

/// A polyline with bulges in a copy that stretches it.
pub(super) fn polyline(vertices: &[(Point2, f64)], closed: bool, map: &Map) -> Result<Drawn, Why> {
    let ends = vertices.iter().skip(1).chain(vertices.first().filter(|_| closed));
    let mut out = Drawn::from(placed_at(vertices.first().ok_or(DAMAGED)?.0, map)?);
    for (&(a, bulge), &(b, _)) in vertices.iter().zip(ends) {
        let to = placed_at(b, map)?;
        let chord = b - a;
        if (bulge * map.far(chord).length()).abs() <= RESOLUTION {
            out.line(to);
            continue;
        }
        let center = a.midpoint(b) + left(chord) * ((1.0 - bulge * bulge) / (4.0 * bulge));
        let arm = a - center;
        let sweep = 4.0 * maths::atan2(bulge.abs(), 1.0);
        let up = left(arm) * bulge.signum();
        out.round(map.point(center), map.far(arm), map.far(up), 0.0, sweep, to)?;
    }
    out.close();
    Ok(out)
}

pub(super) fn ellipse(r: &Record, map: &Map) -> Result<Drawn, Why> {
    let long = r.at(11).ok_or(DAMAGED)?.to_vec();
    if r.real(31).is_some_and(|z| z.abs() > 1e-9 * long.length()) {
        return Err(TILTED);
    }
    let ratio = r.real(40).filter(|k| *k > 0.0).ok_or(DAMAGED)?;
    let short = left(long) * if r.mirrored()? { -ratio } else { ratio };
    let [from, to] = [(41, 0.0), (42, TAU)].map(|(code, or)| r.real(code).unwrap_or(or));
    let center = point(r, 10, map)?;
    turned_part(center, map.far(long), map.far(short), from, to)
}

pub(super) fn spline(r: &Record, map: &Map) -> Result<Drawn, Why> {
    let all = |code| -> Result<Vec<f64>, Why> {
        r.0.iter().filter(|g| g.0 == code).map(|g| super::number(g.1).ok_or(DAMAGED)).collect()
    };
    let (xs, ys, zs) = (all(10)?, all(20)?, all(30)?);
    if xs.is_empty() && r.text(11).is_some() {
        return Err(" given only by the points it runs through");
    }
    if zs.iter().any(|z| (z - zs[0]).abs() > 1e-9) {
        return Err(TILTED);
    }
    if xs.len() != ys.len() {
        return Err(DAMAGED);
    }
    let points = xs.into_iter().zip(ys).map(|(x, y)| Point2::new(x, y)).collect();
    let degree = usize::try_from(r.int(71)).map_err(|_| DAMAGED)?;
    Spline { degree, knots: all(40)?, points, weights: all(41)? }.drawn(map)
}

/// A spline by its control points, with a weight each or none.
#[derive(Default)]
pub(super) struct Spline {
    pub degree: usize,
    pub knots: Vec<f64>,
    pub points: Vec<Point2>,
    pub weights: Vec<f64>,
}

impl Spline {
    /// Each stretch between two knots is one Bézier piece.
    pub fn drawn(&self, map: &Map) -> Result<Drawn, Why> {
        let Spline { degree, knots, points, weights } = self;
        let degree = *degree;
        let whole = (1..=25).contains(&degree)
            && points.len() > degree
            && knots.len() == points.len() + degree + 1
            && knots.windows(2).all(|w| w[0] <= w[1])
            && (weights.is_empty() || weights.len() == points.len() && weights.iter().all(|w| (1e-9..1e9).contains(w)));
        if !whole {
            return Err(DAMAGED);
        }
        let control = |(i, p): (usize, &Point2)| -> Result<Held, Why> {
            let (p, w) = (placed_at(*p, map)?, weights.get(i).copied().unwrap_or(1.0));
            Ok([p.x * w, p.y * w, w])
        };
        let controls = points.iter().enumerate().map(control).collect::<Result<Vec<_>, _>>()?;
        let pieces: Vec<Piece> = (degree..points.len())
            .filter(|&k| knots[k] < knots[k + 1])
            .map(|k| (0..=degree).map(|j| blossom(&controls, knots, degree, k, j)).collect())
            .collect();
        let mut out = Drawn::from(let_go(pieces.first().ok_or(DAMAGED)?[0]));
        out.curve(&pieces)?;
        out.close();
        Ok(out)
    }
}

/// Control point `j` of the piece between knots `k` and `k` + 1: the spline's own interpolation with the later knot
/// put in `j` times and the earlier one for the rest.
fn blossom(controls: &[Held], knots: &[f64], degree: usize, k: usize, j: usize) -> Held {
    let mut row = controls[k - degree..=k].to_vec();
    for step in 1..=degree {
        let at = if step <= j { knots[k + 1] } else { knots[k] };
        for i in (step..=degree).rev() {
            let (low, high) = (knots[k - degree + i], knots[k + i - step + 1]);
            row[i] = mix(row[i - 1], row[i], (at - low) / (high - low));
        }
    }
    row[degree]
}
