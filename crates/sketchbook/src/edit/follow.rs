//! What a batch changes beyond its edits, in the same undo step: a measured dimension's number, measured again where
//! its points, its place or its sheet's scale changed (M12, DECISIONS "A dimension is one body: points with their
//! constructions, followed in the writer").

use super::{Change, Stamp, State, bump};
use crate::model::{Body, Book, Dimension, Item, Sheet, SheetId};

/// The changes that follow from `done`, against the book as `done` left it.
pub(super) fn follow(book: &Book, done: &[Change], stamp: Stamp) -> Vec<Change> {
    // Each item at most once: those the batch changed, and every item of a sheet whose scale it changed.
    let mut touched: Vec<(SheetId, String)> = Vec::new();
    let mut touch = |sheet: &SheetId, id: &str| {
        if !touched.iter().any(|(s, i)| s == sheet && i == id) {
            touched.push((sheet.clone(), id.to_owned()));
        }
    };
    for c in done {
        match (&c.before, &c.after) {
            (_, State::Item(sheet, item)) => touch(sheet, &item.meta.id),
            (Some(State::Head(was)), State::Head(head)) if was.anchor != head.anchor => {
                let sheet = SheetId(head.meta.id.clone());
                for item in book.sheet(&sheet).map(Sheet::live).into_iter().flatten() {
                    touch(&sheet, &item.meta.id);
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    for (sheet_id, id) in touched {
        let Some(sheet) = book.sheet(&sheet_id) else { continue };
        let Some(item) = sheet.items.iter().find(|i| i.meta.id == id && !i.meta.deleted) else { continue };
        if let Some(after) = remeasured(sheet, item, stamp) {
            out.push(Change {
                before: Some(State::Item(sheet_id, item.clone())),
                after: State::Item(after.0, after.1),
            });
        }
    }
    out
}

/// The item with its number measured again, if it is a measured dimension whose number reads otherwise now.
fn remeasured(sheet: &Sheet, item: &Item, stamp: Stamp) -> Option<(SheetId, Item)> {
    let Body::Dimension(d) = &item.body else { return None };
    let text = d.placed(&item.place).measured(&sheet.head.anchor)?;
    if text == d.text {
        return None;
    }
    let mut item = item.clone();
    item.body = Body::Dimension(Dimension { text, ..d.clone() });
    bump(&mut item.meta, stamp);
    Some((SheetId(sheet.head.meta.id.clone()), item))
}
