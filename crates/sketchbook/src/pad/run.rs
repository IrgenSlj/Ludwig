//! What the tool in hand has made, one step after another with nothing else between: its words may join the step they finish
//! ([`Outcome::ends`](crate::tool::Outcome)), and all copies of one Copy are one undo once it is done.

use super::Pad;

#[derive(Default)]
pub(super) struct Run {
    /// How many steps of it stand, and how many are undone and can still come back.
    steps: usize,
    undone: usize,
    /// The revision after the last of them.
    at: u64,
}

impl Run {
    /// Whether what the tool made last is the last change of all, so that what ends it can join it.
    pub fn is_last(&self, revision: u64) -> bool {
        self.at == revision && self.steps > 0 && self.undone == 0
    }

    /// The tool made one more step, from the revision `before`; `joined` is one that ends the step before it.
    pub fn made(&mut self, joined: bool, before: u64, after: u64) {
        let steps = if self.at == before { self.steps } else { 0 };
        *self = Self { steps: steps + usize::from(!joined), undone: 0, at: after };
    }

    /// One step was undone, or came back.
    pub fn went(&mut self, back: bool, before: u64, after: u64) {
        let from = if back { self.steps } else { self.undone };
        if self.at != before || from == 0 {
            return *self = Self::default();
        }
        (self.steps, self.undone) =
            if back { (self.steps - 1, self.undone + 1) } else { (self.steps + 1, self.undone - 1) };
        self.at = after;
    }
}

impl Pad {
    /// The tool in hand is about to go: what it made is one undo step from now on, where the tool says so.
    pub(super) fn end_run(&mut self) {
        let run = std::mem::take(&mut self.run_made);
        if self.tool.one_step() && run.at == self.revision {
            (1..run.steps).for_each(|_| self.history.join());
        }
    }
}
