//! Authored planar profiles: analytic lines and circular arcs with persistent
//! segment identities, validated before any kernel sees them.
//!
//! Decisions that change topology (do two segments cross?) use the adaptive
//! `orient2d` predicate for line pairs and an explicit, declared coincidence
//! tolerance for curved pairs.

use std::collections::BTreeSet;
use std::f64::consts::TAU;
use std::fmt;

use glam::DVec2;

/// Persistent identity of an authored segment. Survives regeneration and save.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SegmentId(String);

impl SegmentId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for SegmentId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// An exact planar curve. Arcs are never replaced by polylines.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Curve2 {
    Line {
        from: DVec2,
        to: DVec2,
    },
    /// Circular arc from `from` to `to` around `center`, counter-clockwise when `ccw`.
    Arc {
        from: DVec2,
        to: DVec2,
        center: DVec2,
        radius: f64,
        ccw: bool,
    },
}

impl Curve2 {
    pub fn start(&self) -> DVec2 {
        match *self {
            Self::Line { from, .. } | Self::Arc { from, .. } => from,
        }
    }

    pub fn end(&self) -> DVec2 {
        match *self {
            Self::Line { to, .. } | Self::Arc { to, .. } => to,
        }
    }

    fn values(&self) -> Vec<f64> {
        match *self {
            Self::Line { from, to } => vec![from.x, from.y, to.x, to.y],
            Self::Arc { from, to, center, radius, .. } => {
                vec![from.x, from.y, to.x, to.y, center.x, center.y, radius]
            }
        }
    }

    /// Signed sweep angle of an arc in radians (positive counter-clockwise).
    /// A coincident start and end describe a full turn.
    pub fn sweep(&self) -> Option<f64> {
        match *self {
            Self::Line { .. } => None,
            Self::Arc { from, to, center, ccw, .. } => {
                let a0 = (from - center).to_angle();
                let a1 = (to - center).to_angle();
                let mut ccw_sweep = (a1 - a0).rem_euclid(TAU);
                if ccw_sweep == 0.0 {
                    ccw_sweep = TAU;
                }
                Some(if ccw { ccw_sweep } else { ccw_sweep - TAU })
            }
        }
    }

    pub fn length(&self) -> f64 {
        match *self {
            Self::Line { from, to } => from.distance(to),
            Self::Arc { radius, .. } => radius * self.sweep().unwrap_or(0.0).abs(),
        }
    }

    /// Point at normalised parameter `t` in [0, 1].
    pub fn point_at(&self, t: f64) -> DVec2 {
        match *self {
            Self::Line { from, to } => from.lerp(to, t),
            Self::Arc { from, center, radius, .. } => {
                let a0 = (from - center).to_angle();
                let a = a0 + self.sweep().unwrap_or(0.0) * t;
                center + DVec2::from_angle(a) * radius
            }
        }
    }

    /// Contribution of this segment to the signed area of a closed boundary:
    /// the chord's shoelace term plus, for an arc, the circular segment between
    /// chord and arc. Exact for lines and circular arcs.
    pub fn signed_area_term(&self) -> f64 {
        let chord = 0.5 * self.start().perp_dot(self.end());
        match *self {
            Self::Line { .. } => chord,
            Self::Arc { radius, .. } => {
                let theta = self.sweep().unwrap_or(0.0);
                chord + 0.5 * radius * radius * (theta - theta.sin())
            }
        }
    }

    /// Is the point (assumed on the arc's circle) inside the arc's angular span?
    fn arc_contains_angle(&self, p: DVec2, angular_tol: f64) -> bool {
        match *self {
            Self::Line { .. } => false,
            Self::Arc { from, center, .. } => {
                let sweep = self.sweep().unwrap_or(0.0);
                let a0 = (from - center).to_angle();
                let a = (p - center).to_angle();
                let delta = if sweep >= 0.0 { (a - a0).rem_euclid(TAU) } else { (a0 - a).rem_euclid(TAU) };
                delta <= sweep.abs() + angular_tol || delta >= TAU - angular_tol
            }
        }
    }

    /// Distance from a point to this curve.
    pub fn distance_to_point(&self, p: DVec2) -> f64 {
        match *self {
            Self::Line { from, to } => point_segment_distance(p, from, to),
            Self::Arc { from, to, center, radius, .. } => {
                let r = p - center;
                if r.length() > 0.0 && self.arc_contains_angle(p, 0.0) {
                    (r.length() - radius).abs()
                } else {
                    p.distance(from).min(p.distance(to))
                }
            }
        }
    }

