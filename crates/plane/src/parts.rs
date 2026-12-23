//! A path cut at places along it, and places that part it evenly. Each piece says which stretch of which span it is, so what was
//! kept on the span can be found on the piece.

use crate::curve::{Circle, Curve, Refusal};
use crate::path::Path;
use ludwig_math::num::atan2;
use ludwig_math::sorted::sort_by;
use ludwig_math::tol::Tol;
use ludwig_math::vec::Point2;
use std::f64::consts::TAU;

/// A place on a path: a span, or 0 for a full circle, and the parameter on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub span: usize,
    pub t: f64,
}

/// A stretch of a span, from its parameter `from` to `till`. On a circle `till` may be above 1: once more past its east.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub curve: Curve,
    pub span: usize,
    pub from: f64,
    pub till: f64,
}

/// The pieces of a path in its order, and for each place how many of them come before it. A place on a corner or an end cuts
/// nothing.
#[derive(Clone, Debug, PartialEq)]
pub struct Cut {
    pub pieces: Vec<Piece>,
    pub at: Vec<usize>,
}

/// The place on the path nearest to `p`, and the point there.
pub fn nearest(path: &Path, p: Point2) -> Option<(Spot, Point2)> {
    let circle = path.circle().map(Curve::Circle);
    let curves = circle.as_ref().map_or(path.curves(), std::slice::from_ref);
    let mut best: Option<(Spot, Point2)> = None;
    for (span, curve) in curves.iter().enumerate() {
        if let Some((t, at)) = curve.nearest(p)
            && best.is_none_or(|(_, b)| at.distance(p) < b.distance(p))
        {
            best = Some((Spot { span, t }, at));
        }
    }
    best
}

/// The path cut at `spots`. A circle needs two that lie apart, since it has no ends.
pub fn cut(path: &Path, spots: &[Spot], tol: Tol) -> Result<Cut, Refusal> {
    let mut order: Vec<Spot> = spots.to_vec();
    sort_by(&mut order, |a, b| a.span.cmp(&b.span).then(a.t.total_cmp(&b.t)));
    if let Some(circle) = path.circle() {
        return round(&circle, &order, spots, tol);
    }
    let mut pieces: Vec<Piece> = Vec::with_capacity(path.curves().len() + spots.len());
    let mut at = vec![0; spots.len()];
    for (span, curve) in path.curves().iter().enumerate() {
        let first = pieces.len();
        let (mut left, mut from) = (*curve, 0.0);
        for spot in order.iter().filter(|s| s.span == span) {
            if curve.between(from, spot.t) <= tol.mm() || curve.between(spot.t, 1.0) <= tol.mm() {
                continue;
            }
            let (before, after) = split(&left, (spot.t - from) / (1.0 - from), tol)?;
            pieces.push(Piece { curve: before, span, from, till: spot.t });
            (left, from) = (after, spot.t);
        }
        pieces.push(Piece { curve: left, span, from, till: 1.0 });
        for (spot, at) in spots.iter().zip(&mut at).filter(|(s, _)| s.span == span) {
            *at = first + pieces[first..].iter().filter(|p| curve.between(spot.t, p.till) <= tol.mm()).count();
        }
    }
    Ok(Cut { pieces, at })
}

fn split(curve: &Curve, t: f64, tol: Tol) -> Result<(Curve, Curve), Refusal> {
    match curve {
        Curve::Seg(s) => s.split(t, tol).map(|(a, b)| (a.into(), b.into())),
        Curve::Arc(a) => a.split(t, tol).map(|(a, b)| (a.into(), b.into())),
        Curve::Free(f) => f.split(t, tol).map(|(a, b)| (a.into(), b.into())),
        Curve::Circle(_) => Err(Refusal::Degenerate),
    }
}

