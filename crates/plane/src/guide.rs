//! Guides: the tracking lines a snap can follow.
//!
//! A guide is an unbounded line through a point at a whole number of degrees, so its direction comes from
//! `ludwig_math::angle` and is exact at right angles and closed-form at the 15° steps. The host makes them from the
//! last point picked ([`Guide::polar`]) and from points the cursor rested on ([`Guide::ortho`]); [`crate::snap`]
//! then snaps to where guides cross each other or a curve, and along a guide. A point on a horizontal guide has the
//! guide's y exactly, and a point on a vertical one its x: tracking from a wall's end to a column's centre lands on
//! the column's x and the wall's y, to the bit.

use crate::curve::Curve;
use crate::hit::{Hit, line_hits};
use ludwig_math::angle;
use ludwig_math::curve::Line2;
use ludwig_math::intersect::{LineLine2, line_line_2d};
use ludwig_math::tol::Tol;
use ludwig_math::vec::Point2;

/// An unbounded line through `through`, at `deg` degrees counter-clockwise from +x; `deg` and `deg + 180` are the
/// same line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Guide {
    pub through: Point2,
    pub deg: i32,
}

impl Guide {
    /// The guides through `from` every `step` degrees: 90 is ortho, 15 the usual polar set. A step that does not
    /// divide 180 gives none, so the set looks the same from both sides.
    pub fn polar(from: Point2, step: u16) -> Vec<Guide> {
        let step = i32::from(step);
        if step == 0 || 180 % step != 0 {
            return Vec::new();
        }
        (0..180 / step).map(|k| Guide { through: from, deg: k * step }).collect()
    }

    /// The horizontal and vertical guides through a point the cursor rested on.
    pub fn ortho(through: Point2) -> [Guide; 2] {
        [Guide { through, deg: 0 }, Guide { through, deg: 90 }]
    }

    pub fn line(&self) -> Line2 {
        Line2 { origin: self.through, dir: angle::degree(self.deg) }
    }

    /// The point `d` along the guide from `through`.
    pub fn at(&self, d: f64) -> Point2 {
        self.square(self.line().at(d))
    }

    /// How far along the guide the foot of `p` lies.
    pub fn along(&self, p: Point2) -> f64 {
        self.line().param(p)
    }

    pub fn distance(&self, p: Point2) -> f64 {
        self.line().signed_distance(p).abs()
    }

    /// `p` with the guide's own y if it is horizontal, its x if vertical.
    fn square(&self, p: Point2) -> Point2 {
        match self.deg.rem_euclid(180) {
            0 => Point2::new(p.x, self.through.y),
            90 => Point2::new(self.through.x, p.y),
            _ => p,
        }
    }
}

/// Where two guides cross: `None` when they are parallel, or pass through the same point, where they cross at that
/// point itself.
pub fn cross(a: &Guide, b: &Guide, tol: Tol) -> Option<Point2> {
    if a.through == b.through {
        return None;
    }
    match line_line_2d(&a.line(), &b.line(), tol) {
        LineLine2::Point { at, .. } => Some(b.square(a.square(at))),
        _ => None,
    }
}

/// Where a guide crosses or touches a curve, each point with its parameter on the curve. A guide along a segment
/// meets it everywhere and gives nothing here; its ends are end snaps.
pub fn meets(g: &Guide, c: &Curve, tol: Tol) -> Vec<(f64, Point2)> {
    line_hits(&g.line(), c, tol)
        .into_iter()
        .filter_map(|h| match h {
            Hit::Cross { at, t2, .. } | Hit::Touch { at, t2, .. } => Some((t2, g.square(at))),
            Hit::Overlap { .. } => None,
        })
        .collect()
}
