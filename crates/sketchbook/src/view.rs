//! A sheet on one screen.
//!
//! [`Viewport`] maps sheet units to screen pixels and back. It is transient: two screens showing the same sheet
//! differ only here. Over a view, the host's viewport is the pad's viewport (one transform, shared), so a trace
//! sits on what it traces at any zoom. [`Home`] is the stored part: where the sheet was framed, in screen mm, so it
//! restores the same composition on a screen of any size or density.
//!
//! Screen pixels have y down; sheet units have y up. A rotation is a unit vector, never an angle (no trig).

use serde::{Deserialize, Serialize};

use crate::V2;
use crate::model::Anchor;

/// Screen px per mm for a nominal CSS pixel (96 per inch), used until a screen is calibrated.
pub const CSS_PX_PER_MM: f64 = 96.0 / 25.4;

/// How a sheet sits on one screen. Never stored.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    /// The sheet point shown at `at`.
    pub centre: V2,
    /// Where `centre` is shown, in screen px.
    pub at: V2,
    /// Screen px per sheet unit.
    pub px_per_unit: f64,
    /// The sheet's rotation on screen as a unit vector; `(1, 0)` is none.
    pub turn: V2,
}

impl Viewport {
    pub fn new(centre: V2, at: V2, px_per_unit: f64) -> Self {
        Self { centre, at, px_per_unit, turn: V2::new(1.0, 0.0) }
    }

    /// Sheet units to screen px.
    pub fn to_screen(&self, p: V2) -> V2 {
        let q = p.minus(self.centre);
        let (c, s) = (self.turn.x, self.turn.y);
        let k = self.px_per_unit;
        V2::new(self.at.x + k * (q.x * c - q.y * s), self.at.y - k * (q.x * s + q.y * c))
    }

    /// Screen px to sheet units.
    pub fn to_sheet(&self, px: V2) -> V2 {
        let k = self.px_per_unit;
        let (dx, dy) = ((px.x - self.at.x) / k, (self.at.y - px.y) / k);
        let (c, s) = (self.turn.x, self.turn.y);
        V2::new(self.centre.x + dx * c + dy * s, self.centre.y - dx * s + dy * c)
    }

    /// The map from sheet units to screen px as `[a, b, c, d, e, f]`, where `x' = a·x + c·y + e` and
    /// `y' = b·x + d·y + f`: what a painter sets once a frame.
    pub fn matrix(&self) -> [f64; 6] {
        let k = self.px_per_unit;
        let (c, s) = (self.turn.x, self.turn.y);
        let (ma, mb, mc, md) = (k * c, -k * s, -k * s, -k * c);
        let e = self.at.x - (ma * self.centre.x + mc * self.centre.y);
        let f = self.at.y - (mb * self.centre.x + md * self.centre.y);
        [ma, mb, mc, md, e, f]
    }

    /// Move by a screen offset (a drag of the paper).
    pub fn pan(self, d_px: V2) -> Self {
        let centre = self.to_sheet(self.at.minus(d_px));
        Self { centre, ..self }
    }

    /// Zoom by `k` keeping the sheet point under `px` where it is (a wheel or pinch about the pointer).
    pub fn zoom_about(self, px: V2, k: f64) -> Self {
        let held = self.to_sheet(px);
        let mut v = Self { px_per_unit: self.px_per_unit * k, ..self };
        let drift = v.to_sheet(px).minus(held);
        v.centre = v.centre.minus(drift);
        v
    }

    /// N in the 1:N the screen shows (real mm per screen mm), or `None` where the anchor has no scale.
    /// `px_per_mm` is the screen's: [`CSS_PX_PER_MM`] until calibrated.
    pub fn shown_scale(&self, anchor: &Anchor, px_per_mm: f64) -> Option<f64> {
        anchor.world_per_unit().map(|w| crate::scale::tidy(w * px_per_mm / self.px_per_unit))
    }

    /// The same view zoomed about `at` to show 1:N. Unchanged where the anchor has no scale.
    pub fn at_scale(self, anchor: &Anchor, px_per_mm: f64, n: f64) -> Self {
        match anchor.world_per_unit() {
            Some(w) if n > 0.0 => Self { px_per_unit: w * px_per_mm / n, ..self },
            _ => self,
        }
    }

    /// The stored framing of this view on a screen with `px_per_mm`.
    pub fn home(&self, px_per_mm: f64) -> Home {
        Home { centre: self.centre, mm_per_unit: self.px_per_unit / px_per_mm, turn: self.turn }
    }

    /// The view a [`Home`] gives on a screen with `px_per_mm`, its centre shown at `at`.
    pub fn from_home(home: &Home, at: V2, px_per_mm: f64) -> Self {
        Self { centre: home.centre, at, px_per_unit: home.mm_per_unit * px_per_mm, turn: home.turn }
    }
}

fn no_turn() -> V2 {
    V2::new(1.0, 0.0)
}

fn is_no_turn(t: &V2) -> bool {
    *t == no_turn()
}

/// How a sheet was framed, independent of the screen: the sheet point at the centre, screen mm per sheet unit,
/// and the rotation. Context for restoring a composition; never the authority for geometry.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Home {
    pub centre: V2,
    pub mm_per_unit: f64,
    #[serde(default = "no_turn", skip_serializing_if = "is_no_turn")]
    pub turn: V2,
}

impl Home {
    pub fn check(&self) -> Result<(), &'static str> {
        let unit = (self.turn.dot(self.turn) - 1.0).abs() <= 1e-9;
        let zoom = self.mm_per_unit.is_finite() && self.mm_per_unit > 0.0;
        if !(self.centre.is_finite() && zoom && unit) {
            return Err("a home needs a finite centre, a positive zoom and a unit turn");
        }
        Ok(())
    }
}
