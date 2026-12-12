//! Tools: one state machine per tool, behind one trait.
//!
//! A tool receives [`Event`]s in sheet units (the pad has converted them and run the aids) and answers each with an
//! [`Outcome`]: edits to commit, a new draft to show, a view shift. It reads the book and the derived cache through
//! [`Cx`] and never changes either: only the pad commits. Adding a tool is one file here, one entry in
//! [`catalogue`] and its tests.

pub mod catalogue;
mod eraser;
mod filler;
mod freehand;
mod hand;
mod polyline;
mod region;

pub use eraser::Eraser;
pub use filler::Filler;
pub use freehand::Freehand;
pub use hand::Hand;
pub use polyline::Polyline;
pub use region::Region;

use crate::V2;
use crate::cache::Cache;
use crate::edit::Edit;
use crate::fill::Pattern;
use crate::gesture::Point;
use crate::model::{Book, ItemId, Sheet, SheetId};
use crate::paint::Part;
use crate::pen::Pen;

/// A contact as a tool sees it: the recognizer's gestures with points in sheet units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// A contact begins. `latched` when the press put the pen down (a double tap).
    Begin {
        p: Point,
        count: u32,
        latched: bool,
    },
    Move {
        p: Point,
    },
    /// The contact ends and is kept; `tap` is its series count when it never moved.
    End {
        p: Point,
        tap: Option<u32>,
    },
    /// The contact is void.
    Cancel,
    /// A tap series is over.
    Settled {
        count: u32,
        at: V2,
    },
    Hover {
        p: Point,
    },
}

/// What new marks are made with: the pen, and the pattern a fill lays.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Style {
    pub pen: Pen,
    pub pattern: Pattern,
}

impl Default for Style {
    fn default() -> Self {
        Self { pen: Pen::default(), pattern: Pattern::Lines45 }
    }
}

/// New item ids: a per-pad prefix and a counter, skipping ids the sheet already has.
#[derive(Clone, Debug)]
pub struct Ids {
    prefix: String,
    next: u64,
}

impl Ids {
    pub fn new(prefix: impl Into<String>) -> Self {
        Self { prefix: prefix.into(), next: 1 }
    }

    /// A fresh id on `sheet`. Deleted items keep their ids, so those count as taken.
    pub fn item(&mut self, sheet: Option<&Sheet>) -> ItemId {
        loop {
            let id = format!("{}-{}", self.prefix, self.next);
            self.next += 1;
            if sheet.is_none_or(|s| s.item(&ItemId(id.clone())).is_none()) {
                return ItemId(id);
            }
        }
    }
}

/// What a tool may read while it handles an event.
pub struct Cx<'a> {
    pub book: &'a Book,
    pub cache: &'a mut Cache,
    /// The active sheet; it exists in `book`.
    pub sheet: &'a SheetId,
    pub style: Style,
    /// Sheet units per screen px at the current zoom.
    pub units_per_px: f64,
    pub ids: &'a mut Ids,
}

impl Cx<'_> {
    pub fn active(&self) -> Option<&Sheet> {
        self.book.sheet(self.sheet)
    }
}

/// What is shown while a tool works and is not yet in the book.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Draft {
    /// Drawn above the active sheet's items, in sheet units.
    pub parts: Vec<Part>,
    /// Items of the active sheet not drawn while the draft stands (what the eraser has touched).
    pub hidden: Vec<ItemId>,
}

impl Draft {
    pub fn is_empty(&self) -> bool {
        self.parts.is_empty() && self.hidden.is_empty()
    }
}

/// A tool's answer to one event.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Outcome {
    /// Committed by the pad as one undo step.
    pub edits: Vec<Edit>,
    /// The new draft; `None` leaves the shown draft as it is.
    pub draft: Option<Draft>,
    /// Move the view so the sheet shifts by this, in sheet units.
    pub shift: Option<V2>,
}

impl Outcome {
    pub fn draft(draft: Draft) -> Self {
        Self { draft: Some(draft), ..Self::default() }
    }

    /// Commit `edits` and clear the draft.
    pub fn commit(edits: Vec<Edit>) -> Self {
        Self { edits, draft: Some(Draft::default()), shift: None }
    }

    /// Clear the draft.
    pub fn clear() -> Self {
        Self::draft(Draft::default())
    }
}

/// One tool.
pub trait Tool {
    fn on(&mut self, ev: &Event, cx: &mut Cx) -> Outcome;

    /// The tool is put down (another is picked): keep what is pending, such as a tap waiting to settle. The pad
    /// has already ended any contact.
    fn finish(&mut self, _cx: &mut Cx) -> Outcome {
        Outcome::default()
    }

    /// The tool drops what it has not committed (Escape).
    fn abort(&mut self) -> Outcome {
        Outcome::clear()
    }

    /// Whether a double tap latches the pen for this tool. Tools that read double taps themselves say no.
    fn latching(&self) -> bool {
        true
    }

    /// Whether aids constrain this tool's points.
    fn aided(&self) -> bool {
        true
    }

    /// Where the aids measure from, if not from where the contact began (the last vertex of a polyline).
    fn anchor(&self) -> Option<V2> {
        None
    }
}
