//! The stroke eraser: whatever the pointer's path touches goes, as one undo step when the contact ends.
//!
//! Touched items are hidden from the draft at once and deleted together at the end, so a slip can still be
//! undone in one step. A latched eraser erases while it hovers, until the press that lifts it.

use super::{Cx, Draft, Event, Outcome, Tool};
use crate::Point2;
use crate::edit::Edit;
use crate::hit::Bounds;
use crate::model::ItemId;

/// How far past an item's ink the eraser reaches, screen px.
const REACH_PX: f64 = 4.0;

#[derive(Clone, Debug, Default)]
pub struct Eraser {
    last: Option<Point2>,
    hit: Vec<ItemId>,
}

impl Eraser {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds what the move `a`–`b` touches. Returns whether anything was added.
    fn sweep(&mut self, a: Point2, b: Point2, cx: &mut Cx) -> bool {
        let Some(sheet) = cx.book.sheet(cx.sheet) else { return false };
        let tol = REACH_PX * cx.units_per_px;
        let Some(reach) = Bounds::of([a, b]).map(|r| r.grow(tol)) else { return false };
        let before = self.hit.len();
        for item in sheet.live() {
            if self.hit.iter().any(|h| h.0 == item.meta.id) {
                continue;
            }
            let d = cx.cache.get(cx.sheet, item);
            if d.bounds.is_some_and(|bx| bx.overlaps(&reach)) && d.shape.erased_by(a, b, tol) {
                self.hit.push(ItemId(item.meta.id.clone()));
            }
        }
        self.hit.len() != before
    }

    fn draft(&self) -> Outcome {
        Outcome::draft(Draft { parts: Vec::new(), hidden: self.hit.clone() })
    }
}

impl Tool for Eraser {
    fn on(&mut self, ev: &Event, cx: &mut Cx) -> Outcome {
        match *ev {
            Event::Begin { p, .. } => {
                self.hit.clear();
                self.last = Some(p.at);
                self.sweep(p.at, p.at, cx);
                self.draft()
            }
            Event::Move { p } => {
                let Some(a) = self.last.replace(p.at) else { return Outcome::default() };
                if self.sweep(a, p.at, cx) { self.draft() } else { Outcome::default() }
            }
            Event::End { p, .. } => {
                if let Some(a) = self.last.take() {
                    self.sweep(a, p.at, cx);
                }
                let edits = self.hit.drain(..).map(|id| Edit::Delete { sheet: cx.sheet.clone(), id }).collect();
                Outcome::commit(edits)
            }
            Event::Cancel => {
                self.last = None;
                self.hit.clear();
                Outcome::clear()
            }
            Event::Settled { .. } | Event::Hover { .. } => Outcome::default(),
        }
    }

    fn abort(&mut self) -> Outcome {
        self.last = None;
        self.hit.clear();
        Outcome::clear()
    }

    fn busy(&self) -> bool {
        self.last.is_some()
    }
}
