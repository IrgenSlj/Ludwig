//! Circles tangent to analytic carriers.

mod three;

pub use three::{ThreeTangent, tangent_three};

use crate::curve::{Arc, Circle, Refusal, in_space};
use ludwig_math::curve::{Circle2, Line2};
use ludwig_math::intersect::{Hits2, LineLine2, circle_circle_2d, line_circle_2d, line_line_2d};
use ludwig_math::tol::{EXTENT, Tol};
use ludwig_math::vec::{Dir2, Point2, Vec2};

/// The carrier of an edge. A host that picks a trimmed edge checks its contact against the edge's span.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Support {
    Line(Line2),
    Circle(Circle),
    Arc(Arc),
}

/// The tangent circle and its points of contact, in the supplied support order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TangentCircle {
    pub circle: Circle,
    pub contacts: [Point2; 2],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TangentError {
    /// The requested radius must be finite and greater than model resolution.
    Radius,
    /// The line's origin is outside bounded model space.
    Support,
    /// Coincident offset carriers leave a family of candidate centres.
    Family,
    /// A computed contact did not meet the requested radius within tolerance.
    Unresolved,
}

#[derive(Clone, Copy)]
enum Offset {
    Parallel { line: Line2, shift: Vec2 },
    Radial { circle: Circle2, contact_radius: f64 },
}

impl Support {
    fn offsets(self, radius: f64, tol: Tol) -> [Option<Offset>; 2] {
        match self {
            Self::Line(line) => [-radius, radius].map(|d| {
                let shift = line.dir.perp() * d;
                Some(Offset::Parallel { line: Line2 { origin: line.origin + shift, dir: line.dir }, shift })
            }),
            Self::Circle(c) => radial_offsets(c.center(), c.radius(), radius, tol),
            Self::Arc(a) => radial_offsets(a.center(), a.radius(), radius, tol),
        }
    }

    fn is_valid(self) -> bool {
        match self {
            Self::Line(line) => in_space(line.origin),
            Self::Circle(_) | Self::Arc(_) => true,
        }
    }
}

fn radial_offsets(center: Point2, r: f64, radius: f64, tol: Tol) -> [Option<Offset>; 2] {
    let difference = r - radius;
    [
        Some(Offset::Radial { circle: Circle2 { center, radius: r + radius }, contact_radius: r }),
        // Equal radii with coincident centres give no isolated point of contact.
        (difference.abs() > tol.mm()).then_some(Offset::Radial {
            circle: Circle2 { center, radius: difference.abs() },
            contact_radius: r.copysign(difference),
        }),
    ]
}

impl Offset {
    fn meets(self, other: Self, tol: Tol) -> Hits2 {
        match (self, other) {
            (Self::Parallel { line: a, .. }, Self::Parallel { line: b, .. }) => match line_line_2d(&a, &b, tol) {
                LineLine2::Point { at, .. } => Hits2::Tangent(at),
                LineLine2::Parallel => Hits2::None,
                LineLine2::Coincident => Hits2::Coincident,
            },
            (Self::Parallel { line, .. }, Self::Radial { circle, .. })
            | (Self::Radial { circle, .. }, Self::Parallel { line, .. }) => line_circle_2d(&line, &circle, tol),
            (Self::Radial { circle: a, .. }, Self::Radial { circle: b, .. }) => circle_circle_2d(&a, &b, tol),
        }
    }

    fn contact(self, at: Point2) -> Option<Point2> {
        match self {
            Self::Parallel { line, shift } => Some(line.at(line.param(at)) - shift),
            Self::Radial { circle, contact_radius } => {
                Dir2::new(at - circle.center).map(|d| circle.center + d * contact_radius)
            }
        }
    }
}

/// All isolated tangent circles that fit in model space, ordered by centre coordinates.
/// A valid request with no such circle returns an empty list. Coincident offsets refuse the construction;
/// centres within the model tolerance are represented by one solution.
pub fn tangent_radius(a: Support, b: Support, radius: f64, tol: Tol) -> Result<Vec<TangentCircle>, TangentError> {
    if !radius.is_finite() || radius <= tol.mm() {
        return Err(TangentError::Radius);
    }
    if !a.is_valid() || !b.is_valid() {
        return Err(TangentError::Support);
    }
    if radius > EXTENT {
        return Ok(Vec::new());
    }
    let mut out: Vec<TangentCircle> = Vec::new();
    for a in a.offsets(radius, tol).into_iter().flatten() {
        for b in b.offsets(radius, tol).into_iter().flatten() {
            let at = match a.meets(b, tol) {
                Hits2::None => [None, None],
                Hits2::Tangent(at) => [Some(at), None],
                Hits2::Two(p, q) => [Some(p), Some(q)],
                Hits2::Coincident => return Err(TangentError::Family),
            };
            for at in at.into_iter().flatten() {
                let circle = match Circle::new(at, radius, tol) {
                    Ok(circle) => circle,
                    Err(Refusal::OutOfSpace) => continue,
                    Err(_) => return Err(TangentError::Unresolved),
                };
                let contacts =
                    [a.contact(at).ok_or(TangentError::Unresolved)?, b.contact(at).ok_or(TangentError::Unresolved)?];
                if contacts.iter().any(|&p| (p.distance(at) - radius).abs() > tol.mm()) {
                    return Err(TangentError::Unresolved);
                }
                if !out.iter().any(|s| s.circle.center().distance(at) <= tol.mm()) {
                    let i = out.iter().position(|s| {
                        let p = s.circle.center();
                        at.x.total_cmp(&p.x).then_with(|| at.y.total_cmp(&p.y)).is_lt()
                    });
                    out.insert(i.unwrap_or(out.len()), TangentCircle { circle, contacts });
                }
            }
        }
    }
    Ok(out)
}
