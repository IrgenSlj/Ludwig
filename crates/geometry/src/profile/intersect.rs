//! Exact predicates and curve intersections. Line pairs use the adaptive
//! `orient2d` predicate; pairs with an arc use the declared coincidence tolerance.

use glam::DVec2;

use super::Curve2;

pub(super) fn point_segment_distance(p: DVec2, a: DVec2, b: DVec2) -> f64 {
    p.distance(closest_point_on_segment(p, a, b))
}

pub(super) fn closest_point_on_segment(p: DVec2, a: DVec2, b: DVec2) -> DVec2 {
    let ab = b - a;
    let len2 = ab.length_squared();
    if len2 == 0.0 {
        return a;
    }
    let t = ((p - a).dot(ab) / len2).clamp(0.0, 1.0);
    a + ab * t
}

pub(super) fn orient(a: DVec2, b: DVec2, c: DVec2) -> f64 {
    robust::orient2d(
        robust::Coord { x: a.x, y: a.y },
        robust::Coord { x: b.x, y: b.y },
        robust::Coord { x: c.x, y: c.y },
    )
}

fn on_segment_collinear(a: DVec2, b: DVec2, p: DVec2) -> bool {
    p.x >= a.x.min(b.x) && p.x <= a.x.max(b.x) && p.y >= a.y.min(b.y) && p.y <= a.y.max(b.y)
}

/// Exact test (adaptive predicates) for whether two closed segments share a point.
pub fn segments_intersect_exact(a: DVec2, b: DVec2, c: DVec2, d: DVec2) -> bool {
    let d1 = orient(c, d, a);
    let d2 = orient(c, d, b);
    let d3 = orient(a, b, c);
    let d4 = orient(a, b, d);
    if ((d1 > 0.0 && d2 < 0.0) || (d1 < 0.0 && d2 > 0.0)) && ((d3 > 0.0 && d4 < 0.0) || (d3 < 0.0 && d4 > 0.0)) {
        return true;
    }
    (d1 == 0.0 && on_segment_collinear(c, d, a))
        || (d2 == 0.0 && on_segment_collinear(c, d, b))
        || (d3 == 0.0 && on_segment_collinear(a, b, c))
        || (d4 == 0.0 && on_segment_collinear(a, b, d))
}

pub(super) fn line_line_intersections(a: DVec2, b: DVec2, c: DVec2, d: DVec2) -> Vec<DVec2> {
    if !segments_intersect_exact(a, b, c, d) {
        return Vec::new();
    }
    let r = b - a;
    let s = d - c;
    let denom = r.perp_dot(s);
    if denom != 0.0 {
        let t = (c - a).perp_dot(s) / denom;
        return vec![a + r * t];
    }
    // Collinear overlap: report the overlap's end points.
    let mut pts = Vec::new();
    for p in [a, b] {
        if on_segment_collinear(c, d, p) {
            pts.push(p);
        }
    }
    for p in [c, d] {
        if on_segment_collinear(a, b, p) {
            pts.push(p);
        }
    }
    pts
}

pub(super) fn line_arc_intersections(a: DVec2, b: DVec2, arc: &Curve2, tol: f64) -> Vec<DVec2> {
    let Curve2::Arc { center, radius, .. } = *arc else { return Vec::new() };
    let d = b - a;
    let f = a - center;
    let qa = d.length_squared();
    if qa == 0.0 {
        return Vec::new();
    }
    let qb = 2.0 * f.dot(d);
    let qc = f.length_squared() - radius * radius;
    let mut disc = qb * qb - 4.0 * qa * qc;
    // Treat a near-tangent line within `tol` of the circle as touching.
    let foot = closest_point_on_segment(center, a, b);
    if disc < 0.0 && (foot.distance(center) - radius).abs() <= tol {
        disc = 0.0;
    }
    if disc < 0.0 {
        return Vec::new();
    }
    let sq = disc.sqrt();
    let len = qa.sqrt();
    let t_tol = tol / len;
    let ang_tol = tol / radius;
    let mut out = Vec::new();
    for t in [(-qb - sq) / (2.0 * qa), (-qb + sq) / (2.0 * qa)] {
        if t >= -t_tol && t <= 1.0 + t_tol {
            let p = a + d * t.clamp(0.0, 1.0);
            if arc.arc_contains_angle(p, ang_tol) {
                out.push(p);
            }
        }
    }
    out
}

pub(super) fn arc_arc_intersections(a: &Curve2, b: &Curve2, tol: f64) -> Vec<DVec2> {
    let (Curve2::Arc { center: c1, radius: r1, .. }, Curve2::Arc { center: c2, radius: r2, .. }) = (*a, *b) else {
        return Vec::new();
    };
    let d = c1.distance(c2);
    if d == 0.0 {
        if (r1 - r2).abs() > tol {
            return Vec::new();
        }
        // Same circle: overlapping spans share their contained end points.
        let mut pts = Vec::new();
        for p in [a.start(), a.end()] {
            if b.arc_contains_angle(p, tol / r2) {
                pts.push(p);
            }
        }
        for p in [b.start(), b.end()] {
            if a.arc_contains_angle(p, tol / r1) {
                pts.push(p);
            }
        }
        return pts;
    }
    if d > r1 + r2 + tol || d < (r1 - r2).abs() - tol {
        return Vec::new();
    }
    let x = (d * d + r1 * r1 - r2 * r2) / (2.0 * d);
    let h = (r1 * r1 - x * x).max(0.0).sqrt();
    let u = (c2 - c1) / d;
    let base = c1 + u * x;
    let n = u.perp();
    let mut out = Vec::new();
    for p in [base + n * h, base - n * h] {
        if a.arc_contains_angle(p, tol / r1) && b.arc_contains_angle(p, tol / r2) {
            out.push(p);
        }
    }
    out
}

pub(super) fn dedup_points(pts: &mut Vec<DVec2>, tol: f64) {
    let mut out: Vec<DVec2> = Vec::with_capacity(pts.len());
    for p in pts.drain(..) {
        if !out.iter().any(|q| q.distance(p) <= tol) {
            out.push(p);
        }
    }
    *pts = out;
}
