//! A sheet on one screen.
//!
//! [`Viewport`] maps sheet units to screen pixels and back. It is transient: two screens showing the same sheet
//! differ only here. Over a view, the host's viewport is the pad's viewport (one transform, shared), so a trace
//! sits on what it traces at any zoom. [`Home`] is the stored part: where the sheet was framed, in screen mm, so it
//! restores the same composition on a screen of any size or density.
//!
//! Screen pixels have y down; sheet units have y up. A rotation is a unit vector, never an angle (no trig).

use crate::model::{Anchor, Place};
use crate::{Point2, Vec2};

/// Screen px per mm for a nominal CSS pixel (96 per inch), used until a screen is calibrated.
pub const CSS_PX_PER_MM: f64 = 96.0 / 25.4;

/// How a sheet sits on one screen. Never stored.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    /// The sheet point shown at `at`.
    pub centre: Point2,
    /// Where `centre` is shown, in screen px.
    pub at: Point2,
    /// Screen px per sheet unit.
    pub px_per_unit: f64,
    /// The sheet's rotation on screen as a unit vector; `(1, 0)` is none.
    pub turn: Vec2,
}

impl Viewport {
    pub fn new(centre: Point2, at: Point2, px_per_unit: f64) -> Self {
        Self { centre, at, px_per_unit, turn: Vec2::new(1.0, 0.0) }
    }

    /// Sheet units to screen px.
    pub fn to_screen(&self, p: Point2) -> Point2 {
        let q = p - self.centre;
        let (c, s) = (self.turn.x, self.turn.y);
        let k = self.px_per_unit;
        Point2::new(self.at.x + k * (q.x * c - q.y * s), self.at.y - k * (q.x * s + q.y * c))
    }

    /// Screen px to sheet units.
    pub fn to_sheet(&self, px: Point2) -> Point2 {
        let k = self.px_per_unit;
        let (dx, dy) = ((px.x - self.at.x) / k, (self.at.y - px.y) / k);
        let (c, s) = (self.turn.x, self.turn.y);
        Point2::new(self.centre.x + dx * c + dy * s, self.centre.y - dx * s + dy * c)
    }

    /// The place that lays a picture `w` pixels wide on the sheet where this screen shows it, its top left at `at`
    /// and `across` px wide. The picture's own units are pixels with y up from its top left, so the screen's y flip
    /// cancels and the place stays a similarity.
    pub fn lay(&self, at: Point2, across: f64, w: u32) -> Place {
        let k = across / f64::from(w);
        let o = self.to_sheet(at);
        let x = self.to_sheet(at + Vec2::new(k, 0.0)) - o;
        Place { a: x.x, b: x.y, t: o.to_vec() }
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
    pub fn pan(self, d_px: Vec2) -> Self {
        let centre = self.to_sheet(self.at - d_px);
        Self { centre, ..self }
    }

    /// Zoom by `k` keeping the sheet point under `px` where it is (a wheel or pinch about the pointer).
    pub fn zoom_about(self, px: Point2, k: f64) -> Self {
        let held = self.to_sheet(px);
        let mut v = Self { px_per_unit: self.px_per_unit * k, ..self };
        let drift = v.to_sheet(px) - held;
        v.centre = v.centre - drift;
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
    pub fn from_home(home: &Home, at: Point2, px_per_mm: f64) -> Self {
        Self { centre: home.centre, at, px_per_unit: home.mm_per_unit * px_per_mm, turn: home.turn }
    }
}

/// How a sheet was framed, independent of the screen: the sheet point at the centre, screen mm per sheet unit,
/// and the rotation. Context for restoring a composition; never the authority for geometry.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Home {
    pub centre: Point2,
    pub mm_per_unit: f64,
    /// The sheet's x axis on screen, a unit vector; `[1, 0]` (no turn) is left out when written.
    pub turn: Vec2,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_laid_picture_shows_where_it_was_on_a_turned_view() {
        let turn = Vec2::new(0.6, 0.8);
        let view = Viewport { centre: Point2::new(12.0, -4.0), at: Point2::new(400.0, 300.0), px_per_unit: 2.5, turn };
        let place = view.lay(Point2::new(30.0, 20.0), 300.0, 600);
        // Pixels y up from the top left: right and down on the screen, at half a px each.
        for (p, (x, y)) in
            [((0.0, 0.0), (30.0, 20.0)), ((600.0, 0.0), (330.0, 20.0)), ((600.0, -400.0), (330.0, 220.0))]
        {
            let got = view.to_screen(place.apply(Point2::new(p.0, p.1)));
            assert!((got - Point2::new(x, y)).length() < 1e-9, "{got:?} is not ({x}, {y})");
        }
    }
}
