//! Drafting instruments on the desk: rule, set squares, drafting head, protractor, shape template, round glasses
//! and a cocktail glass, and the compass's look.
//!
//! An instrument is an aid, never a mark: it lies on a [`Desk`] above the sheets and holds strokes to its edges.
//! Its place and angle ([`Pose`]) are in sheet units, so its edges stay on the same paper line through pan and
//! zoom; its body is sized in glass mm through the screen's calibration, so it keeps its real size on the screen
//! ([`Sizing`]). Every instrument is data, a [`Form`] in its own mm: body rings, edges, engraved scales, a dial, a
//! grip. One capture routine ([`edge`]), one view builder ([`look`]) and one desk serve them all; a new instrument
//! is a new form, not new code paths.

mod desk;
pub mod edge;
mod figure;
mod form;
mod glass;
mod handles;
pub mod look;
mod size;
mod template;
mod ticks;

pub use desk::{Desk, DeskRecord, Grab, On};
pub use edge::{Edge, Held};
pub use figure::{Sweep, compass, straight};
pub use form::{Dial, Form, Label, Lens, Metal, Scale, Sizing};
pub use handles::{Handle, Handles};
pub use look::{Coat, Look, Posed, Reading, Shown};

use crate::json::names;
use crate::{Dir2, Point2, Vec2};

/// An instrument that can lie on the desk.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    /// A flat scale rule, 200 mm.
    Rule,
    /// A 45° set square, 200 mm along its long side.
    Square45,
    /// A 30/60° set square, 250 mm along its long leg.
    Square60,
    /// A drafting machine's head: two rules at a right angle on a protractor disc.
    Head,
    /// A semicircular protractor, 150 mm across.
    Protractor,
    /// A shape template of circles, squares and isometric ellipses, 200 × 110 mm of paper.
    Template,
    /// Round glasses: their lenses enlarge the sketch below, their rims hold a stroke (D10).
    Glasses,
    /// A cocktail glass seen from above, an olive on a pick in it; its rim holds a stroke (D11).
    Cocktail,
}

names!(Kind {
    Rule: "rule",
    Square45: "square45",
    Square60: "square60",
    Head: "head",
    Protractor: "protractor",
    Template: "template",
    Glasses: "glasses",
    Cocktail: "cocktail",
});

impl Kind {
    pub const ALL: [Kind; 8] = [
        Kind::Rule,
        Kind::Square45,
        Kind::Square60,
        Kind::Head,
        Kind::Protractor,
        Kind::Template,
        Kind::Glasses,
        Kind::Cocktail,
    ];

    /// The number a painter is sent (the compass is 7, the quick rule 8).
    pub fn code(self) -> u32 {
        match self {
            Kind::Rule => 1,
            Kind::Square45 => 2,
            Kind::Square60 => 3,
            Kind::Head => 4,
            Kind::Protractor => 5,
            Kind::Template => 6,
            Kind::Glasses => 9,
            Kind::Cocktail => 10,
        }
    }
}

/// Where an instrument lies: its origin on the sheet and the direction of its own x axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub at: Point2,
    pub dir: Dir2,
}

impl Pose {
    /// A pose as stored: a finite origin and an axis of unit length (to 1e-6, so a record from any client reads),
    /// brought back to exactly unit.
    pub fn read(at: Point2, dir: Vec2) -> Option<Pose> {
        let unit = dir.is_finite() && (dir.length() - 1.0).abs() < 1e-6;
        Some(Pose { at, dir: Dir2::new(dir).filter(|_| unit && at.is_finite())? })
    }

    /// The pose with sheet units `k` to one of the instrument's mm.
    pub fn place(&self, k: f64) -> Place {
        Place { at: self.at, dir: self.dir, k }
    }
}

/// A pose with a size: maps an instrument's own mm (x along `dir`, y a quarter turn counter-clockwise) to sheet
/// units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub at: Point2,
    pub dir: Dir2,
    /// Sheet units per instrument mm.
    pub k: f64,
}

impl Place {
    /// A vector in instrument mm as sheet units.
    pub fn vector(&self, l: Vec2) -> Vec2 {
        self.dir * (l.x * self.k) + self.dir.perp() * (l.y * self.k)
    }

    /// A point in instrument mm on the sheet.
    pub fn sheet(&self, l: Point2) -> Point2 {
        self.at + self.vector(l.to_vec())
    }

    /// A sheet point in instrument mm.
    pub fn local(&self, p: Point2) -> Point2 {
        let d = (p - self.at) * (1.0 / self.k);
        Point2::new(d.dot(self.dir.vec()), d.dot(self.dir.perp().vec()))
    }
}

/// What sizes the desk as it is shown: the zoom, the screen's calibration and the active sheet's scale and paper.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scope {
    /// Sheet units per screen px.
    pub units_per_px: f64,
    /// Screen px per mm of glass.
    pub px_per_mm: f64,
    /// Real mm per sheet unit where the sheet is to scale.
    pub real_per_unit: Option<f64>,
    /// Paper mm per sheet unit.
    pub paper_per_unit: f64,
    /// The sheet's paper is dark: engravings are shown light.
    pub dark: bool,
}

impl Scope {
    /// Sheet units per mm of glass.
    pub fn glass(&self) -> f64 {
        self.px_per_mm * self.units_per_px
    }

    /// Sheet units per instrument mm for a form sized this way.
    pub fn k(&self, sizing: Sizing) -> f64 {
        match sizing {
            Sizing::Glass => self.glass(),
            Sizing::Paper => 1.0 / self.paper_per_unit,
        }
    }

    /// What a length along a scale reads in: real mm where the sheet is to scale, paper mm otherwise.
    pub fn read_per_unit(&self) -> f64 {
        self.real_per_unit.unwrap_or(self.paper_per_unit)
    }
}

/// Screen px a stroke may start from an edge and still be held to it: a fine pointer, then a finger.
pub const BAND_PX: [f64; 2] = [12.0, 20.0];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_maps_both_ways() {
        let p = Place { at: Point2::new(10.0, 5.0), dir: Dir2::Y, k: 2.0 };
        let s = p.sheet(Point2::new(3.0, 1.0));
        assert_eq!(s, Point2::new(8.0, 11.0));
        assert_eq!(p.local(s), Point2::new(3.0, 1.0));
    }
}
