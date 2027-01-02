//! What every edit is worked out with: the live thing it is about, and the whole next version of it.

use super::index::Index;
use super::{Change, EditError, Stamp, State, bump, fresh};
use crate::layer::{Layer, LayerId};
use crate::model::{Book, Item, ItemId, Meta, Sheet, SheetHead, SheetId};
use crate::off::Mark;
use crate::order::OrderKey;

/// Works out what an edit changes; the book itself is written later. Its edits stand in `heads`, `items` and `named`.
pub(super) struct Writer<'a> {
    pub book: &'a Book,
    pub index: &'a mut Index,
    pub stamp: Stamp,
}

impl<'a> Writer<'a> {
    /// The next version of a thing: `f` makes it from what it was.
    pub fn rewritten<T: Clone>(&self, was: T, state: impl Fn(T) -> State, f: impl FnOnce(&mut T)) -> Change {
        let mut next = was.clone();
        f(&mut next);
        let mut after = state(next);
        bump(after.meta_mut(), self.stamp);
        Change { before: Some(state(was)), after }
    }

    pub fn head(&self, head: &SheetHead, f: impl FnOnce(&mut SheetHead)) -> Change {
        self.rewritten(head.clone(), State::Head, f)
    }

    pub fn item(&self, sheet: &SheetId, item: Item, f: impl FnOnce(&mut Item)) -> Change {
        self.rewritten(item, |i| State::Item(sheet.clone(), i), f)
    }

    /// A new thing's first version, after the last of its kind.
    pub fn first(&self, id: &str, last: Option<&Meta>) -> Result<Meta, EditError> {
        Ok(fresh(id, OrderKey::between(last.map(|m| &m.order), None)?, self.stamp))
    }

    pub fn live_head(&self, id: &SheetId) -> Result<&'a SheetHead, EditError> {
        Ok(&live_sheet(self.book, id)?.head)
    }

    /// An item that may change: neither its sheet, nor its layer, nor it is locked.
    pub fn live_item(&mut self, sheet: &SheetId, id: &ItemId) -> Result<Item, EditError> {
        let s = open_sheet(self.book, sheet)?;
        let item = self.index.find(s, &id.0).map(|at| &s.items[at]);
        let item = item.filter(|i| !i.meta.deleted).ok_or_else(|| EditError::NoItem(id.clone()))?;
        self.book.layer_of(item).map_or(Ok(()), open_layer)?;
        if item.mark.off.locked {
            return Err(EditError::Locked("this".into()));
        }
        Ok(item.clone())
    }

    /// One that may be hidden, locked or freed, whatever is locked.
    fn any_item(&mut self, sheet: &SheetId, id: &ItemId) -> Result<Item, EditError> {
        let s = live_sheet(self.book, sheet)?;
        let item = self.index.find(s, &id.0).map(|at| &s.items[at]).filter(|i| !i.meta.deleted);
        item.cloned().ok_or_else(|| EditError::NoItem(id.clone()))
    }

    pub fn mark_item(&mut self, sheet: &SheetId, id: &ItemId, mark: Mark) -> Result<Change, EditError> {
        let item = self.any_item(sheet, id)?;
        let mark = mark.over(&item.mark);
        Ok(self.item(sheet, item, |i| i.mark = mark))
    }
}

/// The change that makes a thing that was not there.
pub(super) fn made(after: State) -> Change {
    Change { before: None, after }
}

/// Refuses an id that is `taken`; deleted things keep theirs.
pub(super) fn free(taken: bool, id: &str) -> Result<(), EditError> {
    if taken { Err(EditError::Exists(id.to_owned())) } else { Ok(()) }
}

pub(super) fn live_sheet<'a>(book: &'a Book, id: &SheetId) -> Result<&'a Sheet, EditError> {
    book.sheet(id).filter(|s| !s.head.meta.deleted).ok_or_else(|| EditError::NoSheet(id.clone()))
}

/// A live sheet whose items may change.
pub(super) fn open_sheet<'a>(book: &'a Book, id: &SheetId) -> Result<&'a Sheet, EditError> {
    let s = live_sheet(book, id)?;
    if s.head.locked { Err(EditError::Locked(s.head.name.clone())) } else { Ok(s) }
}

pub(super) fn live_layer<'a>(book: &'a Book, id: &LayerId) -> Result<&'a Layer, EditError> {
    book.layer(id).filter(|l| !l.meta.deleted).ok_or_else(|| EditError::NoLayer(id.clone()))
}

/// A layer whose items may change.
pub(super) fn open_layer(layer: &Layer) -> Result<(), EditError> {
    if layer.def.locked { Err(EditError::Locked(layer.def.name.clone())) } else { Ok(()) }
}

pub(super) fn top(sheet: &Sheet) -> Result<OrderKey, EditError> {
    Ok(OrderKey::between(sheet.items.last().map(|i| &i.meta.order), None)?)
}

/// Under all there is on a sheet.
pub(super) fn bottom(sheet: &Sheet) -> Result<OrderKey, EditError> {
    Ok(OrderKey::between(None, sheet.items.first().map(|i| &i.meta.order))?)
}
