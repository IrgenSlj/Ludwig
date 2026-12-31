//! Which lines are a solid's own (V415): what was made in one step with it, as the foot of a box is, or is that of a solid it shares
//! the line with. They go when the last of these solids goes ([`crate::gone::delete`]); a line that was there before stays.
//! The book notes it as a solid is written, so no command and no copy has to.

use super::index::Index;
use super::writer::Writer;
use crate::model::{Book, ItemId, Meta};
use crate::part::{Definition, PartId};

/// Whether both were made in one step, and neither was changed since.
fn together(a: &Meta, b: &Meta) -> bool {
    a.version == 1 && b.version == 1 && a.nonce == b.nonce && a.at_ms == b.at_ms
}

impl Writer<'_> {
    /// The lines that are the own of the solid `id` once it is made as `def` says.
    pub fn own(&mut self, id: &PartId, def: &Definition) -> Vec<ItemId> {
        let book = self.book;
        let was = book.part(id);
        let Some(sheet) = book.sheet(&def.of) else { return Vec::new() };
        let shared = |line: &ItemId| book.parts.iter().any(|p| p.def.of == def.of && p.own.contains(line));
        let mut own: Vec<ItemId> = Vec::new();
        for line in def.drawn() {
            let is = match was.filter(|p| p.def.of == def.of && p.def.drawn().any(|l| l == line)) {
                Some(part) => part.own.contains(line),
                None => {
                    let made = self.index.find(sheet, &line.0).map(|at| &sheet.items[at].meta);
                    let now = |m: &Meta| (m.version, m.nonce, m.at_ms) == (1, self.stamp.nonce, self.stamp.at_ms);
                    made.is_some_and(now) || shared(line)
                }
            };
            if is && !own.contains(line) {
                own.push(line.clone());
            }
        }
        own
    }
}

/// A book saved before has no such list. The lines are known there that were made with their solid, while neither was changed.
pub(crate) fn recall(book: &mut Book) {
    let mut index = Index::default();
    let sheets = &book.sheets;
    for part in book.parts.iter_mut().filter(|p| p.own.is_empty() && p.meta.version == 1) {
        let Some(sheet) = sheets.iter().find(|s| s.head.meta.id == part.def.of.0) else { continue };
        let mut own: Vec<ItemId> = Vec::new();
        for line in part.def.drawn().filter(|line| !own.contains(line)).cloned().collect::<Vec<_>>() {
            if index.find(sheet, &line.0).is_some_and(|at| together(&sheet.items[at].meta, &part.meta)) {
                own.push(line);
            }
        }
        part.own = own;
    }
}
