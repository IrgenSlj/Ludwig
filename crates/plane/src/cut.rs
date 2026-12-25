//! Trim finite spans at their nearest boundary hits and extend their open ends to finite boundaries.

use crate::curve::{Arc, Circle, Curve, Free, Refusal, Seg, Way, in_space};
use crate::hit::{Hit, circle_hits, crossings, hits, line_hits, on};
use ludwig_math::curve::{Circle2, Line2};
use ludwig_math::num::{atan2, cos, sin};
use ludwig_math::tol::Tol;
use ludwig_math::vec::{Dir2, Point2, Vec2};
use std::f64::consts::TAU;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Fault {
    InvalidPick,
    PickAtCut,
    NoBoundary,
    Overlap,
    NoEnd,
    Refused(Refusal),
}

impl From<Refusal> for Fault {
    fn from(why: Refusal) -> Self {
        Self::Refused(why)
    }
}

/// Which end of a finite span to extend.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum End {
    Start,
    Finish,
}

/// The unremoved pieces on either side of the picked interval, in traversal order.
/// For a circle, or an ellipse once round, the one piece kept is in `after`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trimmed {
    pub before: Option<Curve>,
    pub after: Option<Curve>,
}

/// Remove the interval under the pick, bounded by the nearest hits or the span's ends.
/// A circle, and an ellipse once round ([`crate::path::Path::ellipse`]), needs two distinct hits and keeps the rest of it.
pub fn trim(
    curve: &Curve,
    near: Point2,
    boundaries: impl IntoIterator<Item = Curve>,
    tol: Tol,
) -> Result<Trimmed, Fault> {
    let pick = parameter(curve, near)?;
    let round = if let Curve::Free(f) = curve { Some(f).filter(|f| f.sweep().abs() == TAU) } else { None };
    let closed = round.is_some() || matches!(curve, Curve::Circle(_));
    let fuzz = tol.mm() / curve.length();
    // A free curve's parameter is no share of its length.
    let together = |s: f64, t: f64| match curve {
        Curve::Free(_) => curve.at(s).distance(curve.at(t)) <= tol.mm(),
        _ => (s - t).abs() <= fuzz,
    };
    let mut first: f64 = 1.0;
    let mut last: f64 = 0.0;
    let mut before: Option<f64> = None;
    let mut after: Option<f64> = None;
    for boundary in boundaries {
        for hit in hits(curve, &boundary, tol) {
            match hit {
                Hit::Overlap { .. } => return Err(Fault::Overlap),
                Hit::Cross { t1, .. } | Hit::Touch { t1, .. }
                    if closed || !(together(t1, 0.0) || together(t1, 1.0)) =>
                {
                    let distance = (t1 - pick).abs();
                    if together(t1, pick) || (closed && 1.0 - distance <= fuzz) {
                        return Err(Fault::PickAtCut);
                    }
                    first = first.min(t1);
                    last = last.max(t1);
                    if t1 < pick {
                        before = Some(before.map_or(t1, |current| current.max(t1)));
                    } else {
                        after = Some(after.map_or(t1, |current| current.min(t1)));
                    }
                }
                _ => {}
            }
        }
    }
    if before.is_none() && after.is_none() {
        return Err(Fault::NoBoundary);
    }
    if closed {
        let from = after.unwrap_or(first);
        let to = before.unwrap_or(last);
        let separation = (from - to).abs();
        if separation <= fuzz || 1.0 - separation <= fuzz {
            return Err(Fault::NoBoundary);
        }
        let kept = match (curve, round) {
            (Curve::Circle(circle), _) => circle.arc(from, to, tol)?.into(),
            (_, Some(f)) => Free::new(f.at(from), f.way(), f.at(to), tol)?.into(),
            _ => return Err(Fault::NoEnd),
        };
        return Ok(Trimmed { before: None, after: Some(kept) });
    }
    Ok(Trimmed {
        before: before.map(|end| interval(curve, 0.0, end, tol)).transpose()?,
        after: after.map(|start| interval(curve, start, 1.0, tol)).transpose()?,
    })
}

/// The end closest along the span to the pick. The midpoint leaves the end ambiguous.
pub fn picked_end(curve: &Curve, near: Point2, tol: Tol) -> Result<End, Fault> {
    if curve.ends().is_none() {
        return Err(Fault::NoEnd);
    }
    let t = parameter(curve, near)?;
    if curve.between(0.5, t).abs() <= tol.mm() {
        return Err(Fault::InvalidPick);
    }
    Ok(if t < 0.5 { End::Start } else { End::Finish })
}

