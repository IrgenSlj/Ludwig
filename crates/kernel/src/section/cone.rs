//! A cone cut at a slant. A straight line up its side meets the plane once at most, so the cut passes every angle round the
//! axis once and the places where it meets the edges stand in order of that angle. At an angle it is
//! `gain / (rate + lean · cos)` far out from the axis. That is an ellipse, or else a curve open to one side, which is kept
//! as cubics: exact for a parabola and within the resolution for a hyperbola.

use super::slant::{between, pairs};
use super::turned::{Pieces, strung};
use super::{Cut, CutArc, Hit, Unclear};
use crate::body::Course;
use crate::draft::Turned;
use crate::surface::{Chart, parallel};
use crate::turned::{RADIAN, spoke};
use ludwig_math::curve::{Arc3, Line2};
use ludwig_math::num::{atan2, cos, sin};
use ludwig_math::sorted::sort_by;
use ludwig_math::tol::RESOLUTION;
use ludwig_math::transform::Frame;
use ludwig_math::vec::{Point3, Vec2};

/// Two places whose angles differ by less, radians, are told apart by how far along the cut they lie.
const ALIKE: f64 = 1e-7;
/// The cubic through a conic's ends and middle lies off it by less than this share of the height of their triangle, times
/// the square of how far the conic's weight is from a parabola's 1.
const STRAYS: f64 = 5e-3;

/// The curve in which a plane cuts a cone.
struct Conic<'a> {
    axis: &'a Frame,
    /// How far out the cone is at the origin of its axis, and how much farther for every mm up.
    foot: f64,
    grows: f64,
    /// The plane's normal: the angle at which it looks out from the axis, how much of it does and how much looks up.
    out: f64,
    side: f64,
    rate: f64,
    /// How high the axis' origin lies over the plane.
    off: f64,
}

/// One place on the curve, with its angle.
type Place = (Point3, f64);

impl Conic<'_> {
    fn gain(&self) -> f64 {
        self.rate * self.foot - self.grows * self.off
    }

    /// How fast a line up the cone's side rises over the plane, at an angle. `wide` is 1, or more for one outside the cone.
    fn climbs(&self, angle: f64, wide: f64) -> f64 {
        self.rate + self.grows * self.side * wide * cos(angle - self.out)
    }

    /// Where such a line meets the plane.
    fn at(&self, angle: f64, wide: f64) -> Point3 {
        let radius = self.gain() / self.climbs(angle, wide);
        // Its height by the cone or by the plane, whichever is told better.
        let up = if self.grows.abs() >= self.rate.abs() {
            (radius - self.foot) / self.grows
        } else {
            -(self.off + self.side * radius * wide * cos(angle - self.out)) / self.rate
        };
        self.axis.origin + spoke(self.axis, angle) * (radius * wide) + self.axis.z() * up
    }

    /// Adds the cubics from `a` to `b`: the two control points of each, and its end.
    fn bent(&self, a: Place, b: Place, halvings: u32, out: &mut Vec<([Point3; 2], Point3)>) {
        let half = 0.5 * (b.1 - a.1);
        let [p, q] = [a.1, b.1].map(|angle| self.climbs(angle, 1.0).abs().sqrt());
        if cos(half) > 0.5 {
            // The tangents at both ends meet on the line up through the corner of the circle's own.
            let (angle, wide) = (a.1 + half, 1.0 / cos(half));
            let weight = self.climbs(angle, wide) * self.gain().signum() / (wide * p * q);
            let corner = self.at(angle, wide);
            let strays = STRAYS * corner.distance(a.0.lerp(b.0, 0.5)) * (weight - 1.0) * (weight - 1.0);
            if weight > 0.5 && (weight < 2.0 && strays <= RESOLUTION || halvings == 0) {
                let share = 4.0 / 3.0 * weight / (1.0 + weight);
                out.push(([a, b].map(|end| end.0.lerp(corner, share)), b.0));
                return;
            }
        }
        // The middle by the curve's own measure.
        let angle = a.1 + 2.0 * atan2(p * sin(half), q + p * cos(half));
        let middle = (self.at(angle, 1.0), angle);
        let left = halvings.saturating_sub(1);
        self.bent(a, middle, left, out);
        self.bent(middle, b, left, out);
    }
}

