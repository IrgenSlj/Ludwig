//! Moving edges of a path: a straight one goes along its own normal, an arc about its own centre to another radius, and the
//! edges beside them grow or shrink on the lines and circles they lie on.
//!
//! All edges move at once and each corner comes from the path as it was, so neither the order they are named in nor
//! the way the path runs changes a bit of the result. A path that would turn over or run into itself is refused; the
//! path keeps its spans, one for one. [`stretched`] moves the free ends of an open path instead, and [`pulled`] the corners in a window.

use crate::curve::{Arc, Circle, Curve, Free, Refusal, Way};
use crate::hit::hits;
use crate::path::{Path, Refused, Span};
use ludwig_math::num::{cos, sin};
use ludwig_math::tol::Tol;
use ludwig_math::vec::{Point2, Vec2};
use std::f64::consts::PI;

/// Why the edges cannot move so. Each names spans by their index in the path.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fault {
    /// This span runs on in line with the edge that moves, or smoothly, so no corner is left between them.
    InLine { span: usize },
    /// This edge and the next no longer reach each other.
    Parts { span: usize },
    /// This edge would shrink to nothing or turn over.
    Folds { span: usize },
    /// This edge would run into the other one.
    Meets { span: usize, other: usize },
    /// The path would not be one the plane keeps.
    Refused(Refused),
}

/// The path with each span moved by its distance in `by`, to the left of the way the path runs; 0 leaves it. A free
/// end goes with its edge. `by` holds one finite distance a span.
pub fn moved(path: &Path, by: &[f64], tol: Tol) -> Result<Path, Fault> {
    let curves = path.curves();
    let n = curves.len();
    let refused = |span, why| Fault::Refused(Refused { span, why });
    if by.len() != n || by.iter().any(|d| !d.is_finite()) {
        return Err(refused(0, Refusal::OutOfSpace));
    }
    if let Some(circle) = path.circle() {
        let radius = circle.radius() - by[0];
        if by[0] != by[1] {
            return Err(Fault::InLine { span: usize::from(by[1] == 0.0) });
        }
        if radius <= tol.mm() {
            return Err(Fault::Folds { span: 0 });
        }
        let circle = Circle::new(circle.center(), radius, tol).map_err(|why| refused(0, why))?;
        return Path::from_circle(circle, tol).map_err(Fault::Refused);
    }
    // A free curve's own offset is none, and what lies beside it can only move where it ends.
    let free = |k: usize| matches!(curves[k], Curve::Free(_));
    if let Some(span) = (0..n).find(|&k| free(k) && [k, (k + 1) % n, (k + n - 1) % n].iter().any(|&j| by[j] != 0.0)) {
        return Err(refused(span, Refusal::OffCircle));
    }
    // The corner a span starts at, and the end of the last.
    let mut corners = Vec::with_capacity(n + 1);
    for k in 0..n {
        let before = if k > 0 { Some(k - 1) } else { path.closed().then_some(n - 1) };
        corners.push(corner(curves, by, before, Some(k), tol)?);
    }
    corners.push(if path.closed() { corners[0] } else { corner(curves, by, Some(n - 1), None, tol)? });

    let mut changed = Vec::new();
    for (k, (curve, to)) in curves.iter().zip(corners.windows(2)).enumerate() {
        let (a, b) = curve.ends().expect("a path's curves have ends");
        if (a, b) == (to[0], to[1]) {
            continue;
        }
        let folds = match curve {
            // A sweep that shrinks past nothing comes round as almost a whole turn.
            Curve::Arc(arc) => match Arc::new(arc.center(), to[0], to[1], arc.ccw(), tol) {
                Ok(new) => (new.sweep() - arc.sweep()).abs() > PI,
                Err(why) => why == Refusal::Degenerate,
            },
            _ => (to[1] - to[0]).dot((b - a) * (1.0 / a.distance(b))) <= tol.mm(),
        };
        if folds {
            return Err(Fault::Folds { span: k });
        }
        changed.push(k);
    }
    let spans: Vec<Span> = path
        .spans()
        .zip(&corners[1..])
        .map(|(span, &to)| match span {
            Span::Arc { center, ccw, .. } => Span::Arc { center, to, ccw },
            Span::Line { .. } => Span::Line { to },
            Span::Free { way, .. } => Span::Free { way, to },
        })
        .collect();
    let made = Path::new(corners[0], &spans, tol).map_err(Fault::Refused)?;
    // Where two spans met before, as at a corner, they still may.
    for &span in &changed {
        let meets = |other: &usize| {
            let count = |curves: &[Curve]| hits(&curves[span], &curves[*other], tol).len();
            *other != span && count(made.curves()) > count(curves)
        };
        if let Some(other) = (0..n).find(meets) {
            return Err(Fault::Meets { span, other });
        }
    }
    Ok(made)
}