/// A boundary drawn on past its ends, for a cut where it would pass: an arc to its whole circle, a segment both ways by a
/// kilometre, or as it is where that leaves model space. A curve that lies along the picked one stays as it is too.
pub fn drawn_on(boundary: &Curve, picked: &Curve, tol: Tol) -> Curve {
    const ON: f64 = 1e6;
    let long = match boundary {
        Curve::Seg(s) => Seg::new(s.a() - s.tangent(0.0) * ON, s.b() + s.tangent(1.0) * ON, tol).map(Curve::from),
        Curve::Arc(a) => Circle::new(a.center(), a.radius(), tol).map(Curve::from),
        Curve::Circle(_) | Curve::Free(_) => return *boundary,
    };
    let along = |c: &Curve| hits(picked, c, tol).iter().any(|h| matches!(h, Hit::Overlap { .. }));
    long.ok().filter(|c| !along(c)).unwrap_or(*boundary)
}

/// Continue on the span's carrier and move the specified end to the first forward hit.
/// Arc extensions stay on the original circle and remain shorter than one full turn.
pub fn extend(curve: &Curve, end: End, boundaries: impl IntoIterator<Item = Curve>, tol: Tol) -> Result<Curve, Fault> {
    let (a, b) = curve.ends().ok_or(Fault::NoEnd)?;
    let from = if end == End::Start { a } else { b };
    let to = match curve {
        Curve::Seg(seg) => {
            let forward = seg.tangent(0.0);
            let dir = if end == End::Start { -forward } else { forward };
            on_ray(Line2 { origin: from, dir }, boundaries, tol)?
        }
        Curve::Arc(arc) => around_arc(arc, from, end, boundaries, tol)?,
        Curve::Free(free) => return around_ellipse(free, end, boundaries, tol),
        Curve::Circle(_) => return Err(Fault::NoEnd),
    };
    let (start, finish) = if end == End::Start { (to, b) } else { (a, to) };
    with_ends(curve, start, finish, tol).map_err(Fault::from)
}

/// The span run on along its line or circle by this much more length, at one end. An arc stays short of one full turn.
pub fn lengthen(curve: &Curve, end: End, by: f64, tol: Tol) -> Result<Curve, Fault> {
    let (a, b) = curve.ends().ok_or(Fault::NoEnd)?;
    let (from, t) = if end == End::Start { (a, 0.0) } else { (b, 1.0) };
    let to = match curve {
        Curve::Seg(seg) => from + seg.tangent(t) * if end == End::Start { -by } else { by },
        Curve::Arc(arc) => {
            if by + arc.length() >= TAU * arc.radius() - tol.mm() {
                return Err(Fault::NoBoundary);
            }
            let sign = if arc.ccw() == (end == End::Finish) { 1.0 } else { -1.0 };
            let (radial, turn) = (from - arc.center(), sign * by / arc.radius());
            arc.center() + radial * cos(turn) + radial.perp() * sin(turn)
        }
        Curve::Circle(_) | Curve::Free(_) => return Err(Fault::NoEnd),
    };
    let (start, finish) = if end == End::Start { (to, b) } else { (a, to) };
    with_ends(curve, start, finish, tol).map_err(Fault::from)
}

/// Two spans that end short of each other, each run on along its own line or circle to where the two meet: the place that asks
/// for the least new length. One that reaches that place already stays as it is, and a free curve runs on nowhere.
pub(crate) fn meeting([a, b]: [Curve; 2], tol: Tol) -> Option<[Curve; 2]> {
    let new = |[a, b]: &[Curve; 2]| a.length() + b.length();
    let at = |p: Point2| Some([reaching(a, p, tol)?, reaching(b, p, tol)?]);
    crossings(&a, &b, tol).into_iter().filter_map(at).min_by(|p, q| new(p).total_cmp(&new(q)))
}

/// The span run on to a point of its line or circle, by the end that is nearer along it.
fn reaching(curve: Curve, to: Point2, tol: Tol) -> Option<Curve> {
    if on(&curve, to, tol) {
        return Some(curve);
    }
    let (a, b) = curve.ends()?;
    let longer = [(to, b), (a, to)].into_iter().filter_map(|(a, b)| with_ends(&curve, a, b, tol).ok());
    longer.filter(|c| on(c, a, tol) && on(c, b, tol)).min_by(|p, q| p.length().total_cmp(&q.length()))
}

fn parameter(curve: &Curve, near: Point2) -> Result<f64, Fault> {
    if !in_space(near) {
        return Err(Fault::InvalidPick);
    }
    curve.nearest(near).map(|(t, _)| t).ok_or(Fault::InvalidPick)
}

fn interval(curve: &Curve, from: f64, to: f64, tol: Tol) -> Result<Curve, Fault> {
    if let Curve::Free(free) = curve {
        let (a, b) = (free.at(from), free.at(to));
        return if a.distance(b) > tol.mm() {
            Ok(free.piece([from, to], a, b).into())
        } else {
            Err(Fault::Refused(Refusal::Degenerate))
        };
    }
    with_ends(curve, curve.at(from), curve.at(to), tol).map_err(Fault::from)
}

