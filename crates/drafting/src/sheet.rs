//! The sheet by call: shown or hidden, locked, moved in the stack, or deleted. By hand all of it is in the list of
//! sheets.

use crate::{Command, fields};
use ludwig_book::edit::Edit;
use ludwig_book::gone;
use ludwig_book::json::{Error, Fields, Value};
use ludwig_book::model::SheetId;
use ludwig_book::placed;
use ludwig_ops::table::ludwig;
use ludwig_sketchbook::tool::Cx;
use ludwig_sketchbook::tool::catalogue::{Call, Entry};

pub(crate) const COMMAND: Command = Command::new(
    "Hides, locks, files, moves a sheet; on a yes deletes it.",
    Entry::program(&ludwig::SHEET, Call::new(call, r#"{"locked":true}"#)),
    &[
        fields::HIDDEN,
        fields::LOCKED,
        fields::FOLDER,
        (
            "over",
            r#"{"type":"string","description":"The id of the sheet it goes just above in the stack; empty for the bottom."}"#,
        ),
        fields::REMOVE,
    ],
);

/// `{"hidden", "locked", "folder", "over": id}`, each as it was when left out; or `{"remove": true}` alone.
fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let read = || {
        let f = Fields::of(args)?;
        let (over, folder) = (f.opt::<String>("over")?, f.opt::<String>("folder")?);
        Ok((f.opt::<bool>("hidden")?, f.opt::<bool>("locked")?, over, folder, f.or("remove", false)?))
    };
    let (hidden, locked, over, folder, remove) = read().map_err(|e: Error| e.to_string())?;
    let head = cx.active().ok_or("no sheet is open")?.head.clone();
    let sheet = cx.sheet.clone();
    let others: Vec<SheetId> =
        cx.book.sheets.iter().filter(|s| placed::listed(s)).map(|s| s.id()).filter(|id| *id != sheet).collect();
    if remove {
        if hidden.is_some() || locked.is_some() || over.is_some() || folder.is_some() {
            return Err("`remove` is given alone".into());
        }
        if others.is_empty() {
            return Err("a book keeps at least one sheet".into());
        }
        let edits = gone::drawing(cx.book, &sheet).map_err(|why| why.to_string())?;
        let kept = gone::made_on(cx.book, &sheet).next().map_or("", |_| "; the solids drawn on it stay");
        cx.notes.push(format!("deletes the sheet {} and all that is on it{kept}", head.name));
        return Ok(edits);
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
    if let Some(folder) = folder {
        let folder = Some(folder.trim().to_owned()).filter(|name| !name.is_empty());
        if folder != head.folder {
            edits.push(Edit::FileSheet { sheet: sheet.clone(), folder });
        }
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
