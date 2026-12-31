//! Where a turned face turns away from the eye, and where a line of sight meets it: along its axis or square to it.

use super::{BESIDE, Flat, NEAR, SMOOTH, Strand, round, stretches, tilted};
use crate::body::Body;
use crate::check::{Way, meets};
use crate::draft::{Meridian, Surface, Turned};
use crate::surface::{SLANT, corners, covers};
use crate::turned::{RADIAN, half, spoke};
use ludwig_math::curve::{Arc3, Circle2, Line2, Plane};
use ludwig_math::intersect::{Hits2, line_circle_2d};
use ludwig_math::num::{acos, atan2, cos, normalize_angle, sin};
use ludwig_math::sorted::sort_by;
use ludwig_math::tol::Tol;
use ludwig_math::transform::{Frame, Transform};
use ludwig_math::vec::{Dir2, Dir3, Point2, Point3, Vec2, Vec3};
use std::f64::consts::{PI, TAU};

/// The lines along which a face turns away from the eye. `None` for a ring seen at a slant, which is for `rising.rs`.
pub(super) fn outline(face: usize, t: &Turned, flats: &[Flat], to: &Transform, eye: Vec3) -> Option<Vec<Strand>> {
    let z = t.axis.z();
    if let Some(l) = t.side() {
        return Some(sides(face, t, l, flats, to, eye));
    }
    let along = z.vec().cross(eye).length() <= SLANT;
    if !along && z.vec().dot(eye).abs() > SLANT {
        return tilted::outline(face, t, flats, to, eye);
    }
    let (low, high) = corners(&flats[0]);
    let mut all = vec![];
    // Circles: the widest and the narrowest seen along the axis, the highest and the lowest seen from a side.
    if let Meridian::Arc { circle, .. } = &t.meridian {
        for side in [1.0, -1.0] {
            let d = if along { Vec2::new(side, 0.0) } else { Vec2::new(0.0, side) };
            let q = circle.center + d * circle.radius;
            let s = t.meridian.place(q, 0.5 * (low.y + high.y));
            if s <= low.y || s >= high.y || q.x <= NEAR {
                continue;
            }
            let ends = [low.x, high.x].map(|x| t.at(x / RADIAN, s));
            let arc = Arc3::between(t.axis.origin + z * q.y, z, ends[0], ends[1])?;
            all.extend(round([face; 2], &arc, to, eye));
        }
    }
    if along {
        return Some(all);
    }
    // Meridians: the two a quarter turn from the way to the eye.
    let turn = atan2(eye.dot(t.axis.y().vec()), eye.dot(t.axis.x().vec())) + 0.5 * PI;
    for angle in [turn, turn + PI] {
        // The first turn in which it lies on the face, if it does.
        let angle = low.x / RADIAN + normalize_angle(angle - low.x / RADIAN);
        if angle * RADIAN > high.x {
            continue;
        }
        let ends = [low.y, high.y].map(|s| t.at(angle, s));
        let Meridian::Arc { circle, ccw } = &t.meridian else { continue };
        let out = spoke(&t.axis, angle);
        let up = Dir3::new(out.cross(z.vec()))?;
        let center = t.axis.origin + out * circle.center.x + z * circle.center.y;
        let arc = Arc3::between(center, if *ccw { up } else { -up }, ends[0], ends[1])?;
        all.extend(round([face; 2], &arc, to, eye));
    }
    Some(all)
}

/// The straight lines along which a cone's face of any outline turns away from the eye: where it looks square to it.
fn sides(face: usize, t: &Turned, l: &Line2, flats: &[Flat], to: &Transform, eye: Vec3) -> Vec<Strand> {
    let n = t.meridian.front(l.origin);
    let way = Vec2::new(eye.dot(t.axis.x().vec()), eye.dot(t.axis.y().vec()));
    let (level, up) = (way.length() * n.x.abs(), -eye.dot(t.axis.z().vec()) * n.y * n.x.signum());
    // Seen from within its own slope it turns away nowhere.
    if level <= SLANT || up.abs() >= level {
        return vec![];
    }
    let (low, high) = corners(&flats[0]);
    let (first, turn) = (low.x / RADIAN, atan2(way.y, way.x));
    let aside = acos(up / level);
    let lines = [aside, -aside].into_iter().flat_map(|a| {
        let x = (first + normalize_angle(turn + a - first)) * RADIAN;
        let within = if x <= high.x { stretches(flats, x) } else { vec![] };
        within.into_iter().map(move |ends| ends.map(|s| t.at(x / RADIAN, s)))
    });
    lines.map(|ends| Strand::line([face; 2], ends.map(|p| to.apply_point(p)))).collect()
}