    /// Intersection points of two curves, with points closer than `tol` merged.
    pub fn intersections(&self, other: &Curve2, tol: f64) -> Vec<DVec2> {
        let mut pts = match (*self, *other) {
            (Self::Line { from: a, to: b }, Self::Line { from: c, to: d }) => line_line_intersections(a, b, c, d),
            (Self::Line { from, to }, arc @ Self::Arc { .. }) | (arc @ Self::Arc { .. }, Self::Line { from, to }) => {
                line_arc_intersections(from, to, &arc, tol)
            }
            (a @ Self::Arc { .. }, b @ Self::Arc { .. }) => arc_arc_intersections(&a, &b, tol),
        };
        dedup_points(&mut pts, tol);
        pts
    }

    /// Minimum distance between two curves (zero when they intersect).
    pub fn distance_to_curve(&self, other: &Curve2, tol: f64) -> f64 {
        if !self.intersections(other, tol).is_empty() {
            return 0.0;
        }
        let mut best = f64::INFINITY;
        for p in [self.start(), self.end()] {
            best = best.min(other.distance_to_point(p));
        }
        for p in [other.start(), other.end()] {
            best = best.min(self.distance_to_point(p));
        }
        // Interior closest points between a line and an arc, or two arcs.
        match (*self, *other) {
            (Self::Line { from, to }, arc @ Self::Arc { center, .. })
            | (arc @ Self::Arc { center, .. }, Self::Line { from, to }) => {
                let foot = closest_point_on_segment(center, from, to);
                best = best.min(arc.distance_to_point(foot));
            }
            (a @ Self::Arc { center: c1, radius: r1, .. }, b @ Self::Arc { center: c2, radius: r2, .. }) => {
                let axis = c2 - c1;
                if axis.length() > 0.0 {
                    let u = axis / axis.length();
                    for p in [c1 + u * r1, c1 - u * r1] {
                        if a.arc_contains_angle(p, 0.0) {
                            best = best.min(b.distance_to_point(p));
                        }
                    }
                    for p in [c2 + u * r2, c2 - u * r2] {
                        if b.arc_contains_angle(p, 0.0) {
                            best = best.min(a.distance_to_point(p));
                        }
                    }
                } else {
                    // Concentric: radial projection of each endpoint onto the other arc.
                    for (p, other_arc, r_other) in
                        [(a.start(), &b, r2), (a.end(), &b, r2), (b.start(), &a, r1), (b.end(), &a, r1)]
                    {
                        let dir = (p - c1).normalize_or_zero();
                        let q = c1 + dir * r_other;
                        if other_arc.arc_contains_angle(q, 0.0) {
                            best = best.min(p.distance(q));
                        }
                    }
                }
            }
            _ => {}
        }
        best
    }

    /// Winding angle of this curve as seen from `p`.
    fn winding_angle(&self, p: DVec2) -> f64 {
        let a = self.start() - p;
        let b = self.end() - p;
        let chord = a.perp_dot(b).atan2(a.dot(b));
        match *self {
            Self::Line { .. } => chord,
            Self::Arc { from, to, center, radius, .. } => {
                // The arc differs from its chord by a full turn when p lies in
                // the circular segment between them.
                let side_mid = (to - from).perp_dot(self.point_at(0.5) - from);
                let side_p = (to - from).perp_dot(p - from);
                let in_segment = p.distance(center) < radius && side_mid * side_p > 0.0;
                let sweep = self.sweep().unwrap_or(0.0);
                if in_segment { chord + TAU * sweep.signum() } else { chord }
            }
        }
    }
}

fn point_segment_distance(p: DVec2, a: DVec2, b: DVec2) -> f64 {
    p.distance(closest_point_on_segment(p, a, b))
}

fn closest_point_on_segment(p: DVec2, a: DVec2, b: DVec2) -> DVec2 {
    let ab = b - a;
    let len2 = ab.length_squared();
    if len2 == 0.0 {
        return a;
    }
    let t = ((p - a).dot(ab) / len2).clamp(0.0, 1.0);
    a + ab * t
}

