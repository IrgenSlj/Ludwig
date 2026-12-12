//! Aids: constraints that sit between the recognizer and the active tool.
//!
//! An aid moves a contact's point before the tool sees it: an angle snap, and later the ruler, set squares,
//! T-square and compass. Aids form a chain ([`Aids`]), applied in order, each seeing the previous one's result.
//! They work in sheet units and never touch the book, so a tool cannot tell a held hand from a guided one except
//! by the points it receives.

use crate::V2;
use crate::gesture::Mods;

/// What an aid knows about the contact it constrains.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AidCx {
    /// Where the contact began, in sheet units; `None` while hovering.
    pub origin: Option<V2>,
    pub mods: Mods,
    /// Sheet units per screen px, for tolerances given in px.
    pub units_per_px: f64,
}

/// One constraint on where a point may be.
pub trait Constraint {
    /// A stable name, for settings and tests.
    fn name(&self) -> &'static str;
    /// The constrained point.
    fn apply(&self, cx: &AidCx, p: V2) -> V2;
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
        a.push(Box::new(AngleSnap::default()));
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

    pub fn apply(&self, cx: &AidCx, p: V2) -> V2 {
        self.chain.iter().fold(p, |q, c| c.apply(cx, q))
    }
}

impl std::fmt::Debug for Aids {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.names()).finish()
    }
}

// cos and sin of 15°, 30° and 45° in closed form, so the table needs no trig.
const C15: f64 = 0.965_925_826_289_068_3; // (√6 + √2) / 4
const S15: f64 = 0.258_819_045_102_520_8; // (√6 − √2) / 4
const C30: f64 = 0.866_025_403_784_438_6; // √3 / 2
const C45: f64 = std::f64::consts::FRAC_1_SQRT_2;

/// The 24 unit directions 15° apart, counter-clockwise from +x.
pub fn directions_15() -> [V2; 24] {
    let quarter = [
        V2::new(1.0, 0.0),
        V2::new(C15, S15),
        V2::new(C30, 0.5),
        V2::new(C45, C45),
        V2::new(0.5, C30),
        V2::new(S15, C15),
    ];
    let mut out = [V2::default(); 24];
    for (q, chunk) in out.chunks_mut(6).enumerate() {
        for (slot, d) in chunk.iter_mut().zip(quarter) {
            *slot = (0..q).fold(d, |v, _| v.perp());
        }
    }
    out
}

/// With Shift held, the point moves onto the nearest 15° ray from the contact's origin (its distance along the ray
/// is kept).
#[derive(Clone, Debug)]
pub struct AngleSnap {
    dirs: [V2; 24],
}

impl Default for AngleSnap {
    fn default() -> Self {
        Self { dirs: directions_15() }
    }
}

impl Constraint for AngleSnap {
    fn name(&self) -> &'static str {
        "angle_snap"
    }

    fn apply(&self, cx: &AidCx, p: V2) -> V2 {
        let Some(o) = cx.origin else { return p };
        if !cx.mods.shift {
            return p;
        }
        let d = p.minus(o);
        let best = self.dirs.iter().copied().fold(self.dirs[0], |b, u| if d.dot(u) > d.dot(b) { u } else { b });
        o.plus(best.scale(d.dot(best).max(0.0)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_unit_and_evenly_spaced() {
        let dirs = directions_15();
        for (i, d) in dirs.iter().enumerate() {
            assert!((d.len() - 1.0).abs() < 1e-15, "{i}");
            let next = dirs[(i + 1) % 24];
            assert!((d.dot(next) - C15).abs() < 1e-15, "{i}");
        }
    }

    #[test]
    fn shift_snaps_to_the_nearest_ray() {
        let snap = AngleSnap::default();
        let cx =
            AidCx { origin: Some(V2::new(1.0, 1.0)), mods: Mods { shift: true, ..Mods::default() }, units_per_px: 1.0 };
        let p = snap.apply(&cx, V2::new(11.0, 1.4));
        assert!((p.y - 1.0).abs() < 1e-12 && (p.x - 11.0).abs() < 1e-12);
        let q = snap.apply(&cx, V2::new(11.0, 10.0));
        assert!(((q.x - 1.0) - (q.y - 1.0)).abs() < 1e-12, "45°");
        let free = AidCx { mods: Mods::default(), ..cx };
        assert_eq!(snap.apply(&free, V2::new(11.0, 1.4)), V2::new(11.0, 1.4));
    }
}