/// An open path whose free ends went this far, the first and the last; the spans there are straight and keep their way.
pub fn stretched(path: &Path, start: Vec2, end: Vec2, tol: Tol) -> Result<Path, Fault> {
    let (curves, last) = (path.curves(), path.curves().len() - 1);
    let mut spans: Vec<Span> = path.spans().collect();
    let from = path.start() + start;
    if let Span::Line { to } = &mut spans[last] {
        *to = *to + end;
    }
    for (span, by) in [(0, start), (last, end)] {
        if by == Vec2::ZERO {
            continue;
        }
        let Curve::Seg(was) = &curves[span] else {
            return Err(Fault::Refused(Refused { span, why: Refusal::OffCircle }));
        };
        let a = if span == 0 { from } else { was.a() };
        if path.closed() || (spans[span].to() - a).dot(was.b() - was.a()) <= 0.0 {
            return Err(Fault::Folds { span });
        }
    }
    Path::new(from, &spans, tol).map_err(Fault::Refused)
}

/// A path whose corners and ends that are `taken` went by `by`; `None` when none is. Lines follow, and an arc between a taken and a
/// left corner keeps the angle it turns through. A full circle goes with its centre.
pub fn pulled(path: &Path, taken: impl Fn(Point2) -> bool, by: Vec2, tol: Tol) -> Result<Option<Path>, Refused> {
    if let Some(circle) = path.circle() {
        if !taken(circle.center()) {
            return Ok(None);
        }
        let to = Circle::new(circle.center() + by, circle.radius(), tol).map_err(|why| Refused { span: 0, why })?;
        return Path::from_circle(to, tol).map(Some);
    }
    let ends = |c: &Curve| c.ends().expect("a path's curves have ends");
    if !taken(path.start()) && !path.curves().iter().any(|c| taken(ends(c).1)) {
        return Ok(None);
    }
    let goes = |p: Point2| if taken(p) { p + by } else { p };
    let span = |c: &Curve| {
        let (was, to) = ends(c);
        let (from, to) = (goes(was), goes(to));
        match c {
            Curve::Free(f) => Span::Free { way: followed(f, from, to), to },
            Curve::Arc(a) if taken(was) == taken(a.end()) => {
                Span::Arc { center: if taken(was) { a.center() + by } else { a.center() }, to, ccw: a.ccw() }
            }
            Curve::Arc(a) => {
                let (chord, half) = (to - from, a.sweep() / 2.0);
                let off = cos(half) / sin(half) / 2.0;
                let center = from.midpoint(to) + Vec2::new(-chord.y, chord.x) * off;
                Span::Arc { center, to, ccw: a.ccw() }
            }
            _ => Span::Line { to },
        }
    };
    Path::new(goes(path.start()), &path.curves().iter().map(span).collect::<Vec<_>>(), tol).map(Some)
}

/// What a free curve follows when its ends go to `from` and `to`: a cubic's control points go with the end they belong to,
/// an ellipse turns and grows with the line between its ends.
fn followed(free: &Free, from: Point2, to: Point2) -> Way {
    match free.way() {
        Way::Cubic { a, b } => Way::Cubic { a: a + (from - free.start()), b: b + (to - free.end()) },
        Way::Ellipse { center, long, ratio, ccw } => {
            let (was, is) = (free.end() - free.start(), to - from);
            let size = 1.0 / was.length_squared();
            let (cos, sin) = (was.dot(is) * size, was.cross(is) * size);
            let turned = |v: Vec2| v * cos + v.perp() * sin;
            Way::Ellipse { center: from + turned(center - free.start()), long: turned(long), ratio, ccw }
        }
    }
}

/// Which way out of a closed path lies: 1 to the left of the way it runs, -1 to the right. An open path has no inside,
/// and its left is out.
pub fn outside(path: &Path) -> f64 {
    let from = path.start();
    let twice = |c: &Curve| {
        let (a, b) = c.ends().expect("a path's curves have ends");
        let bow = match c {
            Curve::Arc(arc) => arc.radius() * arc.radius() * (arc.sweep() - sin(arc.sweep())),
            Curve::Free(free) => 2.0 * free.cap().0,
            _ => 0.0,
        };
        (a - from).cross(b - from) + bow
    };
    if path.closed() && path.curves().iter().map(twice).sum::<f64>() > 0.0 { -1.0 } else { 1.0 }
}