fn orient(a: DVec2, b: DVec2, c: DVec2) -> f64 {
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

fn line_line_intersections(a: DVec2, b: DVec2, c: DVec2, d: DVec2) -> Vec<DVec2> {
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

fn line_arc_intersections(a: DVec2, b: DVec2, arc: &Curve2, tol: f64) -> Vec<DVec2> {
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

fn arc_arc_intersections(a: &Curve2, b: &Curve2, tol: f64) -> Vec<DVec2> {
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

fn dedup_points(pts: &mut Vec<DVec2>, tol: f64) {
    let mut out: Vec<DVec2> = Vec::with_capacity(pts.len());
    for p in pts.drain(..) {
        if !out.iter().any(|q| q.distance(p) <= tol) {
            out.push(p);
        }
    }
    *pts = out;
}

/// A segment of a profile with its persistent identity.
#[derive(Debug, Clone, PartialEq)]
pub struct Segment {
    pub id: SegmentId,
    pub curve: Curve2,
}

/// Validation failures, named in the order the checks run.
#[derive(Debug, Clone, PartialEq)]
pub enum ProfileError {
    NonFinite { segment: SegmentId },
    TooFewSegments { count: usize },
    DuplicateSegmentId { segment: SegmentId },
    ArcRadiusMismatch { segment: SegmentId, deviation_mm: f64 },
    OpenBoundary { after: SegmentId, before: SegmentId, gap_mm: f64 },
    Degenerate { segment: SegmentId, length_mm: f64 },
    SelfIntersection { a: SegmentId, b: SegmentId, at: DVec2 },
    ZeroArea { area_mm2: f64 },
}

impl ProfileError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::NonFinite { .. } => "non_finite",
            Self::TooFewSegments { .. } => "too_few_segments",
            Self::DuplicateSegmentId { .. } => "duplicate_segment_id",
            Self::ArcRadiusMismatch { .. } => "arc_radius_mismatch",
            Self::OpenBoundary { .. } => "open_boundary",
            Self::Degenerate { .. } => "degenerate_segment",
            Self::SelfIntersection { .. } => "self_intersection",
            Self::ZeroArea { .. } => "zero_area",
        }
    }
}

impl fmt::Display for ProfileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFinite { segment } => write!(f, "segment {segment} has a non-finite value"),
            Self::TooFewSegments { count } => write!(f, "a closed profile needs at least 2 segments, got {count}"),
            Self::DuplicateSegmentId { segment } => write!(f, "segment id {segment} is used twice"),
            Self::ArcRadiusMismatch { segment, deviation_mm } => {
                write!(f, "arc {segment} end points are {deviation_mm} mm off its radius")
            }
            Self::OpenBoundary { after, before, gap_mm } => {
                write!(f, "open boundary: {gap_mm} mm gap between the end of {after} and the start of {before}")
            }
            Self::Degenerate { segment, length_mm } => write!(f, "segment {segment} is degenerate ({length_mm} mm)"),
            Self::SelfIntersection { a, b, at } => {
                write!(f, "segments {a} and {b} intersect at ({}, {})", at.x, at.y)
            }
            Self::ZeroArea { area_mm2 } => write!(f, "profile encloses no area ({area_mm2} mm2)"),
        }
    }
}

impl std::error::Error for ProfileError {}

/// A validated, closed, simple planar profile. Construct with [`Profile::new`].
#[derive(Debug, Clone, PartialEq)]
pub struct Profile {
    segments: Vec<Segment>,
    signed_area: f64,
}