/// A circle's pieces, the first from the least of the places.
fn round(circle: &Circle, order: &[Spot], spots: &[Spot], tol: Tol) -> Result<Cut, Refusal> {
    let long = circle.length();
    let mut ts: Vec<f64> = Vec::with_capacity(order.len());
    for spot in order {
        let apart = |t: f64| (spot.t - t) * long > tol.mm();
        if ts.last().is_none_or(|t| apart(*t)) && ts.first().is_none_or(|t| (t + 1.0 - spot.t) * long > tol.mm()) {
            ts.push(spot.t);
        }
    }
    if ts.len() < 2 {
        return Err(Refusal::Degenerate);
    }
    let mut pieces = Vec::with_capacity(ts.len());
    for (i, from) in ts.iter().enumerate() {
        let next = ts.get(i + 1);
        let curve = circle.arc(*from, *next.unwrap_or(&ts[0]), tol)?.into();
        pieces.push(Piece { curve, span: 0, from: *from, till: next.map_or(ts[0] + 1.0, |t| *t) });
    }
    let near = |s: &Spot| ts.iter().position(|t| (s.t - t).abs() * long <= tol.mm()).unwrap_or(0);
    Ok(Cut { at: spots.iter().map(near).collect(), pieces })
}

/// The places that part the path in `count` parts of one length, its own ends left out. A circle's begin at its east.
pub fn even(path: &Path, count: u32) -> Vec<Spot> {
    if path.circle().is_some() {
        return (0..count).map(|i| Spot { span: 0, t: f64::from(i) / f64::from(count) }).collect();
    }
    let curves = path.curves();
    let whole: f64 = curves.iter().map(Curve::length).sum();
    let mut out = Vec::new();
    let (mut span, mut before) = (0, 0.0);
    for i in 1..count {
        let along = whole * f64::from(i) / f64::from(count);
        while span + 1 < curves.len() && before + curves[span].length() < along {
            before += curves[span].length();
            span += 1;
        }
        out.push(Spot { span, t: curves[span].onward(0.0, along - before).min(1.0) });
    }
    out
}

/// The stretch of `old` that `new` is, by `old`'s parameters at `new`'s ends: running back where `new` does, and beyond 0..1
/// where `new` reaches further. `None` when they lie on no one line or circle, or share no length.
pub fn stretch(old: &Curve, new: &Curve, tol: Tol) -> Option<(f64, f64)> {
    let near = |d: f64| d.abs() <= tol.mm();
    let shares = |from: f64, till: f64, len: f64| (from.max(till).min(1.0) - from.min(till).max(0.0)) * len > tol.mm();
    if let (Curve::Seg(old), Curve::Seg(new)) = (old, new) {
        let (way, len) = (old.tangent(0.0).vec(), old.length());
        let [from, till] = [new.a(), new.b()].map(|p| p - old.a());
        let on = near(way.cross(from)) && near(way.cross(till));
        let (from, till) = (from.dot(way) / len, till.dot(way) / len);
        return (on && shares(from, till, len)).then_some((from, till));
    }
    if let (Curve::Free(_), Curve::Free(_)) = (old, new) {
        // Along one of them the other's parameter runs evenly, so two places say the rest: the ends of the shorter.
        let on = |c: &Curve, of: &Curve| {
            let [s, m, e] = [0.0, 0.5, 1.0].map(|t| c.point_on(of.at(t), tol));
            Some((s?, e?)).filter(|(s, e)| m.is_some_and(|m| near(c.between(0.5 * (s + e), m))))
        };
        let shorter = on(new, old).map(|(s, e)| (-s / (e - s), (1.0 - s) / (e - s)));
        return on(old, new).or(shorter).filter(|&(from, till)| shares(from, till, old.length()));
    }
    let round = |c: &Curve| match c {
        Curve::Arc(a) => Some((a.center(), a.radius(), a.sweep(), a.start())),
        Curve::Circle(c) => Some((c.center(), c.radius(), TAU, c.at(0.0))),
        Curve::Seg(_) | Curve::Free(_) => None,
    };
    let ((center, radius, sweep, start), (c, r, turn, first)) = (round(old)?, round(new)?);
    if !near(center.distance(c)) || !near(radius - r) {
        return None;
    }
    let (a, b) = (start - center, first - center);
    let from = atan2(a.cross(b), a.dot(b)) / sweep;
    // Once round is so much of the old arc: the first turn on which they share a length.
    let full = TAU / sweep.abs();
    (-1..=1)
        .map(|k| from + f64::from(k) * full)
        .map(|from| (from, from + turn / sweep))
        .find(|&(from, till)| shares(from, till, radius * sweep.abs()))
}
