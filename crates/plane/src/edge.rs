//! Moving straight edges of a path: each goes along its own normal, and the edges beside it grow or shrink on the
//! lines they lie on.
//!
//! All edges move at once and each corner comes from the path as it was, so neither the order they are named in nor
//! the way the path runs changes a bit of the result. A path that would turn over or run into itself is refused; the
//! path keeps its spans, one for one.

use crate::curve::{Curve, Refusal};
use crate::hit::hits;
use crate::path::{Path, Refused, Span};
use ludwig_math::num::sin;
use ludwig_math::tol::Tol;
use ludwig_math::vec::{Point2, Vec2};

/// Why the edges cannot move so. Each names spans by their index in the path.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fault {
    /// This span is an arc: it cannot move so, or slide beside an edge that does.
    Curved { span: usize },
    /// This span runs on in line with the edge that moves, so no corner is left between them.
    InLine { span: usize },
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
        let along = (b - a) * (1.0 / a.distance(b));
        if (to[1] - to[0]).dot(along) <= tol.mm() {
            return Err(Fault::Folds { span: k });
        }
        changed.push(k);
    }
    let spans: Vec<Span> = path
        .spans()
        .zip(&corners[1..])
        .map(|(span, &to)| if let Span::Arc { .. } = span { span } else { Span::Line { to } })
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

/// Which way out of a closed path lies: 1 to the left of the way it runs, -1 to the right. An open path has no inside,
/// and its left is out.
pub fn outside(path: &Path) -> f64 {
    let from = path.start();
    let twice = |c: &Curve| {
        let (a, b) = c.ends().expect("a path's curves have ends");
        let bow =
            if let Curve::Arc(arc) = c { arc.radius() * arc.radius() * (arc.sweep() - sin(arc.sweep())) } else { 0.0 };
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
    // The left normal, the distance along it and the length of an edge.
    let edge = |k: usize| match &curves[k] {
        Curve::Seg(s) => Ok((s.tangent(0.0).vec().perp(), by[k], s.length())),
        _ => Err(Fault::Curved { span: k }),
    };
    let (i, j) = match (before, after) {
        (Some(i), Some(j)) => (i, j),
        (Some(k), None) | (None, Some(k)) => {
            let (normal, d, _) = edge(k)?;
            return Ok(at + normal * d);
        }
        (None, None) => return Ok(at),
    };
    let ((n, d, long), (m, e, wide)) = (edge(i)?, edge(j)?);
    let turn = n.cross(m);
    if turn.abs() * long.max(wide) <= tol.mm() {
        // One line: both move together or not at all.
        let span = if by[i] == 0.0 { i } else { j };
        return if d == e { Ok(at + n * d) } else { Err(Fault::InLine { span }) };
    }
    // The step whose part along each normal is that edge's distance.
    Ok(at + Vec2::new((d * m.y - e * n.y) / turn, (e * n.x - d * m.x) / turn))
}