impl Profile {
    /// Validates the segments with coincidence tolerance `tol_mm` and returns the profile.
    ///
    /// Checks, in order: finite values, segment count, unique ids, arc radius
    /// consistency, closure, non-degenerate segments, no self-intersection,
    /// non-zero area.
    pub fn new(segments: Vec<Segment>, tol_mm: f64) -> Result<Self, ProfileError> {
        for s in &segments {
            if s.curve.values().iter().any(|v| !v.is_finite()) {
                return Err(ProfileError::NonFinite { segment: s.id.clone() });
            }
        }
        if segments.len() < 2 {
            return Err(ProfileError::TooFewSegments { count: segments.len() });
        }
        let mut seen = BTreeSet::new();
        for s in &segments {
            if !seen.insert(s.id.clone()) {
                return Err(ProfileError::DuplicateSegmentId { segment: s.id.clone() });
            }
        }
        for s in &segments {
            if let Curve2::Arc { from, to, center, radius, .. } = s.curve {
                if radius <= tol_mm {
                    return Err(ProfileError::Degenerate { segment: s.id.clone(), length_mm: radius });
                }
                let dev = (from.distance(center) - radius).abs().max((to.distance(center) - radius).abs());
                if dev > tol_mm {
                    return Err(ProfileError::ArcRadiusMismatch { segment: s.id.clone(), deviation_mm: dev });
                }
            }
        }
        let n = segments.len();
        for i in 0..n {
            let a = &segments[i];
            let b = &segments[(i + 1) % n];
            let gap = a.curve.end().distance(b.curve.start());
            if gap > tol_mm {
                return Err(ProfileError::OpenBoundary { after: a.id.clone(), before: b.id.clone(), gap_mm: gap });
            }
        }
        for s in &segments {
            let len = s.curve.length();
            if len <= tol_mm {
                return Err(ProfileError::Degenerate { segment: s.id.clone(), length_mm: len });
            }
        }
        for i in 0..n {
            for j in (i + 1)..n {
                let adjacent_next = j == i + 1;
                let adjacent_prev = i == 0 && j == n - 1;
                let pts = segments[i].curve.intersections(&segments[j].curve, tol_mm);
                let shared: Vec<DVec2> = {
                    let mut v = Vec::new();
                    if adjacent_next {
                        v.push(segments[i].curve.end());
                    }
                    if adjacent_prev {
                        v.push(segments[i].curve.start());
                    }
                    v
                };
                let offending = pts.into_iter().find(|p| !shared.iter().any(|q| q.distance(*p) <= tol_mm));
                if let Some(at) = offending {
                    return Err(ProfileError::SelfIntersection {
                        a: segments[i].id.clone(),
                        b: segments[j].id.clone(),
                        at,
                    });
                }
                // Collinear back-tracking between neighbours is an overlap, not a junction.
                if (adjacent_next || adjacent_prev)
                    && let (Curve2::Line { from: a0, to: a1 }, Curve2::Line { from: b0, to: b1 }) =
                        (segments[i].curve, segments[j].curve)
                {
                    let (u, v) = if adjacent_next { (a1 - a0, b1 - b0) } else { (b1 - b0, a1 - a0) };
                    if u.perp_dot(v) == 0.0 && u.dot(v) < 0.0 {
                        let at = if adjacent_next { a1 } else { a0 };
                        return Err(ProfileError::SelfIntersection {
                            a: segments[i].id.clone(),
                            b: segments[j].id.clone(),
                            at,
                        });
                    }
                }
            }
        }
        let signed_area: f64 = segments.iter().map(|s| s.curve.signed_area_term()).sum();
        if signed_area.abs() <= tol_mm * tol_mm {
            return Err(ProfileError::ZeroArea { area_mm2: signed_area });
        }
        Ok(Self { segments, signed_area })
    }

    /// Axis-aligned rectangle, counter-clockwise, with ids `<prefix>.bottom|right|top|left`.
    pub fn rectangle(prefix: &str, min: DVec2, max: DVec2, tol_mm: f64) -> Result<Self, ProfileError> {
        let p = [min, DVec2::new(max.x, min.y), max, DVec2::new(min.x, max.y)];
        let names = ["bottom", "right", "top", "left"];
        let segments = (0..4)
            .map(|i| Segment {
                id: SegmentId::new(format!("{prefix}.{}", names[i])),
                curve: Curve2::Line { from: p[i], to: p[(i + 1) % 4] },
            })
            .collect();
        Self::new(segments, tol_mm)
    }

    pub fn segments(&self) -> &[Segment] {
        &self.segments
    }

    /// Signed enclosed area (positive when counter-clockwise), exact for lines and arcs.
    pub fn signed_area(&self) -> f64 {
        self.signed_area
    }

    pub fn area(&self) -> f64 {
        self.signed_area.abs()
    }

    pub fn is_ccw(&self) -> bool {
        self.signed_area > 0.0
    }

    pub fn perimeter(&self) -> f64 {
        self.segments.iter().map(|s| s.curve.length()).sum()
    }

    pub fn segment(&self, id: &str) -> Option<&Segment> {
        self.segments.iter().find(|s| s.id.as_str() == id)
    }

    /// Strict interior test by winding number. Points on the boundary are
    /// undefined; callers establish a positive clearance first.
    pub fn contains_point(&self, p: DVec2) -> bool {
        let total: f64 = self.segments.iter().map(|s| s.curve.winding_angle(p)).sum();
        (total / TAU).round() != 0.0
    }