fn with_ends(curve: &Curve, start: Point2, finish: Point2, tol: Tol) -> Result<Curve, Refusal> {
    match curve {
        Curve::Seg(_) => Seg::new(start, finish, tol).map(Curve::from),
        Curve::Arc(a) => Arc::new(a.center(), start, finish, a.ccw(), tol).map(Curve::from),
        Curve::Circle(_) | Curve::Free(_) => unreachable!("a circle and a free curve are cut by their parameters"),
    }
}

fn on_ray(line: Line2, boundaries: impl IntoIterator<Item = Curve>, tol: Tol) -> Result<Point2, Fault> {
    let mut distance = f64::INFINITY;
    for boundary in boundaries {
        for hit in line_hits(&line, &boundary, tol) {
            match hit {
                Hit::Overlap { t1, .. } if t1[1] > tol.mm() => return Err(Fault::Overlap),
                Hit::Cross { t1, .. } | Hit::Touch { t1, .. } if t1 > tol.mm() => distance = distance.min(t1),
                _ => {}
            }
        }
    }
    if !distance.is_finite() {
        return Err(Fault::NoBoundary);
    }
    Ok(line.at(distance))
}

fn around_arc(
    arc: &Arc,
    from: Point2,
    end: End,
    boundaries: impl IntoIterator<Item = Curve>,
    tol: Tol,
) -> Result<Point2, Fault> {
    let circle = Circle2 { center: arc.center(), radius: arc.radius() };
    let radial = from - arc.center();
    let sign = if arc.ccw() == (end == End::Finish) { 1.0 } else { -1.0 };
    let gap = TAU - arc.sweep().abs();
    let fuzz = tol.mm() / arc.radius();
    let turn = |v: Vec2| {
        let angle = sign * atan2(radial.cross(v), radial.dot(v));
        angle.rem_euclid(TAU)
    };
    let mut nearest = None;
    let mut distance = f64::INFINITY;
    for boundary in boundaries {
        let Some(points) = circle_hits(&circle, &boundary, tol) else {
            // A coincident arc wholly contained in the existing sweep leaves the extension clear.
            if let Curve::Arc(b) = boundary
                && within_arc(arc, &b, tol)
            {
                continue;
            }
            return Err(Fault::Overlap);
        };
        for at in points {
            let v = at - circle.center;
            let angle = turn(v);
            if angle > fuzz
                && angle < gap - fuzz
                && angle < distance
                && let Some(dir) = Dir2::new(v)
            {
                distance = angle;
                nearest = Some(circle.center + dir.vec() * circle.radius);
            }
        }
    }
    nearest.ok_or(Fault::NoBoundary)
}

/// An ellipse goes on along itself. A cubic has nothing beyond its ends.
fn around_ellipse(
    free: &Free,
    end: End,
    boundaries: impl IntoIterator<Item = Curve>,
    tol: Tol,
) -> Result<Curve, Fault> {
    let way = free.way();
    if matches!(way, Way::Cubic { .. }) {
        return Err(Fault::NoEnd);
    }
    // What the ellipse has left, from the end that moves to the other one.
    let rest = Free::new(free.end(), way, free.start(), tol)?;
    let rest = Curve::Free(if end == End::Start { rest.reversed() } else { rest });
    let mut first = f64::INFINITY;
    for boundary in boundaries {
        for hit in hits(&rest, &boundary, tol) {
            match hit {
                Hit::Overlap { .. } => return Err(Fault::Overlap),
                Hit::Cross { t1, at, .. } | Hit::Touch { t1, at, .. } => {
                    let left = rest.at(0.0).distance(at) > tol.mm() && rest.at(1.0).distance(at) > tol.mm();
                    first = if left { first.min(t1) } else { first };
                }
            }
        }
    }
    if !first.is_finite() {
        return Err(Fault::NoBoundary);
    }
    let to = rest.at(first);
    let (a, b) = if end == End::Start { (to, free.end()) } else { (free.start(), to) };
    Ok(Free::new(a, way, b, tol)?.into())
}

fn within_arc(a: &Arc, b: &Arc, tol: Tol) -> bool {
    let mut b = *b;
    if a.ccw() != b.ccw() {
        b = b.reversed();
    }
    let a = Curve::Arc(*a);
    let (Some(start), Some(end)) = (a.point_on(b.start(), tol), a.point_on(b.end(), tol)) else {
        return false;
    };
    start <= end && b.length() <= a.length() * (end - start) + 2.0 * tol.mm()
}
