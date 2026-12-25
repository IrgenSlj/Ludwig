//! The hand of a command that asks for nothing: it acts on what is selected as soon as that is in hand, or says why not. Join
//! and Restore are two of them; what each does is its function.

use ludwig_book::edit::Edit;
use ludwig_book::model::ItemId;
use ludwig_sketchbook::tool::{Cx, Event, Outcome, Status, Tool};

/// What was made, what is said of it, and how many of the items, from the first on, stay selected.
pub(crate) struct Made {
    pub edits: Vec<Edit>,
    pub said: Option<String>,
    pub stay: usize,
}

pub(crate) type Does = fn(&mut Cx, &[ItemId]) -> Result<Made, &'static str>;

pub(crate) fn tool(does: Does) -> Box<dyn Tool> {
    Box::new(AtOnce { does, items: Vec::new() })
}

struct AtOnce {
    does: Does,
    items: Vec<ItemId>,
}

impl Tool for AtOnce {
    fn on(&mut self, _ev: &Event, _cx: &mut Cx) -> Outcome {
        Outcome::default()
    }

    fn hand(&mut self, items: Vec<ItemId>, cx: &mut Cx) -> Outcome {
        let made = (self.does)(cx, &items);
        self.items = items;
        match made {
            Ok(Made { edits, said, stay }) => {
                self.items.truncate(stay);
                Outcome { said, ..Outcome::done(edits) }
            }
            Err(why) => Outcome { done: true, ..Outcome::refusal(why) },
        }
    }

    fn selection(&self) -> Vec<ItemId> {
        self.items.clone()
    }

    fn status(&self) -> Status {
        Status { selected: self.items.len(), ..Status::default() }
    }

    fn latching(&self) -> bool {
        false
    }

    fn aided(&self) -> bool {
        false
    }
}
