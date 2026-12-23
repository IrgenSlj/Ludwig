//! A cylinder cut at a slant. The cut is a part of an ellipse whose angle is the angle round the axis, so on the face
//! unrolled it only ever runs forward, and the places where it meets the edges stand in order of that angle.

use super::{Cut, CutArc, Hit, Unclear, sorted};
use crate::draft::Cylinder;
use crate::surface::Chart;
use ludwig_math::area::arc_sweep;
use ludwig_math::num::atan2;
use ludwig_math::oval::OvalArc;
use ludwig_math::tol::{EXTENT, RESOLUTION};
use ludwig_math::vec::{Point2, Vec2, Vec3};

/// An ellipse this much longer than wide is no longer told from two straight lines by corners that lie a resolution off.
const STEEP: f64 = 1e4;

impl Cut<'_> {
    /// The cuts of the face's edges in order, and the whole ellipse the plane cuts from the cylinder.
    pub(super) fn slanting(
        &self,
        c: &Cylinder,
        face: usize,
        hits: Vec<(usize, Hit)>,
    ) -> Result<(Vec<Hit>, OvalArc), Unclear> {
        let (z, n) = (c.axis.z().vec(), self.plane.normal().vec());
        let rate = z.dot(n);
        let [x, y] = [c.axis.x().vec(), c.axis.y().vec()];
        let (i, j) = (n.dot(x), n.dot(y));
        if i == 0.0 && j == 0.0 {
            return Err(Unclear::Corners { face });
        }
        // The way out in which the cut goes farthest along the axis.
        let out = (x * i + y * j) * (1.0 / Vec2::new(i, j).length());
        let lean = n.dot(out);
        let center = c.axis.origin - z * (self.plane.signed_distance(c.axis.origin) / rate);
        let long = (out - z * (lean / rate)) * c.radius;
        if long.length() > STEEP * c.radius || (center + long).to_vec().length() > EXTENT {
            return Err(Unclear::Steep { face });
        }
        // With the plane's normal towards the eye the solid lies on the left, and in a hollow it lies outside.
        let way = if c.hollow { -rate.signum() } else { rate.signum() };
        let short = z.cross(out) * (way * c.radius);
        let f = &self.body.faces[face];
        let flat = self.body.flat(f);
        let chart = Chart::new(&f.surface, &flat[0]);
        let key = |(_, h): (usize, Hit)| {
            let around = z.cross(h.at - c.axis.origin) * (way / c.radius);
            ([chart.flat(h.at).x * rate.signum(), h.gone(n, around)], h)
        };
        let whole = OvalArc { center, long, short, from: 0.0, sweep: 0.0 };
        Ok((sorted(hits.into_iter().map(key).collect()), whole))
    }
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
    /// How far the edge has gone `along` when it is a resolution above the plane. Slopes alone cannot tell two arcs that both
    /// start out along the cut.
    pub(super) fn gone(&self, n: Vec3, along: Vec3) -> f64 {
        let bend = self.bend.unwrap_or(Vec3::ZERO);
        let (rise, curve) = (self.up.dot(n), 0.5 * bend.dot(n));
        let gone = 2.0 * RESOLUTION / (rise + (rise * rise + 4.0 * curve * RESOLUTION).max(0.0).sqrt());
        (self.up + bend * (0.5 * gone)).dot(along) * gone
    }
}
