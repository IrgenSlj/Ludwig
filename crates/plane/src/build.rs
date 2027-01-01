//! Constructions from model-space points. A host resolves its references before calling these functions.

use crate::curve::{Arc, Circle, Curve, Refusal, Seg, Way, in_space};
use crate::path::{Path, Refused, Span};
use ludwig_math::angle::{direction, rotate};
use ludwig_math::predicates::orient2d_det;
use ludwig_math::sorted::sort_by;
use ludwig_math::tol::Tol;
use ludwig_math::vec::{Dir2, Point2, Vec2};

/// An axis-aligned rectangle through two opposite corners.
pub fn rectangle(a: Point2, b: Point2, tol: Tol) -> Result<Path, Refused> {
    straight_loop(a, [Point2::new(b.x, a.y), b, Point2::new(a.x, b.y)], tol)
}

/// A rectangle whose first side is `a`–`b`. The third pick sets the
/// perpendicular height and the side on which the rectangle lies.
pub fn rectangle_from_side(a: Point2, b: Point2, near: Point2, tol: Tol) -> Result<Path, Refused> {
    if !in_space(near) {
        return Err(Refused { span: 1, why: Refusal::OutOfSpace });
    }
    let side = Seg::new(a, b, tol).map_err(|why| Refused { span: 0, why })?;
    let normal = side.tangent(0.0).perp().vec();
    let offset = normal * (near - a).dot(normal);
    straight_loop(a, [b, b + offset, a + offset], tol)
}

/// The sides of a path that is a rectangle: the one that lies nearer the x axis, then the other.
pub fn sides(path: &Path, tol: Tol) -> Option<[f64; 2]> {
    let [Curve::Seg(a), Curve::Seg(b), Curve::Seg(c), Curve::Seg(_)] = path.curves() else { return None };
    let [a, b, c] = [a, b, c].map(|side| side.b() - side.a());
    let right = a.dot(b).abs() <= tol.mm() * a.length().max(b.length()) && (a + c).length() <= tol.mm();
    (path.closed() && right).then(|| if a.x.abs() >= a.y.abs() { [a, b] } else { [b, a] }.map(Vec2::length))
}

/// A rectangle with other [`sides`]: its middle stays, and so do its turn and the order of its corners.
pub fn resized(path: &Path, to: [f64; 2], tol: Tol) -> Option<Result<Path, Refused>> {
    let was = sides(path, tol)?;
    let corners: Vec<Point2> = path.curves().iter().map(|side| side.at(0.0)).collect();
    let middle = corners[0].midpoint(corners[2]);
    let (first, second) = (corners[1] - corners[0], corners[2] - corners[1]);
    let [i, j] = if first.x.abs() >= first.y.abs() { [0, 1] } else { [1, 0] };
    // A side along an axis is divided to exactly one there, so round sizes stay round.
    let half = |side: Vec2, k: usize| Vec2::new(side.x / was[k], side.y / was[k]) * (0.5 * to[k]);
    let (along, over) = (half(first, i), half(second, j));
    let corner = |a: f64, b: f64| middle + along * a + over * b;
    Some(straight_loop(corner(-1.0, -1.0), [corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0)], tol))
}

/// What the radius witness means on a regular polygon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PolygonRadius {
    /// The witness is a vertex on the circumcircle.
    Inscribed,
    /// The witness is the midpoint of a side tangent to the incircle.
    Circumscribed,
}

/// A regular polygon in counter-clockwise order, closed at the original start.
pub fn regular_polygon(
    centre: Point2,
    witness: Point2,
    sides: u16,
    kind: PolygonRadius,
    tol: Tol,
) -> Result<Path, Refused> {
    if !in_space(centre) || !in_space(witness) {
        return Err(Refused { span: 0, why: Refusal::OutOfSpace });
    }
    if sides < 3 || centre.distance(witness) <= tol.mm() {
        return Err(Refused { span: 0, why: Refusal::Degenerate });
    }
    let step = 360.0 / f64::from(sides);
    let (radial, phase) = match kind {
        PolygonRadius::Inscribed => (witness - centre, 0.0),
        PolygonRadius::Circumscribed => {
            let half = step * 0.5;
            let cosine = direction(half).expect("polygon angle is finite").x();
            ((witness - centre) * (1.0 / cosine), -half)
        }
    };
    let vertex = |i| {
        let turn = direction(step * f64::from(i) + phase).expect("polygon angle is finite");
        centre + rotate(radial, turn)
    };
    let start = if kind == PolygonRadius::Inscribed { witness } else { vertex(0) };
    straight_loop(start, (1..sides).map(vertex), tol)
}

pub(crate) fn straight_loop(start: Point2, rest: impl IntoIterator<Item = Point2>, tol: Tol) -> Result<Path, Refused> {
    let spans: Vec<_> = rest.into_iter().chain([start]).map(|to| Span::Line { to }).collect();
    Path::new(start, &spans, tol)
}

/// The whole ellipse round `center` with an axis that ends at `end`, and the other half as long as `half`: a circle when
/// both are as long.
pub fn ellipse(center: Point2, end: Point2, half: f64, tol: Tol) -> Result<Path, Refused> {
    let refused = |why| Refused { span: 0, why };
    let (axis, half) = (end - center, half.abs());
    let long = axis.length();
    if !in_space(center) || !in_space(end) || !half.is_finite() {
        return Err(refused(Refusal::OutOfSpace));
    }
    if long <= tol.mm() || half <= tol.mm() {
        return Err(refused(Refusal::Degenerate));
    }
    if (long - half).abs() <= tol.mm() {
        return Path::from_circle(Circle::new(center, long, tol).map_err(refused)?, tol);
    }
    let (start, ratio) =
        if long > half { (end, half / long) } else { (center + axis.perp() * (half / long), long / half) };
    let way = Way::Ellipse { center, long: start - center, ratio, ccw: true };
    let opposite = center + (center - start);
    Path::new(start, &[Span::Free { way, to: opposite }, Span::Free { way, to: start }], tol)
}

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
    sort_by(&mut points, |a, b| a.x.total_cmp(&b.x).then_with(|| a.y.total_cmp(&b.y)));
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