/// The circle along which a ball turns away from the eye, where a face of any outline has it.
pub(super) fn horizon(body: &Body, face: usize, t: &Turned, flats: &[Flat], to: &Transform, eye: Vec3) -> Vec<Strand> {
    let f = &body.faces[face];
    let (Some((middle, radius)), Some(axis)) = (t.ball(), Dir3::new(eye)) else { return vec![] };
    let round = Frame::new(middle, axis, None);
    let plane = Surface::Plane(Plane::new(middle, axis));
    let mut stops = vec![];
    for c in f.loops.iter().cloned().flatten() {
        // An edge along the horizon is a line of its own.
        let Way::At(places) = meets(&body.course(c), &plane, NEAR) else { continue };
        stops.extend(places.into_iter().map(|p| {
            let q = round.to_uv(p);
            atan2(q.y, q.x)
        }));
    }
    if stops.is_empty() {
        stops.extend([0.0, PI]);
    }
    sort_by(&mut stops, f64::total_cmp);
    let at = |angle: f64| round.to_world(Point3::new(radius * cos(angle), radius * sin(angle), 0.0));
    let next = stops.iter().skip(1).copied().chain([stops[0] + TAU]);
    let arcs = stops.iter().zip(next).filter(|(a, b)| (b - *a) * radius > BESIDE);
    let arcs = arcs.map(|(a, b)| {
        // Of a whole turn each half by itself.
        let parts = if b - a > PI + 1e-6 { 2 } else { 1 };
        let step = (b - a) / f64::from(parts);
        let part = |k: i32| Arc3::between(middle, axis, at(a + step * f64::from(k)), at(a + step * f64::from(k + 1)));
        (0..parts).filter_map(part).collect::<Vec<_>>()
    });
    let there = |arc: &Arc3| covers(&f.surface, flats, arc.middle());
    arcs.flatten().filter(there).flat_map(|arc| super::round([face; 2], &arc, to, eye)).collect()
}

impl Turned {
    /// How far along a line of sight from `q` it meets the surface, but for where that is only `p`, beside `q`, again: where
    /// `p` lies on the surface, and the surface goes on from there.
    pub(super) fn sights(&self, p: Point3, q: Point3, eye: Vec3) -> Vec<f64> {
        let z = self.axis.z().vec();
        let mut found = vec![];
        let from = half(&self.axis, q).0;
        let across = eye - z * z.dot(eye);
        if across.length() > SLANT && z.dot(eye).abs() > SLANT {
            return self.tilted_sights(p, q, eye);
        }
        if across.length() <= SLANT {
            // Up or down at one distance from the axis.
            let line = Line2 { origin: from, dir: Dir2::Y };
            let heights: Vec<f64> = match &self.meridian {
                Meridian::Line(l) if l.dir.x().abs() > SMOOTH => {
                    vec![l.origin.y + (from.x - l.origin.x) * l.dir.y() / l.dir.x()]
                }
                Meridian::Line(_) => vec![],
                Meridian::Arc { circle, .. } => hits(&line, circle).into_iter().map(|q| q.y).collect(),
            };
            found.extend(heights.into_iter().map(|h| (h - from.y) * z.dot(eye)));
        } else {
            let (o, way) = (self.axis.to_uv(q), Vec2::new(self.axis.x().vec().dot(eye), self.axis.y().vec().dot(eye)));
            let Some(way) = Dir2::new(way) else { return vec![] };
            for radius in self.meridian.level(from.y, Tol::RESOLUTION).into_iter().filter(|r| *r > 0.0) {
                let circle = Circle2 { center: Point2::ORIGIN, radius };
                found.extend(hits(&Line2 { origin: o, dir: way }, &circle).into_iter().map(|h| (h - o).dot(way.vec())));
            }
        }
        if self.off(p) > NEAR {
            return found;
        }
        // Half a thickness and half a width of the surface over which it can bend back beside a line.
        let own = half(&self.axis, p).0;
        let (thick, wide) = match &self.meridian {
            Meridian::Line(_) => (f64::INFINITY, own.x),
            Meridian::Arc { circle, .. } => (3.0 * (2.0 * circle.radius * BESIDE).sqrt(), own.x),
        };
        let (s, wide) = (self.meridian.place(own, 0.0), 3.0 * (2.0 * wide * BESIDE).sqrt());
        let toward = |p: Point3| (p - self.axis.origin).dot(across);
        let here = toward(p);
        found.retain(|t| {
            let x = q + eye * *t;
            let near = (self.meridian.place(half(&self.axis, x).0, s) - s).abs() <= thick;
            let same = here.abs() <= wide || (toward(x) > 0.0) == (here > 0.0);
            !(near && same)
        });
        found
    }
}

fn hits(l: &Line2, c: &Circle2) -> Vec<Point2> {
    match line_circle_2d(l, c, Tol::RESOLUTION) {
        Hits2::Tangent(p) => vec![p],
        Hits2::Two(p, q) => vec![p, q],
        _ => vec![],
    }
}
