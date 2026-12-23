//! Text on a sheet: a note in the hand's font, on a sticky paper or not, a label in our lettering, or one that was typed.

use crate::json::names;
use crate::typed;
use crate::{Point2, Vec2};
use ludwig_plane::letter;

/// The paper of a sticky note.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sticky {
    #[default]
    Butter,
    Rose,
    Mint,
    Sky,
}

names!(Sticky { Butter: "butter", Rose: "rose", Mint: "mint", Sky: "sky" });

impl Sticky {
    pub const ALL: [Sticky; 4] = [Sticky::Butter, Sticky::Rose, Sticky::Mint, Sticky::Sky];
}

/// Line height of note text, in em.
pub const NOTE_LINE: f64 = 1.3;
/// The lettering's height in em, a capital as tall as one in the hand's font.
pub const CAPITAL: f64 = 0.7;
/// A line's base line below its top, in em: the hand font's, and where it puts a lettered line's capitals in the middle.
pub const BASELINE: f64 = 1.0;

/// A typed note: text on the sheet, or on a sticky note's paper; or a drawing's label, in our own lettering.
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub text: String,
    /// Top-left corner of the note's box, sheet units (y points up, so the box lies below it).
    pub at: Point2,
    /// Font size, sheet units.
    pub em: f64,
    /// Width and height of the box, sheet units, margin included.
    pub extent: Vec2,
    /// The paper, for a sticky note.
    pub sticky: Option<Sticky>,
    /// A label (D1): drawn in the lettering, as strokes, so a page issues it. Else it is in the hand's font.
    pub lettered: bool,
    /// A label that was typed: the lettering as a typewriter strikes it ([`crate::typed`]).
    pub typed: bool,
}

impl Note {
    /// A label: `text` lettered at `em` from the top left `at`, its box as wide as its widest line is lettered, or as
    /// a note's estimate when the lettering lacks one of its characters.
    pub fn label(text: String, at: Point2, em: f64) -> Note {
        let wider = |w: f64, line| letter::width(line, CAPITAL).ok().map(|l| w.max(l));
        let width = text.split('\n').try_fold(0.0, wider);
        Note { lettered: true, ..Self::sized(text, at, em, width, None) }
    }

    /// A typed label: a cell to each character, and the box round them.
    pub fn typed(text: String, at: Point2, em: f64) -> Note {
        let cells = text.split('\n').map(|l| l.chars().count()).max().unwrap_or(0) as f64;
        let width = Some(cells * typed::PITCH * CAPITAL);
        Note { lettered: true, typed: true, ..Self::sized(text, at, em, width, None) }
    }

    /// A label one line high whose capitals are `height` high, its text starting at `base` on its base line.
    pub fn standing(text: String, base: Point2, height: f64) -> Note {
        let em = height / CAPITAL;
        let note = Self::label(text, base, em);
        let to_base = note.text_at() - base - Vec2::new(0.0, BASELINE * em);
        Note { at: base - to_base, ..note }
    }

    /// The same note with another text, `width` its widest line in em as the client measured it; a label measures
    /// its own.
    pub fn saying(&self, text: String, width: Option<f64>) -> Note {
        if self.typed {
            Self::typed(text, self.at, self.em)
        } else if self.lettered {
            Self::label(text, self.at, self.em)
        } else {
            Self::sized(text, self.at, self.em, width, self.sticky)
        }
    }

    /// The margin between the box and the text, in em.
    pub fn margin(sticky: Option<Sticky>) -> f64 {
        if sticky.is_some() { 0.6 } else { 0.15 }
    }

    /// The box as four corners, clockwise from the top left.
    pub fn corners(&self) -> [Point2; 4] {
        let (a, e) = (self.at, self.extent);
        [a, Point2::new(a.x + e.x, a.y), Point2::new(a.x + e.x, a.y - e.y), Point2::new(a.x, a.y - e.y)]
    }

    /// Where the first line's top left lies.
    pub fn text_at(&self) -> Point2 {
        let m = Self::margin(self.sticky) * self.em;
        Point2::new(self.at.x + m, self.at.y - m)
    }

    /// The box for `text` set at `em` from the top left `at`; `width` is the widest line in em as measured,
    /// or estimated from its characters.
    pub fn sized(text: String, at: Point2, em: f64, width: Option<f64>, sticky: Option<Sticky>) -> Note {
        let lines = text.split('\n').count().max(1) as f64;
        let widest = text.split('\n').map(|l| l.chars().count()).max().unwrap_or(0) as f64;
        let width = width.filter(|w| w.is_finite() && *w >= 0.0).unwrap_or(widest * 0.56).max(1.0);
        let m = 2.0 * Self::margin(sticky);
        let extent = Vec2::new((width + m) * em, (lines * NOTE_LINE + m) * em);
        Note { text, at, em, extent, sticky, lettered: false, typed: false }
    }
}
