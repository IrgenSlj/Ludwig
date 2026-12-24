//! How far two curves are apart.
//!
//! Where they do not meet, the nearest pair has an end in it, or is square to both curves. A pair square to an arc
//! lies on a line through its centre, so the other curve's point nearest to the centre is the one to try.

use crate::curve::Curve;
use crate::hit::hits;
use ludwig_math::tol::Tol;
use ludwig_math::vec::Point2;

/// The least distance between two curves, 0 where they meet within the tolerance. `None` for a free curve: it has no
/// closed form.
pub fn gap(a: &Curve, b: &Curve, tol: Tol) -> Option<f64> {
    if matches!(a, Curve::Free(_)) || matches!(b, Curve::Free(_)) {
        return None;
    }
    if !hits(a, b, tol).is_empty() {
        return Some(0.0);
    }
    let from = |p: Point2, c: &Curve| c.nearest(p).map(|(_, q)| q);
    let mut least = f64::INFINITY;
    for (one, other) in [(a, b), (b, a)] {
        let ends = one.ends().map(|(p, q)| [p, q]);
        let middle = match one {
            Curve::Arc(c) => Some(c.center()),
            Curve::Circle(c) => Some(c.center()),
            _ => None,
        };
        // From a shared centre all of the other curve is as near as one of its points.
        let square = middle.map(|c| from(c, other).unwrap_or_else(|| other.at(0.0)));
        for p in ends.into_iter().flatten() {
            least = least.min(from(p, other).map_or(f64::INFINITY, |q| q.distance(p)));
        }
        if let Some(p) = square {
            least = least.min(from(p, one).map_or(f64::INFINITY, |q| q.distance(p)));
        }
    }
    Some(least)
}
