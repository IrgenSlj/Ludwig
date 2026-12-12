//! Exact areas and winding of planar loops of lines and arcs.
//!
//! Floor areas, section areas and facade areas are all areas of closed
//! loops in a plane. By Green's theorem a loop's signed area is the area of
//! its polygon of vertices plus, for each arc, the signed circular segment
//! between chord and arc: `½ r² (θ − sin θ)` for a sweep `θ`, positive
//! counter-clockwise. Both parts are closed-form. The polygon part is summed
//! relative to the first vertex with compensation, so a floor far from the
//! origin keeps its digits; the segment part uses a series where `θ − sin θ`
//! would cancel.

use crate::num::{Sum, atan2, sin};
use crate::predicates::{Orientation, orient2d};
use crate::tol::Tol;
use crate::vec::Point2;
use std::f64::consts::TAU;

/// How a loop goes from one vertex to the next.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Span {
    Line,
    /// A circular arc about `center`, counter-clockwise or clockwise. Equal
    /// ends make a full circle.
    Arc {
        center: Point2,
        ccw: bool,
    },
}

/// Why a loop has no area.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoopError {
    /// Fewer than one vertex, or vertex and span counts differ.
    Shape,
    /// The arc from vertex `index` has ends at different distances from its
    /// centre, beyond the tolerance.
    ArcRadius {
        index: usize,
    },
    NonFinite,
}

/// Sweep angle of an arc from `a` to `b` about `c`: in `(0, 2π]` when
/// counter-clockwise, `[-2π, 0)` when clockwise.
pub fn arc_sweep(a: Point2, b: Point2, c: Point2, ccw: bool) -> f64 {
    let (u, v) = (a - c, b - c);
    let theta = atan2(u.cross(v), u.dot(v));
    match (ccw, theta) {
        (true, t) if t <= 0.0 => t + TAU,
        (false, t) if t >= 0.0 => t - TAU,
        (_, t) => t,
    }
}

/// `θ − sin θ`, without cancellation for small `θ`.
fn theta_minus_sin(theta: f64) -> f64 {
    if theta.abs() >= 0.5 {
        return theta - sin(theta);
    }
    // θ³/3! − θ⁵/5! + …; at |θ| < 0.5 the θ¹⁷ term is below 1e-18 relative.
    let t2 = theta * theta;
    let (mut term, mut sum) = (theta * t2 / 6.0, 0.0);
    for k in 1..=7u32 {
        sum += term;
        let n = f64::from(2 * k + 2);
        term *= -t2 / (n * (n + 1.0));
    }
    sum
}

/// Signed area of a closed loop: positive when counter-clockwise. Span `i`
/// joins vertex `i` to vertex `i + 1` (the last returns to the first).
/// Arc ends must agree in radius within `tol`.
pub fn loop_area(vertices: &[Point2], spans: &[Span], tol: Tol) -> Result<f64, LoopError> {
    let n = vertices.len();
    if n == 0 || spans.len() != n {
        return Err(LoopError::Shape);
    }
    if vertices.iter().any(|p| !p.x.is_finite() || !p.y.is_finite()) {
        return Err(LoopError::NonFinite);
    }
    let o = vertices[0];
    let mut polygon = Sum::default();
    let mut segments = Sum::default();
    for (i, span) in spans.iter().enumerate() {
        let (a, b) = (vertices[i], vertices[(i + 1) % n]);
        polygon.add((a - o).cross(b - o));
        if let Span::Arc { center, ccw } = *span {
            let (ra, rb) = (a.distance(center), b.distance(center));
            if !center.x.is_finite() || !center.y.is_finite() {
                return Err(LoopError::NonFinite);
            }
            if (ra - rb).abs() > tol.mm() {
                return Err(LoopError::ArcRadius { index: i });
            }
            let r = 0.5 * (ra + rb);
            segments.add(0.5 * r * r * theta_minus_sin(arc_sweep(a, b, center, ccw)));
        }
    }
    Ok(0.5 * polygon.value() + segments.value())
}

/// Signed area of a polygon: positive when counter-clockwise.
pub fn polygon_area(vertices: &[Point2]) -> f64 {
    let Some(&o) = vertices.first() else { return 0.0 };
    let mut s = Sum::default();
    for (i, &a) in vertices.iter().enumerate() {
        let b = vertices[(i + 1) % vertices.len()];
        s.add((a - o).cross(b - o));
    }
    0.5 * s.value()
}

/// Whether `p` is inside rings filled even-odd (holes need no orientation), by the ray-crossing rule in floating
/// point: a point within rounding of an edge may fall either side. Use [`winding`] where that matters.
pub fn even_odd<'a>(rings: impl IntoIterator<Item = &'a [Point2]>, p: Point2) -> bool {
    let mut odd = false;
    for ring in rings {
        for (i, a) in ring.iter().enumerate() {
            let b = ring[(i + 1) % ring.len()];
            if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
                odd = !odd;
            }
        }
    }
    odd
}