impl Cut<'_> {
    /// The pieces the plane cuts from a cone's face, whose meridian is `l`.
    pub(super) fn cone(
        &self,
        t: &Turned,
        l: &Line2,
        face: usize,
        hits: Vec<(usize, Hit)>,
        fresh: &mut usize,
    ) -> Result<Pieces, Unclear> {
        let (axis, z, n) = (&t.axis, t.axis.z().vec(), self.plane.normal().vec());
        let [i, j] = [n.dot(axis.x().vec()), n.dot(axis.y().vec())];
        let grows = l.dir.vec().x / l.dir.vec().y;
        // Up along the axis the solid lies on the left of the meridian, so outside the cone when that comes down.
        let turns = l.dir.vec().y.signum();
        let conic = Conic {
            axis,
            foot: l.origin.x - l.origin.y * grows,
            grows,
            out: atan2(j, i),
            side: Vec2::new(i, j).length(),
            rate: z.dot(n),
            off: self.plane.signed_distance(axis.origin),
        };
        // Through the tip it runs in two straight lines, or not at all. The tip then counts as below.
        let tip = axis.origin - z * (conic.foot / grows);
        let through = conic.gain().abs() <= RESOLUTION * grows.abs();
        let way = turns * if through { grows } else { conic.gain() }.signum();

        let f = &self.body.faces[face];
        let flat = self.body.flat(f);
        let chart = Chart::new(&f.surface, &flat[0]);
        // Which way the cut goes at an angle: with the plane's normal towards the eye the solid lies on the left.
        let along = |angle: f64| n.cross((spoke(axis, angle) - z * grows) * turns);
        let mut hits: Vec<(f64, Hit)> = hits
            .into_iter()
            .map(|(c, h)| {
                // The tip has no angle, but the straight edge that goes there has one.
                let at = match self.body.course(c) {
                    Course::Straight([a, b]) if chart.tip(h.at, h.tol) => {
                        if chart.tip(a, h.tol) {
                            b
                        } else {
                            a
                        }
                    }
                    _ => h.at,
                };
                (chart.flat(at).x / RADIAN, h)
            })
            .collect();
        sort_by(&mut hits, |a, b| (a.0 * way).total_cmp(&(b.0 * way)));
        for alike in hits.chunk_by_mut(|a, b| (b.0 - a.0).abs() <= ALIKE) {
            let (from, along) = (alike[0].1.at, along(alike[0].0));
            let far = |h: &Hit| [(h.at - from).dot(along), h.gone(n, along)];
            sort_by(alike, |(_, a), (_, b)| {
                let (a, b) = (far(a), far(b));
                a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1]))
            });
        }

        let mut out = vec![];
        let level = parallel(self.plane.normal(), axis.z());
        let whole = if level || through { None } else { self.oval(axis, conic.foot, grows, turns) };
        for [(a, from), (b, to)] in pairs(&hits, 0, |h| h.1.leaves).ok_or(Unclear::Corners { face })? {
            if from.at == to.at {
                out.push(([from, to], None));
                continue;
            }
            if level {
                let at = axis.origin + z * axis.to_local(from.at).z;
                let way = if turns > 0.0 { self.plane.normal() } else { -self.plane.normal() };
                out.push(([from, to], Arc3::between(at, way, from.at, to.at).map(CutArc::Round)));
                continue;
            }
            if let Some(whole) = &whole {
                out.push(([from, to], Some(between(whole, &from, &to))));
                continue;
            }
            let mut ends = vec![];
            if through {
                let side = |angle: f64| sin(angle - conic.out) > 0.0;
                let at_tip = [from, to].iter().any(|h| h.at.distance(tip) <= h.tol);
                ends.extend((!at_tip && side(a) != side(b)).then_some((None, tip)));
                ends.push((None, to.at));
            } else {
                let mut all = vec![];
                conic.bent((from.at, a), (to.at, b), 24, &mut all);
                ends.extend(all.into_iter().map(|(by, end)| (Some(CutArc::Bent(by)), end)));
            }
            strung([from, to], ends, fresh, &mut out);
        }
        Ok(out)
    }
}
