//! Offset intersection branch through the sharp corner, and its finite-span limits.

use super::{Edge, Fault};
use crate::curve::Curve;
use ludwig_math::curve::{Circle2, Line2};
use ludwig_math::intersect::{Hits2, LineLine2, circle_circle_2d, line_circle_2d, line_line_2d};
use ludwig_math::sorted::sort_by;
use ludwig_math::tol::Tol;
use ludwig_math::vec::{Dir2, Point2, Vec2};

#[derive(Clone, Copy)]
enum Offset {
    Line { line: Line2, shift: Vec2 },
    Circle { circle: Circle2, rate: f64 },
}

impl Offset {
    fn new(edge: Edge, sign: f64) -> Self {
        let tangent = edge.direction(edge.at);
        let shift = tangent.perp() * sign;
        match edge.curve {
            Curve::Seg(s) => Self::Line { line: Line2 { origin: s.a(), dir: tangent }, shift },
            Curve::Arc(a) => {
                let rate = shift.dot(edge.curve.at(edge.at) - a.center()).signum();
                Self::Circle { circle: Circle2 { center: a.center(), radius: a.radius() }, rate }
            }
            Curve::Circle(_) | Curve::Free(_) => unreachable!("a fillet refuses what is no line or arc"),
        }
    }

    fn line_at(line: Line2, shift: Vec2, r: f64) -> Line2 {
        Line2 { origin: line.origin + shift * r, ..line }
    }

    fn circle_at(circle: Circle2, rate: f64, r: f64) -> Option<Circle2> {
        let radius = circle.radius + rate * r;
        (radius > 0.0).then_some(Circle2 { radius, ..circle })
    }

    fn normal(self, at: Point2) -> Option<Vec2> {
        match self {
            Self::Line { shift, .. } => Some(shift),
            Self::Circle { circle, rate } => Dir2::new(at - circle.center).map(|d| d * rate),
        }
    }

    fn contact(self, at: Point2, r: f64) -> Option<Point2> {
        match self {
            Self::Line { line, shift } => {
                let p = at - shift * r;
                Some(line.at(line.param(p)))
            }
            Self::Circle { circle, .. } => Dir2::new(at - circle.center).map(|d| circle.center + d * circle.radius),
        }
    }

    /// Radius where the centre ray from an endpoint meets this offset. The squared terms
    /// cancel for a radial offset, since the centre ray and the radius both move at unit speed.
    fn endpoint(self, p: Point2, n: Vec2) -> f64 {
        match self {
            Self::Line { line, shift } => -line.signed_distance(p) / line.dir.vec().cross(n - shift),
            Self::Circle { circle, rate } => {
                let v = p - circle.center;
                let d = v.length();
                (circle.radius - d) * (circle.radius + d) / (2.0 * (v.dot(n) - circle.radius * rate))
            }
        }
    }
}

pub(super) struct Offsets {
    edges: [Edge; 2],
    loci: [Offset; 2],
    /// Selects the same root throughout the family of offset intersections.
    first: bool,
}

impl Offsets {
    pub(super) fn new(at: Point2, edges: [Edge; 2], turn: f64, tol: Tol) -> Result<Self, Fault> {
        if turn == 0.0 {
            return Err(Fault::NoFillet);
        }
        let loci = [Offset::new(edges[0], turn.signum()), Offset::new(edges[1], -turn.signum())];
        let mut out = Self { edges, loci, first: true };
        out.first = match out.intersection(0.0, tol) {
            Hits2::Two(a, b) => at.distance(a) < at.distance(b),
            // Two tangent carriers have no unique transverse branch through the chosen corner.
            Hits2::Tangent(_) if loci.iter().all(|l| matches!(l, Offset::Line { .. })) => true,
            _ => return Err(Fault::NoFillet),
        };
        Ok(out)
    }

    fn intersection(&self, r: f64, tol: Tol) -> Hits2 {
        match self.loci {
            [Offset::Line { line: a, shift: u }, Offset::Line { line: b, shift: v }] => {
                match line_line_2d(&Offset::line_at(a, u, r), &Offset::line_at(b, v, r), tol) {
                    LineLine2::Point { at, .. } => Hits2::Tangent(at),
                    _ => Hits2::None,
                }
            }
            [Offset::Line { line, shift }, Offset::Circle { circle, rate }]
            | [Offset::Circle { circle, rate }, Offset::Line { line, shift }] => Offset::circle_at(circle, rate, r)
                .map_or(Hits2::None, |c| line_circle_2d(&Offset::line_at(line, shift, r), &c, tol)),
            [Offset::Circle { circle: a, rate: u }, Offset::Circle { circle: b, rate: v }] => {
                match (Offset::circle_at(a, u, r), Offset::circle_at(b, v, r)) {
                    (Some(a), Some(b)) => circle_circle_2d(&a, &b, tol),
                    _ => Hits2::None,
                }
            }
        }
    }

    pub(super) fn contacts(&self, r: f64, tol: Tol) -> Option<(Point2, [Point2; 2])> {
        let at = match self.intersection(r, tol) {
            Hits2::Tangent(at) => at,
            Hits2::Two(a, b) => {
                if self.first {
                    a
                } else {
                    b
                }
            }
            _ => return None,
        };
        let points = [self.loci[0].contact(at, r)?, self.loci[1].contact(at, r)?];
        for (edge, p) in self.edges.into_iter().zip(points) {
            let t = edge.curve.point_on(p, tol)?;
            if edge.forward(t) < -tol.mm() {
                return None;
            }
        }
        Some((at, points))
    }

    pub(super) fn limits(&self) -> Vec<f64> {
        let mut limits = Vec::with_capacity(9);
        let [a, b] = self.loci;
        for (edge, locus, other) in [(self.edges[0], a, b), (self.edges[1], b, a)] {
            if let Offset::Circle { circle, rate: -1.0 } = locus {
                limits.push(circle.radius);
            }
            for p in [edge.curve.at(edge.at), edge.end()] {
                if let Some(n) = locus.normal(p) {
                    limits.push(other.endpoint(p, n));
                }
            }
        }
        match [a, b] {
            [Offset::Line { line, shift }, Offset::Circle { circle, rate }]
            | [Offset::Circle { circle, rate }, Offset::Line { line, shift }] => {
                let d = line.signed_distance(circle.center);
                let delta = line.dir.vec().cross(shift);
                for sign in [-1.0, 1.0] {
                    limits.push((d - sign * circle.radius) / (delta + sign * rate));
                }
            }
            [Offset::Circle { circle: a, rate: u }, Offset::Circle { circle: b, rate: v }] => {
                let d = a.center.distance(b.center);
                limits.push((d - a.radius - b.radius) / (u + v));
                for sign in [-1.0, 1.0] {
                    limits.push((sign * d - a.radius + b.radius) / (u - v));
                }
            }
            _ => {}
        }
        limits.retain(|r| r.is_finite() && *r > 0.0);
        sort_by(&mut limits, f64::total_cmp);
        limits
    }
}
