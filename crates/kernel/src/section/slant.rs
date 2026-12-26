//! A cylinder or a ball cut at a slant; `cone.rs` has the cone. On a cylinder the cut is a part of an ellipse whose angle is
//! the angle round the axis, so on the face unrolled it only ever runs forward, and the places where it meets the edges
//! stand in order of that angle. A ball's is a circle, which may close within the face.

use super::turned::Pieces;
use super::{Cut, CutArc, Hit, Unclear, sorted};
use crate::draft::{Cylinder, Meridian, Turned};
use crate::oval::STEEP;
use crate::surface::{Chart, covers};
use ludwig_math::area::arc_sweep;
use ludwig_math::curve::Arc3;
use ludwig_math::num::{atan2, cos, sin};
use ludwig_math::oval::OvalArc;
use ludwig_math::sorted::sort_by;
use ludwig_math::tol::{EXTENT, RESOLUTION};
use ludwig_math::transform::Frame;
use ludwig_math::vec::{Point2, Point3, Vec2, Vec3};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

impl Cut<'_> {
    /// The cuts of a cylinder's edges in order, and the whole ellipse the plane cuts from it.
    pub(super) fn slanting(
        &self,
        c: &Cylinder,
        face: usize,
        hits: Vec<(usize, Hit)>,
    ) -> Result<(Vec<Hit>, OvalArc), Unclear> {
        let turns = if c.hollow { -1.0 } else { 1.0 };
        let whole = self.oval(&c.axis, c.radius, 0.0, turns).ok_or(Unclear::Steep { face })?;
        let (z, n) = (c.axis.z().vec(), self.plane.normal().vec());
        // With the plane's normal towards the eye the solid lies on the left, and in a hollow it lies outside.
        let rises = z.dot(n).signum();
        let f = &self.body.faces[face];
        let flat = self.body.flat(f);
        let chart = Chart::new(&f.surface, &flat[0]);
        let key = |(_, h): (usize, Hit)| {
            let around = z.cross(h.at - c.axis.origin) * (turns * rises / c.radius);
            ([chart.flat(h.at).x * rises, h.gone(n, around)], h)
        };
        Ok((sorted(hits.into_iter().map(key).collect()), whole))
    }

    /// The ellipse in which the plane cuts what goes round an axis, `radius` out at its origin and `grows` more for every
    /// mm along it: a cylinder or a cone. `None` when it is open to one side, or too long to keep. `turns` is 1 where the
    /// solid lies inside and -1 where it lies outside.
    pub(super) fn oval(&self, axis: &Frame, radius: f64, grows: f64, turns: f64) -> Option<OvalArc> {
        let (z, n) = (axis.z().vec(), self.plane.normal().vec());
        let rate = z.dot(n);
        let [i, j] = [n.dot(axis.x().vec()), n.dot(axis.y().vec())];
        let lean = Vec2::new(i, j).length();
        // The way out in which the cut goes farthest along the axis, and how far for every mm out.
        let out = (axis.x() * i + axis.y() * j) * (1.0 / lean);
        let along = out - z * (lean / rate);
        // Where the plane meets the axis it is this far out. At an angle from `out` it is `radius / (1 + e · cos)`.
        let up = -self.plane.signed_distance(axis.origin) / rate;
        let (radius, e) = (radius + grows * up, grows * lean / rate);
        let open = 1.0 - e * e;
        if !(radius > 0.0 && open > 0.0) {
            return None;
        }
        let center = axis.origin + z * up - along * (radius * e / open);
        let long = along * (radius / open);
        let short = z.cross(out) * (radius / open.sqrt() * turns * rate.signum());
        let fits = long.length() <= STEEP * short.length() && (center + long).to_vec().length() <= EXTENT;
        fits.then_some(OvalArc { center, long, short, from: 0.0, sweep: 0.0 })
    }

    /// The pieces a slanting plane cuts from a turned face. A ball is cut in a circle, a cone in what `cone.rs` says.
    pub(super) fn slanted(
        &self,
        t: &Turned,
        face: usize,
        hits: Vec<(usize, Hit)>,
        fresh: &mut usize,
    ) -> Result<Pieces, Unclear> {
        match &t.meridian {
            Meridian::Line(l) => self.cone(t, l, face, hits, fresh),
            Meridian::Arc { circle, ccw } if circle.center.x == 0.0 => {
                self.ball(face, (t.axis.origin + t.axis.z() * circle.center.y, circle.radius, *ccw), hits, fresh)
            }
            Meridian::Arc { .. } => unreachable!("a ring is for `rising.rs`"),
        }
    }

    /// On a ball the cut may close within the face, so its places are taken in order from where it has the longest way
    /// without one. The ball goes by its middle, its radius and whether the solid lies inside.
    fn ball(
        &self,
        face: usize,
        (middle, wide, inside): (Point3, f64, bool),
        hits: Vec<(usize, Hit)>,
        fresh: &mut usize,
    ) -> Result<Pieces, Unclear> {
        let n = self.plane.normal();
        let off = self.plane.signed_distance(middle);
        let radius = ((wide - off) * (wide + off)).max(0.0).sqrt();
        let axis = if inside { n } else { -n };
        let round = Frame::new(middle - n * off, axis, None);
        let mut made =
            |angle: f64| Hit::within(round.to_world(Point3::new(radius * cos(angle), radius * sin(angle), 0.0)), fresh);
        let arc = |a: &Hit, b: &Hit| Arc3::between(round.origin, axis, a.at, b.at).map(CutArc::Round);
        if hits.is_empty() {
            let f = &self.body.faces[face];
            let flat = self.body.flat(f);
            // It crosses no edge, but may touch one: two of three places tell on which side it lies.
            let ends = [0.0, FRAC_PI_2, PI].map(&mut made);
            let within = ends.iter().filter(|h| covers(&f.surface, &flat, h.at)).count();
            let [a, _, b] = ends;
            let whole = within > 1 && radius > RESOLUTION;
            return Ok(if whole { vec![([a, b], arc(&a, &b)), ([b, a], arc(&b, &a))] } else { vec![] });
        }
        let angle = |h: &Hit| {
            let q = round.to_uv(h.at);
            atan2(q.y, q.x)
        };
        let mut all: Vec<(f64, Hit)> = hits.into_iter().map(|(_, h)| (angle(&h), h)).collect();
        sort_by(&mut all, |a, b| a.0.total_cmp(&b.0));
        let gap = |i: usize| if i == 0 { all[0].0 + TAU - all[all.len() - 1].0 } else { all[i].0 - all[i - 1].0 };
        let from = (1..all.len()).fold(0, |best, i| if gap(i) > gap(best) { i } else { best });
        let first = all[from].0;
        let key = |(a, h): (f64, Hit)| {
            let around = axis.vec().cross(h.at - round.origin) * (1.0 / radius.max(RESOLUTION));
            ([if a < first { a + TAU } else { a }, h.gone(n.vec(), around)], h)
        };
        let hits = sorted(all.into_iter().map(key).collect());
        // Where the face lies in that longest way, the last piece runs through it.
        let turned = usize::from(hits[0].leaves);
        let mut out = vec![];
        let found = pairs(&hits, turned, |h| h.leaves).ok_or(Unclear::Corners { face })?;
        let last = found.len() - 1;
        for (i, [a, b]) in found.into_iter().enumerate() {
            if turned == 1 && i == last && a.at == b.at {
                let m = made(angle(&a) + PI);
                out.extend([([a, m], arc(&a, &m)), ([m, b], arc(&m, &b))]);
            } else {
                out.push(([a, b], arc(&a, &b)));
            }
        }
        Ok(out)
    }
}

