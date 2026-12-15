//! Trim finite spans at their nearest boundary hits and extend their open ends to finite boundaries.

use crate::curve::{Arc, Curve, Refusal, Seg, in_space};
use crate::hit::{Hit, circle_hits, hits, line_hits};
use ludwig_math::curve::{Circle2, Line2};
use ludwig_math::num::atan2;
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
/// For a circle the single retained arc is in `after`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trimmed {
    pub before: Option<Curve>,
    pub after: Option<Curve>,
}

/// Remove the interval under the pick, bounded by the nearest hits or the span's ends.
/// A full circle needs two distinct hits and keeps the complementary arc.
pub fn trim(
    curve: &Curve,
    near: Point2,
    boundaries: impl IntoIterator<Item = Curve>,
    tol: Tol,
) -> Result<Trimmed, Fault> {
    let pick = parameter(curve, near)?;
    let closed = matches!(curve, Curve::Circle(_));
    let fuzz = tol.mm() / curve.length();
    let mut first: f64 = 1.0;
    let mut last: f64 = 0.0;
    let mut before: Option<f64> = None;
    let mut after: Option<f64> = None;
    for boundary in boundaries {
        for hit in hits(curve, &boundary, tol) {
            match hit {
                Hit::Overlap { .. } => return Err(Fault::Overlap),
                Hit::Cross { t1, .. } | Hit::Touch { t1, .. } if closed || (t1 > fuzz && t1 < 1.0 - fuzz) => {
                    let distance = (t1 - pick).abs();
                    if distance <= fuzz || (closed && 1.0 - distance <= fuzz) {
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
    if let Curve::Circle(circle) = curve {
        let from = after.unwrap_or(first);
        let to = before.unwrap_or(last);
        let separation = (from - to).abs();
        if separation <= fuzz || 1.0 - separation <= fuzz {
            return Err(Fault::NoBoundary);
        }
        return Ok(Trimmed { before: None, after: Some(circle.arc(from, to, tol)?.into()) });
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
    if (t - 0.5).abs() * curve.length() <= tol.mm() {
        return Err(Fault::InvalidPick);
    }
    Ok(if t < 0.5 { End::Start } else { End::Finish })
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
        Curve::Circle(_) => return Err(Fault::NoEnd),
    };
    let (start, finish) = if end == End::Start { (to, b) } else { (a, to) };
    with_ends(curve, start, finish, tol).map_err(Fault::from)
}

fn parameter(curve: &Curve, near: Point2) -> Result<f64, Fault> {
    if !in_space(near) {
        return Err(Fault::InvalidPick);
    }
    curve.nearest(near).map(|(t, _)| t).ok_or(Fault::InvalidPick)
}

fn interval(curve: &Curve, from: f64, to: f64, tol: Tol) -> Result<Curve, Fault> {
    with_ends(curve, curve.at(from), curve.at(to), tol).map_err(Fault::from)
}

fn with_ends(curve: &Curve, start: Point2, finish: Point2, tol: Tol) -> Result<Curve, Refusal> {
    match curve {
        Curve::Seg(_) => Seg::new(start, finish, tol).map(Curve::from),
        Curve::Arc(a) => Arc::new(a.center(), start, finish, a.ccw(), tol).map(Curve::from),
        Curve::Circle(_) => unreachable!("a circle requires an explicit sweep"),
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
