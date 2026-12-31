//! A cone or a ball seen at a slant. Where they turn away from the eye is two straight lines of the one (`turned.rs`) and a great
//! circle of the other, and a line of sight meets either in two places at the most. A ring's outline is of the fourth degree
//! there, and is refused.

use super::{NEAR, Strand, round};
use crate::cone::Sight;
use crate::draft::{Meridian, Surface, Turned};
use crate::surface::{Flat, SLANT, corners, covers};
use crate::turned::{RADIAN, spoke};
use ludwig_math::curve::Arc3;
use ludwig_math::num::{acos, atan2, cos, normalize_angle, sin};
use ludwig_math::sorted::sort_by;
use ludwig_math::tol::RESOLUTION;
use ludwig_math::transform::Transform;
use ludwig_math::vec::{Dir3, Point3, Vec3};
use std::f64::consts::{PI, TAU};

impl Turned {
    /// The centre and the radius of a ball, or of a ring so narrow that it looks like one.
    fn as_ball(&self) -> Option<(Point3, f64)> {
        match &self.meridian {
            Meridian::Arc { circle, .. } if circle.center.x.abs() <= RESOLUTION => {
                Some((self.axis.origin + self.axis.z() * circle.center.y, circle.radius))
            }
            _ => None,
        }
    }

    fn sight(&self, p: Point3, eye: Vec3) -> Option<Sight> {
        if let Some((center, radius)) = self.as_ball() {
            let d = p - center;
            return Some(Sight { a: 1.0, b: d.dot(eye), c: (d.length() - radius) * (d.length() + radius) });
        }
        self.side().map(|l| self.sight_of(l, p, eye))
    }

    /// Whether a point of the equation is one of the surface: a cone's has a second one beyond the tip.
    fn holds(&self, p: Point3) -> bool {
        let Meridian::Line(l) = &self.meridian else { return true };
        let (out, up) = self.past_tip(l, p);
        (out.length() * self.meridian.front(l.origin).x.signum() + up).abs() <= out.length()
    }

    /// Whether its outline from this eye has to be followed: a ring's at a slant to its axis.
    pub(super) fn follows(&self, eye: Vec3) -> bool {
        let z = self.axis.z().vec();
        let ring = matches!(self.meridian, Meridian::Arc { .. }) && self.as_ball().is_none();
        ring && z.cross(eye).length() > SLANT && z.dot(eye).abs() > SLANT
    }

    /// As [`Turned::sights`], at a slant to the axis.
    pub(super) fn tilted_sights(&self, p: Point3, q: Point3, eye: Vec3) -> Vec<f64> {
        let on = self.off(p) <= NEAR;
        let places = |p: Point3, on: bool| self.sight(p, eye).and_then(|s| s.places(on));
        let (Some(here), Some(beside)) = (places(p, on), places(q, false)) else { return vec![] };
        // On the surface itself the nearer of the two is the point one looks from.
        let own = usize::from(here[1].abs() < here[0].abs());
        let found = beside.into_iter().enumerate().filter(|(i, t)| !(on && *i == own) && t.is_finite());
        found.map(|(_, t)| t).filter(|t| self.holds(q + eye * *t)).collect()
    }
}

/// The lines along which a face turns away from an eye that looks at a slant to its axis. `None` for a ring; a cone's are told before.
pub(super) fn outline(face: usize, t: &Turned, flats: &[Flat], to: &Transform, eye: Vec3) -> Option<Vec<Strand>> {
    let (low, high) = corners(&flats[0]);
    let z = t.axis.z().vec();
    let (center, radius) = t.as_ball()?;
    let u = z.cross(eye);
    let u = u * (1.0 / u.length());
    let v = eye.cross(u);
    let at = |a: f64| center + (u * cos(a) + v * sin(a)) * radius;
    // Where it goes over the lines the face ends at: two circles round the axis and two meridians.
    let mut cuts = vec![0.0];
    for s in [low.y, high.y] {
        let height = (t.at(0.0, s) - center).dot(z) / (radius * v.dot(z));
        if height.abs() < 1.0 {
            cuts.extend([0.5 * PI - acos(height), 0.5 * PI + acos(height)].map(normalize_angle));
        }
    }
    for x in [low.x, high.x] {
        let across = z.cross(spoke(&t.axis, x / RADIAN));
        let a = atan2(-u.dot(across), v.dot(across));
        cuts.extend([a, a + PI].map(normalize_angle));
    }
    sort_by(&mut cuts, f64::total_cmp);
    cuts.push(TAU + cuts[0]);
    let mut parts: Vec<[f64; 2]> = vec![];
    for w in
        cuts.windows(2).filter(|w| w[1] - w[0] > 1e-12 && covers(&Surface::Turned(*t), flats, at(0.5 * (w[0] + w[1]))))
    {
        match parts.last_mut() {
            Some(last) if w[0] - last[1] <= 1e-12 => last[1] = w[1],
            _ => parts.push([w[0], w[1]]),
        }
    }
    // One that goes on over the start is one.
    if parts.len() > 1 && parts[0][0] <= 1e-12 && parts[parts.len() - 1][1] >= TAU - 1e-12 {
        let first = parts.remove(0);
        parts.last_mut()?[1] = TAU + first[1];
    }
    let axis = Dir3::new(eye)?;
    let lines = parts.into_iter().filter_map(|[a, b]| Arc3::between(center, axis, at(a), at(b)));
    Some(lines.flat_map(|arc| round([face; 2], &arc, to, eye)).collect())
}
