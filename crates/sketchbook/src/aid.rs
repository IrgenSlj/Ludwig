//! Aids: constraints that sit between the recognizer and the active tool.
//!
//! An aid moves a contact's point before the tool sees it: the angle snap on Shift. Laid instruments hold a stroke
//! to their edges through [`crate::instrument`], which the pad consults first. Aids form a chain ([`Aids`]), applied in order, each seeing the previous one's result.
//! They work in sheet units and never touch the book, so a tool cannot tell a held hand from a guided one except
//! by the points it receives.

use crate::gesture::Mods;
use crate::{Dir2, Point2};
use ludwig_math::angle;

/// What an aid knows about the contact it constrains.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AidCx {
    /// Where the contact began, in sheet units; `None` while hovering.
    pub origin: Option<Point2>,
    pub mods: Mods,
    /// Sheet units per screen px, for tolerances given in px.
    pub units_per_px: f64,
}

/// One constraint on where a point may be.
pub trait Constraint {
    /// A stable name, for settings and tests.
    fn name(&self) -> &'static str;
    /// The constrained point.
    fn apply(&self, cx: &AidCx, p: Point2) -> Point2;
}

/// The chain of aids in force.
#[derive(Default)]
pub struct Aids {
    chain: Vec<Box<dyn Constraint>>,
}

impl Aids {
    /// The aids every pad starts with: the angle snap on Shift.
    pub fn standard() -> Self {
        let mut a = Self::default();
        a.push(Box::new(AngleSnap));
        a
    }

    pub fn push(&mut self, c: Box<dyn Constraint>) {
        self.chain.push(c);
    }

    /// Takes out every aid with this name. Returns whether any was there.
    pub fn remove(&mut self, name: &str) -> bool {
        let n = self.chain.len();
        self.chain.retain(|c| c.name() != name);
        self.chain.len() != n
    }

    pub fn names(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.chain.iter().map(|c| c.name())
    }

    pub fn apply(&self, cx: &AidCx, p: Point2) -> Point2 {
        self.chain.iter().fold(p, |q, c| c.apply(cx, q))
    }
}

impl std::fmt::Debug for Aids {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.names()).finish()
    }
}

/// With Shift held, the point moves onto the nearest 15° ray from the contact's origin, with level and plumb held
/// within 8° (its distance along the ray is kept).
#[derive(Clone, Debug, Default)]
pub struct AngleSnap;

impl Constraint for AngleSnap {
    fn name(&self) -> &'static str {
        "angle_snap"
    }

    fn apply(&self, cx: &AidCx, p: Point2) -> Point2 {
        let Some(o) = cx.origin else { return p };
        if !cx.mods.shift {
            return p;
        }
        let d = p - o;
        let Some(dir) = Dir2::new(d) else { return p };
        let best = angle::nearest_15(dir);
        o + best * d.dot(best.vec()).max(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shift_snaps_to_the_nearest_ray() {
        let snap = AngleSnap;
        let cx = AidCx {
            origin: Some(Point2::new(1.0, 1.0)),
            mods: Mods { shift: true, ..Mods::default() },
            units_per_px: 1.0,
        };
        let p = snap.apply(&cx, Point2::new(11.0, 1.4));
        assert!((p.y - 1.0).abs() < 1e-12 && (p.x - 11.0).abs() < 1e-12);
        let q = snap.apply(&cx, Point2::new(11.0, 10.0));
        assert!(((q.x - 1.0) - (q.y - 1.0)).abs() < 1e-12, "45°");
        let free = AidCx { mods: Mods::default(), ..cx };
        assert_eq!(snap.apply(&free, Point2::new(11.0, 1.4)), Point2::new(11.0, 1.4));
        assert_eq!(snap.apply(&cx, Point2::new(1.0, 1.0)), Point2::new(1.0, 1.0), "no direction yet");
    }
}
