//! A path cut at places along it, and places that part it evenly. Each piece says which stretch of which span it is, so what was
//! kept on the span can be found on the piece.

use crate::curve::{Circle, Curve, Refusal};
use crate::path::Path;
use ludwig_math::sorted::sort_by;
use ludwig_math::tol::Tol;
use ludwig_math::vec::Point2;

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
        let (long, first) = (curve.length(), pieces.len());
        let (mut left, mut from) = (*curve, 0.0);
        for spot in order.iter().filter(|s| s.span == span) {
            if (spot.t - from) * long <= tol.mm() || (1.0 - spot.t) * long <= tol.mm() {
                continue;
            }
            let (before, after) = split(&left, (spot.t - from) / (1.0 - from), tol)?;
            pieces.push(Piece { curve: before, span, from, till: spot.t });
            (left, from) = (after, spot.t);
        }
        pieces.push(Piece { curve: left, span, from, till: 1.0 });
        for (spot, at) in spots.iter().zip(&mut at).filter(|(s, _)| s.span == span) {
            *at = first + pieces[first..].iter().filter(|p| (p.till - spot.t) * long <= tol.mm()).count();
        }
    }
    Ok(Cut { pieces, at })
}

fn split(curve: &Curve, t: f64, tol: Tol) -> Result<(Curve, Curve), Refusal> {
    match curve {
        Curve::Seg(s) => s.split(t, tol).map(|(a, b)| (a.into(), b.into())),
        Curve::Arc(a) => a.split(t, tol).map(|(a, b)| (a.into(), b.into())),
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
        out.push(Spot { span, t: ((along - before) / curves[span].length()).min(1.0) });
    }
    out
}
