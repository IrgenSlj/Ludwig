//! What a press takes, for a tool that takes a point as it goes down and one more where a drag ends.
//!
//! A mouse or a pen takes at once. A finger may be the first of two that zoom, so its point waits until it lifts or
//! has moved as a drag does; of two fingers nothing is taken.

use ludwig_sketchbook::Point2;
use ludwig_sketchbook::taps::{Pointer, TapRules};
use ludwig_sketchbook::tool::{Event, Outcome};

/// A finger that is down and has taken nothing yet.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Touch(Option<Point2>);

impl Touch {
    /// The points an event speaks of, in order, and whether each is taken or only pointed at.
    pub(crate) fn points(&mut self, ev: &Event, units_per_px: f64) -> [Option<(Point2, bool)>; 2] {
        let was = self.0.take();
        match *ev {
            Event::Begin { p, count: 1, .. } if p.pointer == Pointer::Touch => {
                self.0 = Some(p.at);
                [Some((p.at, false)), None]
            }
            Event::Begin { p, count: 1, .. } => [Some((p.at, true)), None],
            Event::Move { p } | Event::Hover { p } => {
                let slop = TapRules::of(Pointer::Touch).slop_px * units_per_px;
                self.0 = was.filter(|from| p.at.distance(*from) <= slop);
                [was.filter(|_| self.0.is_none()).map(|from| (from, true)), Some((p.at, false))]
            }
            Event::End { p, tap } => [was.map(|from| (from, true)), Some((p.at, true)).filter(|_| tap.is_none())],
            _ => [None, None],
        }
    }
}

/// Two outcomes of one event as one.
pub(crate) fn then(mut first: Outcome, next: Outcome) -> Outcome {
    first.edits.extend(next.edits);
    let space = if next.draft.is_some() { next.space } else { first.space };
    Outcome {
        edits: first.edits,
        space,
        draft: next.draft.or(first.draft),
        refusal: next.refusal.or(first.refusal),
        said: next.said.or(first.said),
        done: first.done || next.done,
        ..next
    }
}
