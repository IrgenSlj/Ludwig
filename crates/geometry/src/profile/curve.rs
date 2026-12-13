//! Exact planar curves: lines and circular arcs, with their length, area term,
//! distances and winding.

use std::f64::consts::TAU;

use glam::DVec2;

use super::intersect::{
    arc_arc_intersections, closest_point_on_segment, dedup_points, line_arc_intersections, line_line_intersections,
    point_segment_distance,
};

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

    pub(super) fn values(&self) -> Vec<f64> {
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
    pub(super) fn arc_contains_angle(&self, p: DVec2, angular_tol: f64) -> bool {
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
    pub(super) fn winding_angle(&self, p: DVec2) -> f64 {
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
