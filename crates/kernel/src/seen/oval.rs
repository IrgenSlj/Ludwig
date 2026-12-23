//! A circle seen at a slant: a part of an ellipse whose angle keeps pace with the circle's, so that its place and its depth
//! are both in closed form.

use super::{Bend, Depth, NEAR, Strand, flat};
use ludwig_math::curve::Arc3;
use ludwig_math::free::{Free, Way};
use ludwig_math::num::{asin, atan2, normalize_angle};
use ludwig_math::oval::{Other, Oval, cubic_meets};
use ludwig_math::transform::Transform;
use ludwig_math::vec::{Point2, Vec2, Vec3};
use std::f64::consts::PI;

/// Whether an arc is seen so nearly edge on that its ellipse is no wider than points are told apart by.
pub(super) fn thin(arc: &Arc3, eye: Vec3) -> bool {
    arc.circle.radius * arc.circle.frame.z().vec().dot(eye).abs() <= 0.1 * NEAR
}

/// The strand of an arc seen at a slant. `across` is square to its axis and to the way to the eye.
pub(super) fn strand(body: usize, faces: [usize; 2], arc: &Arc3, to: &Transform, eye: Vec3, across: Vec3) -> Strand {
    let (frame, radius) = (&arc.circle.frame, arc.circle.radius);
    let z = frame.z().vec();
    // The radius that is seen at its full length, and the one that is seen shortest.
    let long = across * (radius / across.length());
    let short = z.cross(long);
    let ends = [arc.at(0.0), arc.at(arc.sweep)];
    let start = ends[0] - frame.origin;
    let start = atan2(start.dot(short), start.dot(long));
    let [u, v] = [long, short].map(|w| to.apply_vec(w));
    let center = to.apply_point(frame.origin);
    // Seen from below it runs the other way round.
    let ccw = z.dot(eye) > 0.0;
    let way = if ccw { 1.0 } else { -1.0 };
    let ratio = Vec2::new(v.x, v.y).length() / radius;
    let ellipse = Way::Ellipse { center: flat(center), long: Vec2::new(u.x, u.y), ratio, ccw };
    let ends = ends.map(|p| flat(to.apply_point(p)));
    let oval = Free::stored(ends[0], ellipse, ends[1], way * start, way * arc.sweep);
    let depth = Depth::Swing { centre: center.z, rise: way * v.z };
    Strand { body, faces, ends, bend: Some(Bend::Oval(oval)), depth, cut: false }
}

/// Where on it the depth `centre + rise · sin(angle)` is zero.
pub(super) fn level(oval: &Free, centre: f64, rise: f64) -> Vec<f64> {
    if centre.abs() >= rise.abs() {
        return vec![];
    }
    let up = asin(-centre / rise);
    let share = |angle: f64| normalize_angle((angle - oval.from()) * oval.sweep().signum()) / oval.sweep().abs();
    vec![share(up), share(PI - up)]
}

impl Bend {
    /// All of the circle or the ellipse it is a part of.
    pub(super) fn whole(&self) -> Option<Oval> {
        match self {
            Bend::Round { circle, .. } => {
                Some(Oval { center: circle.center, long: Vec2::new(circle.radius, 0.0), ratio: 1.0 })
            }
            Bend::Oval(oval) => match oval.way() {
                Way::Ellipse { center, long, ratio, .. } => Some(Oval { center, long, ratio }),
                Way::Cubic { .. } => None,
            },
        }
    }
}

impl Strand {
    /// Where a cubic may meet another.
    pub(super) fn cubic(&self, other: &Other) -> Vec<Point2> {
        match &self.bend {
            Some(Bend::Oval(free)) => match free.way() {
                Way::Cubic { a, b } => cubic_meets(&[free.start(), a, b, free.end()], other),
                Way::Ellipse { .. } => vec![],
            },
            _ => vec![],
        }
    }
}
