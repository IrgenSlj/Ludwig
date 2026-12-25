//! Restore (V232, G10): a thing that a command made plain is itself again, from its pieces as they are now. What it was is still
//! in the project, as nothing deleted leaves it, so no memory of its own is needed. Each kind of thing says in its own module
//! how its pieces are known and read ([`Again`], listed in [`crate::RESTORES`]); this one only asks them.

use crate::{Command, fields};
use ludwig_book::edit::Edit;
use ludwig_book::json::{Error, Fields, Value};
use ludwig_book::model::{ItemId, Sheet};
use ludwig_ops::table::ludwig;
use ludwig_sketchbook::tool::catalogue::{Call, Entry};
use ludwig_sketchbook::tool::{Cx, Event, Outcome, Status, Tool};

pub(crate) const COMMAND: Command = Command::new(
    "Builds a grid or a copy of a block again from the plain items it was taken apart into, as they lie now; the answer names what no longer fits.",
    Entry::tool(&ludwig::RESTORE, tool, Call::new(call, r#"{"grid":"Old"}"#)),
    &[fields::ITEMS, fields::GRID],
);

const NOTHING: &str = "nothing here was taken apart from a grid or a block, or too little of it is left";

/// The edits that make one thing whole, and what is said: what came back changed and what no longer fits.
pub(crate) type Whole = (Vec<Edit>, String);
/// A kind of thing builds again what some of `items` are pieces of; `None` where they are none of its.
pub(crate) type Again = fn(&mut Cx, &Sheet, &[ItemId]) -> Option<Whole>;

fn again(cx: &mut Cx, items: &[ItemId]) -> Result<Whole, &'static str> {
    let book = cx.book;
    let sheet = book.sheet(cx.sheet).ok_or(NOTHING)?;
    crate::RESTORES.iter().find_map(|kind| kind(cx, sheet, items)).ok_or(NOTHING)
}

/// `{"items": [item id, ...]}`: some of the pieces, or `{"grid": name}`, one that was taken apart or deleted.
fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let read = |f: Fields| Ok::<_, Error>((f.or("items", Vec::<String>::new())?, f.opt::<String>("grid")?));
    let (items, grid) = Fields::of(args).and_then(read).map_err(|e| e.to_string())?;
    let (edits, said) = match grid {
        Some(name) if items.is_empty() => crate::grid::restore::named(cx, &name)?,
        None => again(cx, &items.into_iter().map(ItemId).collect::<Vec<_>>())?,
        Some(_) => return Err("say one: `items`, some of the pieces, or `grid`, by its name".into()),
    };
    cx.notes.push(said);
    Ok(edits)
}

fn tool() -> Box<dyn Tool> {
    Box::new(Restore(Vec::new()))
}

/// Restores what the selection is of as soon as it is in hand.
struct Restore(Vec<ItemId>);

impl Tool for Restore {
    fn on(&mut self, _ev: &Event, _cx: &mut Cx) -> Outcome {
        Outcome::default()
    }

    fn hand(&mut self, items: Vec<ItemId>, cx: &mut Cx) -> Outcome {
        let made = again(cx, &items);
        self.0 = items;
        match made {
            Ok((edits, said)) => {
                self.0.clear();
                Outcome { said: Some(said), ..Outcome::done(edits) }
            }
            Err(why) => Outcome { done: true, ..Outcome::refusal(why) },
        }
    }

    fn selection(&self) -> Vec<ItemId> {
        self.0.clone()
    }

    fn status(&self) -> Status {
        Status { selected: self.0.len(), ..Status::default() }
    }

    fn latching(&self) -> bool {
        false
    }

    fn aided(&self) -> bool {
        false
    }
}
