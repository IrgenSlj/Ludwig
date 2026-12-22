//! Areas of closed boundaries, by the shared maths: measured from the boundary's own first point, so the place in the
//! project costs no digits. Each curve runs to the start of the next one, so a joint that is only within tolerance
//! adds no more than its own size.

use glam::DVec2;
use ludwig_math::area::{LoopError, Span, loop_area, loop_winding};
use ludwig_math::tol::{MAX_TOL, RESOLUTION, Tol};
use ludwig_math::vec::Point2;

use super::Curve2;
use super::intersect::orient;

/// Most distance between a section's edges where they join, in mm.
const JOINT_MM: f64 = 1e-3;

/// One section edge in the plane: whether it is circular, then its start, middle and end, and its radius.
pub type SectionEdge = (bool, DVec2, DVec2, DVec2, Option<f64>);

fn boundary(curves: &[Curve2]) -> (Vec<Point2>, Vec<Span>) {
    let point = |p: DVec2| Point2::new(p.x, p.y);
    curves
        .iter()
        .map(|c| match *c {
            Curve2::Line { from, .. } => (point(from), Span::Line),
            Curve2::Arc { from, center, ccw, .. } => (point(from), Span::Arc { center: point(center), ccw }),
        })
        .unzip()
}

/// The signed area inside curves that follow each other, each joint and radius within `tol_mm`.
pub(super) fn signed_area(curves: &[Curve2], tol_mm: f64) -> Result<f64, LoopError> {
    let (vertices, spans) = boundary(curves);
    // Both ends of an arc may be off its radius, and the next curve's start off this one's end.
    let tol = Tol::new((4.0 * tol_mm).clamp(RESOLUTION, MAX_TOL)).ok_or(LoopError::NonFinite)?;
    loop_area(&vertices, &spans, tol)
}

/// The curves of a section loop, about its first point. `None` for a loop that is empty or does not close, or a
/// circular edge that names no arc.
fn local(edges: &[SectionEdge]) -> Option<Vec<Curve2>> {
    let o = edges.first()?.1;
    edges
        .iter()
        .enumerate()
        .map(|(i, &(circular, start, mid, end, radius))| {
            if end.distance(edges[(i + 1) % edges.len()].1) > JOINT_MM {
                return None;
            }
            let (from, to) = (start - o, end - o);
            if circular { arc_through(from, mid - o, to, radius?) } else { Some(Curve2::Line { from, to }) }
        })
        .collect()
}

/// The arc of `radius` from `from` to `to` on the side of `mid`. `None` when the radius is too small to reach both, or
/// the three lie on a line, a whole circle's too: its direction is unknown.
fn arc_through(from: DVec2, mid: DVec2, to: DVec2, radius: f64) -> Option<Curve2> {
    let turn = orient(from, mid, to);
    let half = from.distance(to) / 2.0;
    if turn == 0.0 || radius < half - JOINT_MM {
        return None;
    }
    let ccw = turn > 0.0;
    let foot = from.midpoint(to);
    let height = ((radius - half) * (radius + half)).max(0.0).sqrt();
    // The centre lies left of a counter-clockwise arc's chord, and right once the arc is more than half the circle.
    let left = ccw == (mid.distance(foot) <= radius);
    let center = foot + (to - from).perp().normalize() * if left { height } else { -height };
    Some(Curve2::Arc { from, to, center, radius, ccw })
}

/// Signed area of a closed loop given as ordered edges with start, mid and end
/// points; circular edges add their circular segment. Used to measure section
/// loops reported by a kernel. Returns `None` for a loop that does not close or
/// a curve it cannot integrate exactly.
pub fn loop_signed_area(edges: &[SectionEdge]) -> Option<f64> {
    signed_area(&local(edges)?, JOINT_MM).ok()
}

/// The area of a section's material: its loops filled where an odd number of them surround a place, whatever their
/// direction and order. So outers may lie apart, and an island may stand in a hole. The loops may not cross or touch.
/// `None` for no loops, or when one of them has no area to give.
pub fn section_area(loops: &[Vec<SectionEdge>]) -> Option<f64> {
    let locals = loops.iter().map(|l| local(l)).collect::<Option<Vec<_>>>()?;
    let mut net = (!loops.is_empty()).then_some(0.0)?;
    for (i, curves) in locals.iter().enumerate() {
        let inside = |j: usize| {
            let (vertices, spans) = boundary(&locals[j]);
            let p = loops[i][0].1 - loops[j][0].1;
            loop_winding(&vertices, &spans, Point2::new(p.x, p.y)) != 0
        };
        let around = (0..loops.len()).filter(|&j| j != i && inside(j)).count();
        let area = signed_area(curves, JOINT_MM).ok()?.abs();
        net += if around % 2 == 0 { area } else { -area };
    }
    Some(net)
}
