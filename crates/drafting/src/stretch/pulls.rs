//! A point of the line that is picked, pulled from rest: that line goes as a window over the point would take it, and no other.

use super::{drawn_as, edits, pulled_item};
use crate::refs::TOL;
use crate::steps::{Found, Heard, Steps, Takes};
use ludwig_book::model::{Item, ItemId};
use ludwig_sketchbook::tool::talk::{Talk, Where};
use ludwig_sketchbook::tool::{Cx, Draft, Outcome, Pull};
use ludwig_sketchbook::{Point2, Vec2};

pub(super) struct Pulls {
    pull: Pull,
    /// Whether the press that took hold of it has been.
    held: bool,
}

impl Pulls {
    /// These steps, with the point in hand.
    pub fn with(pull: &Pull) -> Heard {
        let steps = Self { pull: pull.clone(), held: false };
        Heard::Instead(Box::new(steps), Outcome::clear())
    }

    fn by(&self, by: Vec2, cx: &Cx) -> Result<Item, &'static str> {
        let sheet =
            cx.active().filter(|s| !s.head.locked && !s.head.hidden).ok_or("choose a visible, unlocked sheet")?;
        let item = sheet.item(&self.pull.of).filter(|i| !i.meta.deleted).ok_or("the line is gone")?;
        let taken = |p: Point2| self.pull.takes.iter().flatten().any(|t| t.distance(p) <= TOL.mm());
        pulled_item(item, taken, by)?.ok_or(super::NOTHING)
    }
}

impl Steps for Pulls {
    fn takes(&mut self, _cx: &Cx) -> Takes {
        Takes::Place(Some(self.pull.at))
    }

    fn step(&mut self, Found { at, mark, .. }: Found, take: bool, cx: &mut Cx) -> Outcome {
        if !self.held {
            self.held = take;
            return Outcome::clear(); // the press that took hold of it
        }
        match self.by(at - self.pull.at, cx) {
            Ok(item) if take => {
                let mut ids = vec![self.pull.of.clone()];
                let said = cx.free(&mut ids);
                let items = if ids.is_empty() { Vec::new() } else { vec![item] };
                Outcome { said, ..Outcome::done(edits(cx, items)) }
            }
            Ok(item) => {
                let mut draft = Draft::default();
                drawn_as(cx, &item, &mut draft);
                draft.parts.extend(mark);
                Outcome::draft(draft)
            }
            Err(why) if take => Outcome::refusal(why),
            Err(_) => Outcome::draft(Draft { parts: mark.into_iter().collect(), hidden: Vec::new() }),
        }
    }

    fn pressed(&self) -> bool {
        true
    }

    fn begun(&self) -> bool {
        self.held
    }

    fn selection(&self) -> Vec<ItemId> {
        vec![self.pull.of.clone()]
    }

    fn talk(&self, _at: &Where) -> Talk {
        Talk::new("Let go where it goes")
    }
}
