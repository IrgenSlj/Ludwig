//! Constructions from model-space points. A host resolves its references before calling these functions.

use crate::curve::{Arc, Circle, Curve, Refusal, in_space};
use crate::path::{Path, Refused};
use ludwig_math::predicates::orient2d_det;
use ludwig_math::tol::Tol;
use ludwig_math::vec::{Dir2, Point2, Vec2};

/// A circle whose diameter joins the two points.
pub fn circle_diameter(a: Point2, b: Point2, tol: Tol) -> Result<Circle, Refusal> {
    if !in_space(a) || !in_space(b) {
        return Err(Refusal::OutOfSpace);
    }
    Circle::new(a.midpoint(b), a.distance(b) * 0.5, tol)
}

/// The circumcircle of three distinct points. Validates the radius against all three witnesses.
pub fn circle_through(points: [Point2; 3], tol: Tol) -> Result<Circle, Refusal> {
    let (center, radius) = circumcircle(points, tol)?;
    Circle::new(center, radius, tol)
}

fn circumcircle(mut points: [Point2; 3], tol: Tol) -> Result<(Point2, f64), Refusal> {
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
    if !in_space(center) || !radius.is_finite() {
        return Err(Refusal::OutOfSpace);
    }
    if [b, c].into_iter().any(|p| (p.distance(center) - radius).abs() > tol.mm()) {
        return Err(Refusal::OffCircle);
    }
    Ok((center, radius))
}

/// Store a circle as two counter-clockwise semicircles with shared ends (D7).
pub fn circle_path(circle: &Circle, tol: Tol) -> Result<Path, Refused> {
    Path::from_circle(*circle, tol)
}

/// The arc from start to end through the middle point, including sweeps greater than a half turn.
pub fn arc_through(start: Point2, through: Point2, end: Point2, tol: Tol) -> Result<Arc, Refusal> {
    let (center, _) = circumcircle([start, through, end], tol)?;
    let ccw = orient2d_det(start, through, end) > 0.0;
    let arc = Arc::new(center, start, end, ccw, tol)?;
    if Curve::Arc(arc).point_on(through, tol).is_none() {
        return Err(Refusal::OffCircle);
    }
    Ok(arc)
}

/// The side of the directed chord on which an arc bows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

/// A minor arc (or semicircle) from its chord, radius and side of the bow.
pub fn arc_radius(start: Point2, end: Point2, radius: f64, side: Side, tol: Tol) -> Result<Arc, Refusal> {
    if !in_space(start) || !in_space(end) || !radius.is_finite() {
        return Err(Refusal::OutOfSpace);
    }
    let d = end - start;
    let length = d.length();
    if length <= tol.mm() || radius <= tol.mm() {
        return Err(Refusal::Degenerate);
    }
    let half = length * 0.5;
    if radius < half {
        return Err(Refusal::OffCircle);
    }
    let ccw = side == Side::Right;
    // Product form keeps the small difference between radius and half-chord near a semicircle.
    let height = ((radius - half) * (radius + half)).sqrt();
    let across = if ccw { d.perp() } else { -d.perp() } * (1.0 / length);
    let center = start.midpoint(end) + across * height;
    let arc = Arc::new(center, start, end, ccw, tol)?;
    if (arc.radius() - radius).abs() > tol.mm() {
        return Err(Refusal::OffCircle);
    }
    Ok(arc)
}

/// From start to end with the given direction of travel at start. The centre lies on the start normal.
/// A chord within resolution of the tangent line gives no finite, resolved circle.
pub fn arc_tangent(start: Point2, tangent: Dir2, end: Point2, tol: Tol) -> Result<Arc, Refusal> {
    if !in_space(start) || !in_space(end) {
        return Err(Refusal::OutOfSpace);
    }
    let chord = end - start;
    let normal = tangent.perp().vec();
    let height = chord.dot(normal);
    if height.abs() <= tol.mm() {
        return Err(Refusal::Degenerate);
    }
    // Equal squared distances from the centre to both ends solve 2r · (chord · normal) = |chord|².
    let radius = chord.length_squared() / (2.0 * height);
    let center = start + normal * radius;
    let arc = Arc::new(center, start, end, radius > 0.0, tol)?;
    if (center - start).dot(tangent.vec()).abs() > tol.mm() {
        return Err(Refusal::OffCircle);
    }
    Ok(arc)
}