    /// Minimum distance between this boundary and another, with the nearest segment pair.
    pub fn clearance_to(&self, other: &Profile, tol_mm: f64) -> Clearance {
        let mut best = Clearance {
            distance_mm: f64::INFINITY,
            segment: self.segments[0].id.clone(),
            other_segment: other.segments[0].id.clone(),
        };
        for a in &self.segments {
            for b in &other.segments {
                let d = a.curve.distance_to_curve(&b.curve, tol_mm);
                if d < best.distance_mm {
                    best = Clearance { distance_mm: d, segment: a.id.clone(), other_segment: b.id.clone() };
                }
            }
        }
        best
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Clearance {
    pub distance_mm: f64,
    pub segment: SegmentId,
    pub other_segment: SegmentId,
}

/// Signed area of a closed loop given as ordered edges with start, mid and end
/// points; circular edges add their circular segment. Used to measure section
/// loops reported by a kernel. Returns `None` for a curve kind it cannot
/// integrate exactly.
pub fn loop_signed_area(edges: &[(bool, DVec2, DVec2, DVec2, Option<f64>)]) -> Option<f64> {
    let mut area = 0.0;
    for &(is_circle, s, m, e, radius) in edges {
        area += 0.5 * s.perp_dot(e);
        if is_circle {
            let r = radius?;
            let turn = orient(s, m, e);
            if turn == 0.0 {
                return None;
            }
            // Central angle subtended by the chord, on the side of the mid point.
            let half_chord = (s.distance(e) / (2.0 * r)).clamp(0.0, 1.0);
            let small = 2.0 * half_chord.asin();
            // The mid point is on the far side of the centre for a major arc.
            let chord_mid = (s + e) * 0.5;
            let sagitta = m.distance(chord_mid);
            let theta = if sagitta > r { TAU - small } else { small };
            // Mid point to the right of travel (turn < 0) means a clockwise arc.
            let theta = if turn > 0.0 { theta } else { -theta };
            area += 0.5 * r * r * (theta - theta.sin());
        }
    }
    Some(area)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOL: f64 = 0.001;

    fn line(id: &str, a: (f64, f64), b: (f64, f64)) -> Segment {
        Segment { id: SegmentId::new(id), curve: Curve2::Line { from: a.into(), to: b.into() } }
    }

    fn fixture_outer() -> Vec<Segment> {
        vec![
            line("seg-base", (0.0, 0.0), (1200.0, 0.0)),
            line("seg-right", (1200.0, 0.0), (1200.0, 1450.0)),
            Segment {
                id: SegmentId::new("seg-arc"),
                curve: Curve2::Arc {
                    from: DVec2::new(1200.0, 1450.0),
                    to: DVec2::new(0.0, 1450.0),
                    center: DVec2::new(600.0, 325.0),
                    radius: 1275.0,
                    ccw: true,
                },
            },
            line("seg-left", (0.0, 1450.0), (0.0, 0.0)),
        ]
    }

    #[test]
    fn fixture_outer_area_matches_closed_form() {
        let p = Profile::new(fixture_outer(), TOL).unwrap();
        let closed_form = 1200.0 * 1450.0 + 1275.0_f64.powi(2) * (600.0_f64 / 1275.0).asin() - 600.0 * 1125.0;
        assert!((p.area() - closed_form).abs() < 1e-6, "{} vs {closed_form}", p.area());
        assert!(p.is_ccw());
        let arc_len = 1275.0 * 2.0 * (600.0_f64 / 1275.0).asin();
        assert!((p.perimeter() - (1200.0 + 2.0 * 1450.0 + arc_len)).abs() < 1e-9);
        // The arc passes through the apex.
        let apex = p.segment("seg-arc").unwrap().curve.point_at(0.5);
        assert!(apex.distance(DVec2::new(600.0, 1600.0)) < 1e-9);
    }

    #[test]
    fn open_loop_names_the_gap() {
        let mut segs = fixture_outer();
        segs[3] = line("seg-left", (0.0, 1450.0), (0.0, 10.0));
        let err = Profile::new(segs, TOL).unwrap_err();
        match err {
            ProfileError::OpenBoundary { after, before, gap_mm } => {
                assert_eq!(after.as_str(), "seg-left");
                assert_eq!(before.as_str(), "seg-base");
                assert!((gap_mm - 10.0).abs() < 1e-12);
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn bowtie_is_self_intersecting() {
        let segs = vec![
            line("s1", (0.0, 0.0), (1200.0, 0.0)),
            line("s2", (1200.0, 0.0), (0.0, 1450.0)),
            line("s3", (0.0, 1450.0), (1200.0, 1450.0)),
            line("s4", (1200.0, 1450.0), (0.0, 0.0)),
        ];
        match Profile::new(segs, TOL).unwrap_err() {
            ProfileError::SelfIntersection { a, b, at } => {
                assert_eq!((a.as_str(), b.as_str()), ("s2", "s4"));
                assert!(at.distance(DVec2::new(600.0, 725.0)) < 1e-9);
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn collinear_backtrack_is_rejected() {
        let segs = vec![
            line("s1", (0.0, 0.0), (10.0, 0.0)),
            line("s2", (10.0, 0.0), (5.0, 0.0)),
            line("s3", (5.0, 0.0), (0.0, 0.0)),
        ];
        assert!(Profile::new(segs, TOL).is_err());
    }

    #[test]
    fn arc_crossing_a_line_is_found() {
        // A chord across the arc cap.
        let arc = fixture_outer()[2].curve;
        let chord = Curve2::Line { from: DVec2::new(0.0, 1500.0), to: DVec2::new(1200.0, 1500.0) };
        let pts = arc.intersections(&chord, TOL);
        assert_eq!(pts.len(), 2);
        // Chord at y = 1500 is 989.949 mm long between the crossings.
        assert!((pts[0].distance(pts[1]) - 989.949).abs() < 1e-3);
    }

    #[test]
    fn non_finite_and_degenerate_are_typed() {
        let mut segs = fixture_outer();
        segs[0] = line("seg-base", (0.0, 0.0), (f64::NAN, 0.0));
        assert_eq!(Profile::new(segs, TOL).unwrap_err().code(), "non_finite");
        let segs = vec![line("a", (0.0, 0.0), (0.0, 0.0)), line("b", (0.0, 0.0), (0.0, 0.0))];
        assert_eq!(Profile::new(segs, TOL).unwrap_err().code(), "degenerate_segment");
    }

    #[test]
    fn clearance_and_containment_of_the_opening() {
        let outer = Profile::new(fixture_outer(), TOL).unwrap();
        let opening = Profile::rectangle("op", DVec2::new(110.0, 200.0), DVec2::new(1090.0, 1380.0), TOL).unwrap();
        let c = outer.clearance_to(&opening, TOL);
        assert!((c.distance_mm - 110.0).abs() < 1e-9, "{c:?}");
        assert!(outer.contains_point(DVec2::new(110.0, 200.0)));
        let thin = Profile::rectangle("op", DVec2::new(0.004, 200.0), DVec2::new(1090.0, 1380.0), TOL).unwrap();
        let c = outer.clearance_to(&thin, TOL);
        assert!((c.distance_mm - 0.004).abs() < 1e-9, "{c:?}");
        assert_eq!(c.segment.as_str(), "seg-left");
        // Clearance to the arc: top corners of a tall opening.
        let tall = Profile::rectangle("op", DVec2::new(110.0, 200.0), DVec2::new(1090.0, 1500.0), TOL).unwrap();
        let c = outer.clearance_to(&tall, TOL);
        let corner = DVec2::new(110.0, 1500.0);
        let expected = 1275.0 - corner.distance(DVec2::new(600.0, 325.0));
        assert!((c.distance_mm - expected).abs() < 1e-9, "{c:?} vs {expected}");
        assert!(!outer.contains_point(DVec2::new(600.0, 1600.5)));
        assert!(outer.contains_point(DVec2::new(600.0, 1599.5)));
    }

    #[test]
    fn loop_area_from_three_point_arcs() {
        let p = Profile::new(fixture_outer(), TOL).unwrap();
        let edges: Vec<_> = p
            .segments()
            .iter()
            .map(|s| {
                let r = match s.curve {
                    Curve2::Arc { radius, .. } => Some(radius),
                    Curve2::Line { .. } => None,
                };
                (r.is_some(), s.curve.start(), s.curve.point_at(0.5), s.curve.end(), r)
            })
            .collect();
        let a = loop_signed_area(&edges).unwrap();
        assert!((a - p.signed_area()).abs() < 1e-6);
        // Reversed traversal flips the sign.
        let rev: Vec<_> = edges.iter().rev().map(|&(c, s, m, e, r)| (c, e, m, s, r)).collect();
        assert!((loop_signed_area(&rev).unwrap() + p.signed_area()).abs() < 1e-6);
    }
}
