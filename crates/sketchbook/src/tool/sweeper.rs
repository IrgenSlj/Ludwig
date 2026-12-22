//! Circle hatch and window hatch: the hatch command's sweeping ways (H8), beside the tap and the lasso ([`Hatcher`]).
//!
//! Every closed region the circle sweeps over, or the window takes, is hatched whole with its holes kept: a window
//! dragged left takes the regions it touches, dragged right only those wholly inside it (A12). The regions are found
//! once when the contact begins ([`Region::all`]), so nested ones tile and the hatches a gesture lays do not count.
//! What a gesture takes is previewed as it would be hatched and committed together when the contact ends, one undo
//! step. A latched circle hatches while it hovers, until the press that lifts it.

use super::eraser::{GUIDE, circle_guide, radius};
use super::{Cx, Draft, Event, Hatcher, Outcome, Region, Tool};
use crate::Point2;
use ludwig_book::edit::Edit;
use ludwig_book::hit::Window;
use ludwig_book::paint;

/// A way of hatching by sweeping.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sweep {
    /// The regions the circle reaches along the path.
    Circle,
    /// The regions a window takes.
    Window,
}

#[derive(Clone, Debug)]
pub struct Sweeper {
    way: Sweep,
    /// Where the contact began (the window's corner) and where it was last.
    from: Option<Point2>,
    last: Option<Point2>,
    /// The sheet's regions as the contact began, and which of them the gesture has taken.
    regions: Vec<Region>,
    taken: Vec<bool>,
    /// Where the pointer hovers, for the circle.
    hover: Option<Point2>,
}

impl Sweeper {
    pub fn new(way: Sweep) -> Self {
        Self { way, from: None, last: None, regions: Vec::new(), taken: Vec::new(), hover: None }
    }

    fn window(&self) -> Option<Window> {
        Some(Window { from: self.from?, to: self.last? })
    }

    /// Takes the regions the move `a`–`b` reaches; the window takes what it frames as it stands.
    fn sweep(&mut self, a: Point2, b: Point2, cx: &Cx) {
        match (self.way, self.window()) {
            (Sweep::Circle, _) => {
                let r = radius(cx);
                for (region, t) in self.regions.iter().zip(&mut self.taken) {
                    *t = *t || region.swept(a, b, r);
                }
            }
            (Sweep::Window, Some(w)) => {
                for (region, t) in self.regions.iter().zip(&mut self.taken) {
                    *t = region.taken_by(&w);
                }
            }
            (Sweep::Window, None) => {}
        }
    }

    fn chosen(&self) -> impl Iterator<Item = &Region> {
        self.regions.iter().zip(&self.taken).filter(|(_, t)| **t).map(|(r, _)| r)
    }

    fn draft(&self, cx: &Cx) -> Draft {
        let mut parts: Vec<_> = self.chosen().flat_map(|r| Hatcher::preview(r, cx).parts).collect();
        match (self.way, self.window()) {
            (Sweep::Circle, _) => {
                if let Some(c) = self.last.or(self.hover) {
                    parts.push(circle_guide(c, radius(cx), cx.units_per_px));
                }
            }
            (Sweep::Window, Some(w)) => parts.push(paint::window(&w, cx.units_per_px, GUIDE)),
            (Sweep::Window, None) => {}
        }
        Draft { parts, hidden: Vec::new() }
    }

    fn commit(&mut self, cx: &mut Cx) -> Outcome {
        let bodies: Vec<_> = self.chosen().filter_map(|r| Hatcher::body(cx.style.pattern, r.clone(), cx)).collect();
        let mut edits = Vec::new();
        for body in bodies {
            let id = cx.ids.item(cx.book.sheet(cx.sheet));
            edits.push(Edit::Add { sheet: cx.sheet.clone(), id, pen: cx.style.pen, layer: cx.layer.clone(), body });
        }
        self.reset();
        Outcome { edits, ..Outcome::draft(self.draft(cx)) }
    }

    fn reset(&mut self) {
        self.from = None;
        self.last = None;
        self.regions.clear();
        self.taken.clear();
    }
}

impl Tool for Sweeper {
    fn on(&mut self, ev: &Event, cx: &mut Cx) -> Outcome {
        match *ev {
            Event::Begin { p, .. } => {
                self.regions = Region::all(cx);
                self.taken = vec![false; self.regions.len()];
                self.from = Some(p.at);
                self.last = Some(p.at);
                self.sweep(p.at, p.at, cx);
                Outcome::draft(self.draft(cx))
            }
            Event::Move { p } => {
                let Some(a) = self.last.replace(p.at) else { return Outcome::default() };
                self.sweep(a, p.at, cx);
                Outcome::draft(self.draft(cx))
            }
            Event::End { p, .. } => {
                if let Some(a) = self.last.replace(p.at) {
                    self.sweep(a, p.at, cx);
                }
                self.hover = Some(p.at);
                self.commit(cx)
            }
            Event::Hover { p } if self.way == Sweep::Circle => {
                self.hover = Some(p.at);
                Outcome::draft(self.draft(cx))
            }
            Event::Cancel => {
                self.reset();
                Outcome::draft(self.draft(cx))
            }
            Event::Settled { .. } | Event::Hover { .. } => Outcome::default(),
        }
    }

    fn abort(&mut self) -> Outcome {
        self.reset();
        Outcome::clear()
    }

    fn busy(&self) -> bool {
        self.last.is_some()
    }

    /// The window is drawn by dragging; a double tap does not latch it.
    fn latching(&self) -> bool {
        self.way != Sweep::Window
    }
}
