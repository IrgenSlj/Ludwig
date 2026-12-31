//! Restore (V232, G10): a thing that a command made plain is itself again, from its pieces as they are now. What it was is still
//! in the project, as nothing deleted leaves it, so no memory of its own is needed. Each kind of thing says in its own module
//! how its pieces are known and read ([`Again`], listed in [`crate::RESTORES`]); this one only asks them. The last of them guesses a
//! grid from lines that never were one (V402).

use crate::at_once::{self, Made};
use crate::{Command, fields};
use ludwig_book::edit::Edit;
use ludwig_book::json::{Error, Fields, Value};
use ludwig_book::model::{ItemId, Sheet};
use ludwig_ops::table::ludwig;
use ludwig_sketchbook::tool::catalogue::{Call, Entry};
use ludwig_sketchbook::tool::{Cx, Tool};

pub(crate) const COMMAND: Command = Command::new(
    "Builds a grid or block copy again from its pieces or lines.",
    Entry::tool(&ludwig::RESTORE, tool, Call::new(call, r#"{"grid":"Old"}"#)),
    &[fields::ITEMS, fields::GRID],
);

const NOTHING: &str = "nothing here was taken apart from a grid or a block, and a grid is guessed from three straight lines or more, square to each other";

/// The edits that make one thing whole, and what is said: what came back changed and what no longer fits.
type Whole = (Vec<Edit>, String);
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
    at_once::tool(|cx, items| again(cx, items).map(|(edits, said)| Made { edits, said: Some(said), stay: 0 }))
}
