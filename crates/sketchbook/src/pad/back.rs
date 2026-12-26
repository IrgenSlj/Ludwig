//! "Back to before this" (N3.8e): the person has a step of a program taken back with all that came after it. It is asked first,
//! as a program's own proposal is: what would go is faded on the drawing, and the question says how many steps are the person's.
//! A yes takes them back as one step more, so one undo brings all of it again.

use super::agent::{Said, Stand};
use super::call::Proposal;
use super::{Pad, PadError};
use crate::tool::catalogue::LUDWIG;
use ludwig_book::card::joined;
use ludwig_book::edit::{self, Stamp};
use ludwig_book::model::Book;

/// A step that a program made, or that took others back, by its place among those that can be undone.
#[derive(Clone, Debug)]
pub(super) struct Mark {
    proposal: String,
    at: usize,
    /// It took back all steps from here on.
    to: Option<usize>,
}

impl Pad {
    /// A step comes next: what was undone before it can never come again.
    pub(super) fn marks_end(&mut self) {
        let end = self.history.depth();
        self.marks.retain(|m| m.at < end);
    }

    /// The step at `at` is the proposal's, if it changed anything.
    pub(super) fn mark(&mut self, proposal: &str, at: usize, to: Option<usize>) {
        if self.history.depth() > at {
            self.marks.push(Mark { proposal: proposal.to_owned(), at, to });
        }
    }

    /// Whether the step at `at` is in the drawing: not undone, nor taken back by a later one.
    fn stands_at(&self, at: usize) -> bool {
        let end = self.history.depth();
        let back = |m: &Mark| m.at < end && m.to.is_some_and(|to| (to..m.at).contains(&at));
        at < end && !self.marks.iter().any(back)
    }

    /// Where the step of `proposal` is, if it can be taken back.
    pub(super) fn step_of(&self, proposal: &str) -> Option<usize> {
        // The pad alone has no program beside it: so its module leaves this out.
        if !LUDWIG {
            return None;
        }
        let mark = self.marks.iter().rev().find(|m| m.proposal == proposal && m.to.is_none())?;
        Some(mark.at).filter(|at| self.stands_at(*at))
    }

    /// The book as it was before the step at `to`.
    pub(super) fn before(&self, to: usize) -> Book {
        let (mut copy, mut history) = (self.book.clone(), self.history.clone());
        edit::back(&mut copy, &mut history, to, Stamp { nonce: 0, at_ms: 0 });
        copy
    }

    /// Asks the person whether all goes back to before the step of `proposal`.
    pub(super) fn ask_back(&mut self, proposal: &str, to: usize) -> Result<(), PadError> {
        let id = self.next_proposal()?;
        let Some(step) = self.said.iter().find(|s| s.proposal == proposal) else { return Ok(()) };
        // Cut by bytes a text brings the table of what can be printed into the module.
        let words: Vec<&str> = step.summary.split_whitespace().collect();
        let end = words.iter().position(|w| w.ends_with(':')).map_or(words.len(), |at| at + 1);
        let (on, name) = (step.on.clone(), joined(words.get(..end).unwrap_or_default(), " "));
        // One that took others back is nobody's drawing.
        let took = |at: usize| self.marks.iter().any(|m| m.at == at && m.to.is_some());
        let steps: Vec<_> = (to..self.history.depth()).filter(|at| self.stands_at(*at) && !took(*at)).collect();
        let yours = steps.iter().filter(|at| !self.marks.iter().any(|m| m.at == **at)).count();
        let summary = told(&name, steps.len(), yours);
        let mut back = Proposal::back(id.clone(), self.revision);
        back.to = Some(to);
        self.proposal = Some(back);
        self.list(Said {
            proposal: id,
            summary,
            ok: true,
            asks: true,
            deletes: false,
            stand: Stand::Open,
            words: String::new(),
            on,
            yours: true,
            back: false,
        });
        Ok(())
    }

    /// Takes back all from the step at `to` on.
    pub(super) fn go_back(&mut self, to: usize) {
        let stamp = self.stamp();
        self.marks_end();
        edit::back(&mut self.book, &mut self.history, to, stamp);
        self.cut_again(stamp);
        self.book_changed();
        self.scene.sync(&self.book, &self.sheet, &mut self.cache);
        self.changed.chrome = true;
    }
}

fn told(name: &str, steps: usize, yours: usize) -> String {
    let yours = match yours {
        0 => String::new(),
        1 => ", 1 of them yours".into(),
        n => format!(", {n} of them yours"),
    };
    format!("Back to before {name} takes back {steps} step{}{yours}.", if steps == 1 { "" } else { "s" })
}