/// The one edge that lies parallel to this one and runs the other way, as the far side of an opening does; `None`
/// when there is none or more than one.
pub fn opposite(path: &Path, span: usize) -> Option<usize> {
    let along = |c: &Curve| if let Curve::Seg(s) = c { Some((s.tangent(0.0).vec(), s.length())) } else { None };
    let (u, long) = along(path.curves().get(span)?)?;
    let mut facing = path.curves().iter().enumerate().filter(|(_, c)| {
        along(c).is_some_and(|(v, wide)| v.dot(u) < 0.0 && v.cross(u).abs() * long.max(wide) <= Tol::RESOLUTION.mm())
    });
    let (found, _) = facing.next()?;
    facing.next().is_none().then_some(found)
}

/// The line or the circle a span lies on once it has moved, as seen from a corner of it.
enum Carrier {
    /// Through the corner moved by `d` along the normal `n`.
    Line {
        n: Vec2,
        d: f64,
    },
    Circle {
        center: Point2,
        radius: f64,
    },
}

/// Where the spans `before` and `after` a corner meet once moved; one of them is missing at a free end.
fn corner(
    curves: &[Curve],
    by: &[f64],
    before: Option<usize>,
    after: Option<usize>,
    tol: Tol,
) -> Result<Point2, Fault> {
    let still = |span: Option<usize>| span.is_none_or(|k| by[k] == 0.0);
    let ends = |k: usize| curves[k].ends().expect("a path's curves have ends");
    let at = after.map_or_else(|| ends(curves.len() - 1).1, |k| ends(k).0);
    if still(before) && still(after) {
        return Ok(at);
    }
    // The left normal at the corner and the length of an edge, and where it lies once moved.
    let edge = |k: usize, t: f64| match &curves[k] {
        Curve::Arc(a) => {
            let radius = if a.ccw() { a.radius() - by[k] } else { a.radius() + by[k] };
            if radius <= tol.mm() {
                return Err(Fault::Folds { span: k });
            }
            Ok((a.tangent(t).vec().perp(), a.length(), Carrier::Circle { center: a.center(), radius }))
        }
        c => {
            let n = c.tangent(t).vec().perp();
            Ok((n, c.length(), Carrier::Line { n, d: by[k] }))
        }
    };
    let (i, j) = match (before, after) {
        (Some(i), Some(j)) => (i, j),
        (Some(k), None) => return Ok(at + edge(k, 1.0)?.0 * by[k]),
        (None, Some(k)) => return Ok(at + edge(k, 0.0)?.0 * by[k]),
        (None, None) => return Ok(at),
    };
    let ((n, long, one), (m, wide, two)) = (edge(i, 1.0)?, edge(j, 0.0)?);
    let (d, e, turn) = (by[i], by[j], n.cross(m));
    if turn.abs() * long.max(wide) <= tol.mm() {
        // One line, or a smooth join: both move together or not at all.
        let span = if by[i] == 0.0 { i } else { j };
        return if d == e { Ok(at + n * d) } else { Err(Fault::InLine { span }) };
    }
    let met = match (one, two) {
        // The step whose part along each normal is that edge's distance.
        (Carrier::Line { .. }, Carrier::Line { .. }) => {
            Some(at + Vec2::new((d * m.y - e * n.y) / turn, (e * n.x - d * m.x) / turn))
        }
        (Carrier::Line { n, d }, Carrier::Circle { center, radius })
        | (Carrier::Circle { center, radius }, Carrier::Line { n, d }) => {
            nearest(at + n * d, n.perp(), at, center, radius)
        }
        (Carrier::Circle { center: a, radius: r }, Carrier::Circle { center: b, radius: s }) => {
            // Both circles cross on one line, square to the way from one centre to the other.
            let apart = b - a;
            let square = apart.dot(apart);
            let along = (square + r * r - s * s) / (2.0 * square);
            nearest(a + apart * along, apart.perp() * (1.0 / square.sqrt()), at, a, r)
        }
    };
    met.ok_or(Fault::Parts { span: i })
}

/// Where the line through `p` along the unit `u` crosses a circle, nearest to `at`; `None` where it passes by.
fn nearest(p: Point2, u: Vec2, at: Point2, center: Point2, radius: f64) -> Option<Point2> {
    // From the foot of the centre on the line, as far to each side.
    let foot = p + u * (center - p).dot(u);
    let off = (center - foot).dot(center - foot);
    let half = radius * radius - off;
    if half < 0.0 {
        return None;
    }
    let step = u * half.sqrt();
    let (one, two) = (foot + step, foot - step);
    Some(if one.distance(at) <= two.distance(at) { one } else { two })
}
