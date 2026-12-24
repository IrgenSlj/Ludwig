//! The sheet by call (PLAN X9): shown or hidden, locked, moved in the stack, or deleted. By hand all of it is in the list of
//! sheets.

use crate::{Command, fields};
use ludwig_book::edit::Edit;
use ludwig_book::json::{Error, Fields, Value};
use ludwig_book::model::SheetId;
use ludwig_ops::table::ludwig;
use ludwig_sketchbook::tool::Cx;
use ludwig_sketchbook::tool::catalogue::{Call, Entry};

pub(crate) const COMMAND: Command = Command::new(
    "Hides, locks or moves the sheet in the stack; deletes it on the person's yes.",
    Entry::program(&ludwig::SHEET, Call::new(call, r#"{"locked":true}"#)),
    &[
        fields::HIDDEN,
        fields::LOCKED,
        (
            "over",
            r#"{"type":"string","description":"The id of the sheet it goes just above in the stack; empty for the bottom."}"#,
        ),
        fields::REMOVE,
    ],
);

/// `{"hidden", "locked", "over": id}`, each as it was when left out; or `{"remove": true}` alone.
fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let read = || {
        let f = Fields::of(args)?;
        Ok((f.opt::<bool>("hidden")?, f.opt::<bool>("locked")?, f.opt::<String>("over")?, f.or("remove", false)?))
    };
    let (hidden, locked, over, remove) = read().map_err(|e: Error| e.to_string())?;
    let head = cx.active().ok_or("no sheet is open")?.head.clone();
    let sheet = cx.sheet.clone();
    let others: Vec<SheetId> =
        cx.book.sheets.iter().filter(|s| !s.head.meta.deleted).map(|s| s.id()).filter(|id| *id != sheet).collect();
    if remove {
        if hidden.is_some() || locked.is_some() || over.is_some() {
            return Err("`remove` is given alone".into());
        }
        if others.is_empty() {
            return Err("a book keeps at least one sheet".into());
        }
        cx.notes.push(format!("deletes the sheet {} and all that is on it", head.name));
        return Ok(vec![Edit::DeleteSheet { sheet }]);
    }
    let mut edits = Vec::new();
    let now = (hidden.unwrap_or(head.hidden), locked.unwrap_or(head.locked));
    if now != (head.hidden, head.locked) {
        let word =
            |is: bool, was: bool, on: &'static str, off: &'static str| (is != was).then_some(if is { on } else { off });
        let said = [word(now.0, head.hidden, "hides", "shows"), word(now.1, head.locked, "locks", "unlocks")];
        cx.notes.extend(said.into_iter().flatten().map(|does| format!("{does} the sheet {}", head.name)));
        edits.push(Edit::SheetState { sheet: sheet.clone(), hidden: now.0, locked: now.1, opacity: head.opacity });
    }
    if let Some(over) = over {
        let above = (!over.is_empty()).then_some(SheetId(over));
        if let Some(id) = above.as_ref().filter(|id| !others.contains(id)) {
            return Err(format!("`over`: {} is no other sheet of this book", id.0));
        }
        cx.notes.push(format!("moves the sheet {} in the stack", head.name));
        edits.push(Edit::MoveSheet { sheet, above });
    }
    Ok(edits)
}
