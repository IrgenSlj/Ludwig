//! Which views of the solids are in sight where some drawings are: a window has an engine cut those, and no other until it is opened.

use crate::model::{Body, Book, Item, Sheet, SheetId};
use crate::section;

/// The views that are seen while `open` are: they themselves, what shows with them, and what is placed on any of these, the first first.
/// Then those from whose lines a solid is made, or a walk goes along one: what follows from the lines is seen wherever the solids are.
pub fn views<'a>(book: &'a Book, open: impl IntoIterator<Item = &'a SheetId>) -> Vec<SheetId> {
    let mut seen = Vec::new();
    for id in open {
        see(&mut seen, book.sheet(id).into_iter().chain(book.shown(id)));
    }
    let placed = |item: &'a Item| if let Body::View(view) = &item.body { book.sheet(&view.of) } else { None };
    let mut at = 0;
    while let Some(sheet) = seen.get(at).copied() {
        see(&mut seen, sheet.live().filter_map(placed));
        at += 1;
    }
    let of_parts =
        book.parts.iter().filter(|p| !p.meta.deleted).flat_map(|p| p.def.drawn().map(|line| (&p.def.of, line)));
    let of_walks = book.live_eyes().filter_map(|e| e.def.walk.as_ref()?.by.line());
    let of_cuts = of_parts.chain(of_walks).filter(|(_, line)| section::is_of_cut(&line.0));
    see(&mut seen, of_cuts.filter_map(|(on, _)| book.sheet(on)));
    seen.into_iter().filter(|s| !s.head.meta.deleted && section::follows(s)).map(Sheet::id).collect()
}

/// Puts those after the others that are not there yet.
fn see<'a>(seen: &mut Vec<&'a Sheet>, sheets: impl Iterator<Item = &'a Sheet>) {
    for sheet in sheets {
        if !seen.iter().any(|s| std::ptr::eq(*s, sheet)) {
            seen.push(sheet);
        }
    }
}