/// Every place where the cut comes into a face with the one after it, where it leaves, from the first or the second place
/// on, round to the start. `None` when they do not take turns.
pub(super) fn pairs<T: Copy>(hits: &[T], from: usize, leaves: impl Fn(&T) -> bool) -> Option<Vec<[T; 2]>> {
    let at = |i: usize| hits[(from + i) % hits.len()];
    let all: Vec<_> = (0..hits.len() / 2).map(|k| [at(2 * k), at(2 * k + 1)]).collect();
    (hits.len().is_multiple_of(2) && all.iter().all(|[a, b]| !leaves(a) && leaves(b))).then_some(all)
}

/// The part of an ellipse between two points of it.
pub(super) fn between(whole: &OvalArc, from: &Hit, to: &Hit) -> CutArc {
    let place = |h: &Hit| {
        let d = h.at - whole.center;
        let share = |w: Vec3| d.dot(w) / w.length_squared();
        Point2::new(share(whole.long), share(whole.short))
    };
    let (p, q) = (place(from), place(to));
    CutArc::Oval(OvalArc { from: atan2(p.y, p.x), sweep: arc_sweep(p, q, Point2::ORIGIN, true), ..*whole })
}

impl Hit {
    /// A place of the cut within a face, on none of its edges.
    pub(super) fn within(at: Point3, fresh: &mut usize) -> Hit {
        *fresh += 1;
        Hit { place: *fresh - 1, at, up: Vec3::ZERO, bend: None, leaves: true, tol: 0.0 }
    }

    /// How far the edge has gone `along` when it is a resolution above the plane. Slopes alone cannot tell two arcs that both
    /// start out along the cut.
    pub(super) fn gone(&self, n: Vec3, along: Vec3) -> f64 {
        let bend = self.bend.unwrap_or(Vec3::ZERO);
        let (rise, curve) = (self.up.dot(n), 0.5 * bend.dot(n));
        let gone = 2.0 * RESOLUTION / (rise + (rise * rise + 4.0 * curve * RESOLUTION).max(0.0).sqrt());
        (self.up + bend * (0.5 * gone)).dot(along) * gone
    }
}