/// Winding number of a polygon around `p`, exactly, or `None` when `p` lies
/// exactly on the boundary. Non-zero means inside.
pub fn winding(vertices: &[Point2], p: Point2) -> Option<i32> {
    let mut w = 0;
    for (i, &a) in vertices.iter().enumerate() {
        let b = vertices[(i + 1) % vertices.len()];
        let turn = orient2d(a, b, p);
        if turn == Orientation::Zero
            && p.x >= a.x.min(b.x)
            && p.x <= a.x.max(b.x)
            && p.y >= a.y.min(b.y)
            && p.y <= a.y.max(b.y)
        {
            return None;
        }
        if a.y <= p.y {
            if b.y > p.y && turn == Orientation::Positive {
                w += 1;
            }
        } else if b.y <= p.y && turn == Orientation::Negative {
            w -= 1;
        }
    }
    Some(w)
}

#[cfg(test)]
mod tests {
    use super::*;

    const T: Tol = Tol::RESOLUTION;

    /// The fixture's outer profile: 1200 × 1450 with an R1275 arch.
    fn fixture_outer() -> (Vec<Point2>, Vec<Span>) {
        let v = vec![
            Point2::new(0.0, 0.0),
            Point2::new(1200.0, 0.0),
            Point2::new(1200.0, 1450.0),
            Point2::new(0.0, 1450.0),
        ];
        let arch = Span::Arc { center: Point2::new(600.0, 325.0), ccw: true };
        (v, vec![Span::Line, Span::Line, arch, Span::Line])
    }

    #[test]
    fn fixture_outer_area_matches_the_oracle() {
        let (v, s) = fixture_outer();
        let area = loop_area(&v, &s, T).unwrap();
        assert!((area - 1_861_486.878_491).abs() < 1e-6, "{area}");
    }

    #[test]
    fn fixture_net_area_matches_the_oracle() {
        let (v, s) = fixture_outer();
        let opening = [
            Point2::new(110.0, 200.0),
            Point2::new(1090.0, 200.0),
            Point2::new(1090.0, 1380.0),
            Point2::new(110.0, 1380.0),
        ];
        let net = loop_area(&v, &s, T).unwrap() - polygon_area(&opening);
        assert!((net - 705_086.878_491).abs() < 1e-6, "{net}");
    }

    #[test]
    fn reversed_loop_negates_area() {
        // The same outline clockwise: the arch now runs from (0, 1450) to (1200, 1450).
        let v =
            [Point2::new(0.0, 0.0), Point2::new(0.0, 1450.0), Point2::new(1200.0, 1450.0), Point2::new(1200.0, 0.0)];
        let s = [Span::Line, Span::Arc { center: Point2::new(600.0, 325.0), ccw: false }, Span::Line, Span::Line];
        let area = loop_area(&v, &s, T).unwrap();
        assert!((area + 1_861_486.878_491).abs() < 1e-6, "{area}");
    }

    #[test]
    fn full_circle_and_far_from_origin() {
        let p = Point2::new(5_000_000.0, 5_000_000.0);
        let c = Point2::new(5_000_000.0, 4_999_000.0);
        let disc = loop_area(&[p], &[Span::Arc { center: c, ccw: true }], T).unwrap();
        assert!((disc - std::f64::consts::PI * 1e6).abs() < 1e-6, "{disc}");
        let far: Vec<_> = [(0.0, 0.0), (3000.0, 0.0), (3000.0, 2000.0), (0.0, 2000.0)]
            .iter()
            .map(|&(x, y)| Point2::new(x + 9_999_000.0, y - 9_999_000.0))
            .collect();
        assert_eq!(polygon_area(&far), 6_000_000.0);
    }

    #[test]
    fn small_sweeps_do_not_cancel() {
        let x: f64 = 1e-4;
        let exact = x * x * x / 6.0 - x.powi(5) / 120.0;
        assert!((theta_minus_sin(x) - exact).abs() <= 1e-30);
        assert!((theta_minus_sin(0.6) - (0.6 - sin(0.6))).abs() < 1e-16);
    }

    #[test]
    fn bad_loops_are_refused() {
        let v = [Point2::new(0.0, 0.0), Point2::new(10.0, 0.0)];
        assert_eq!(loop_area(&v, &[Span::Line], T), Err(LoopError::Shape));
        let off = Span::Arc { center: Point2::new(5.0, 1.0), ccw: true };
        assert_eq!(
            loop_area(&v, &[Span::Line, Span::Arc { center: Point2::new(3.0, 0.0), ccw: true }], T),
            Err(LoopError::ArcRadius { index: 1 })
        );
        assert!(loop_area(&v, &[Span::Line, off], T).is_ok());
        assert_eq!(loop_area(&[Point2::new(f64::NAN, 0.0)], &[Span::Line], T), Err(LoopError::NonFinite));
    }

    #[test]
    fn winding_is_exact() {
        let sq = [Point2::new(0.0, 0.0), Point2::new(1.0, 0.0), Point2::new(1.0, 1.0), Point2::new(0.0, 1.0)];
        assert_eq!(winding(&sq, Point2::new(0.5, 0.5)), Some(1));
        assert_eq!(winding(&sq, Point2::new(1.5, 0.5)), Some(0));
        assert_eq!(winding(&sq, Point2::new(1.0, 0.25)), None);
        assert_eq!(winding(&sq, Point2::new(1f64.next_up(), 0.25)), Some(0));
        assert_eq!(winding(&sq, Point2::new(1f64.next_down(), 0.25)), Some(1));
        let cw: Vec<_> = sq.iter().rev().copied().collect();
        assert_eq!(winding(&cw, Point2::new(0.5, 0.5)), Some(-1));
    }
}
