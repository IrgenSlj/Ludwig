//! Constructions from model-space points. A host resolves its references before calling these functions.

use crate::curve::{Circle, Refusal, in_space};
use crate::path::{Path, Refused, Span};
use ludwig_math::predicates::orient2d_det;
use ludwig_math::tol::Tol;
use ludwig_math::vec::{Point2, Vec2};

/// A circle whose diameter joins the two points.
pub fn circle_diameter(a: Point2, b: Point2, tol: Tol) -> Result<Circle, Refusal> {
    if !in_space(a) || !in_space(b) {
        return Err(Refusal::OutOfSpace);
    }
    Circle::new(a.midpoint(b), a.distance(b) * 0.5, tol)
}

/// The circumcircle of three distinct points. Validates the radius against all three witnesses.
pub fn circle_through(mut points: [Point2; 3], tol: Tol) -> Result<Circle, Refusal> {
    if !points.into_iter().all(in_space) {
        return Err(Refusal::OutOfSpace);
    }
    // Choose the same local origin for every ordering of the same three points.
    points.sort_unstable_by(|a, b| a.x.total_cmp(&b.x).then_with(|| a.y.total_cmp(&b.y)));
    let [a, b, c] = points;
    let u = b - a;
    let v = c - a;
    let u2 = u.length_squared();
    let v2 = v.length_squared();
    let min2 = tol.mm() * tol.mm();
    if u2.min(v2).min((c - b).length_squared()) <= min2 {
        return Err(Refusal::Degenerate);
    }
    let determinant = orient2d_det(a, b, c);
    if determinant == 0.0 {
        return Err(Refusal::Degenerate);
    }
    // The bisectors in coordinates relative to a solve 2 u·offset = |u|² and 2 v·offset = |v|².
    let d = 2.0 * determinant;
    let offset = Vec2::new((u2 * v.y - v2 * u.y) / d, (v2 * u.x - u2 * v.x) / d);
    let center = a + offset;
    let radius = center.distance(a);
    let circle = Circle::new(center, radius, tol)?;
    if [b, c].into_iter().any(|p| (p.distance(center) - radius).abs() > tol.mm()) {
        return Err(Refusal::OffCircle);
    }
    Ok(circle)
}

/// Store a circle as two counter-clockwise semicircles with shared ends (D7).
pub fn circle_path(circle: &Circle, tol: Tol) -> Result<Path, Refused> {
    let center = circle.center();
    let across = Vec2::new(circle.radius(), 0.0);
    let (east, west) = (center + across, center - across);
    Path::new(east, &[Span::Arc { center, to: west, ccw: true }, Span::Arc { center, to: east, ccw: true }], tol)
}
