//! Derived geometry of every item, cached by sheet, item id and state.
//!
//! The pad owns one [`Cache`]. Tools read it for hit tests (the eraser), the scene reads it for painting, so an
//! outline is traced once per item state however many readers want it. An entry is rebuilt when the item's version
//! or nonce differs from the one it was built for: every edit, undo and merge changes one of them. A placed view is
//! rebuilt too when the figure it shows changes, which leaves the view's own version alone.

use crate::hit::{Bounds, Shape};
use crate::keyed::Keyed;
use crate::model::{Body, Book, Item, SheetId};
use crate::paint::{self, Part};
use crate::placed;

/// What is derived from one state of an item.
#[derive(Clone, Debug)]
pub struct Derived {
    pub version: u32,
    pub nonce: u32,
    /// The state of the layer, and of the figure a view was built from ([`placed::seen`]).
    pub seen: u64,
    pub shape: Shape,
    /// The shape's box, grown by its ink; `None` for an empty item.
    pub bounds: Option<Bounds>,
    pub parts: Vec<Part>,
}

impl Derived {
    pub fn of(book: &Book, item: &Item) -> Self {
        let drawn = book.dressed(item);
        let shape = if book.hides(item) { Shape::Seen(Vec::new()) } else { Shape::of(book, &drawn) };
        let bounds = shape.bounds();
        let parts = match (&item.body, &shape) {
            _ if book.hides(item) => Vec::new(),
            (Body::View(view), _) => placed::parts(book, view, item.place, drawn.pen(), None),
            (_, Shape::Line(nodes)) => paint::item(&drawn, nodes),
            (_, Shape::Stretches(all)) => paint::stretches(all, drawn.pen()),
            _ => paint::item(&drawn, &[]),
        };
        Self {
            version: item.meta.version,
            nonce: item.meta.nonce,
            seen: placed::seen(book, item),
            shape,
            bounds,
            parts,
        }
    }

    fn is_for(&self, book: &Book, item: &Item) -> bool {
        (self.version, self.nonce) == (item.meta.version, item.meta.nonce) && self.seen == placed::seen(book, item)
    }
}

/// Derived geometry for the items of a book, by sheet id and then item id.
#[derive(Clone, Debug, Default)]
pub struct Cache {
    map: Keyed<String, Keyed<String, Derived>>,
}

impl Cache {
    /// The derived geometry of `item` on `sheet`, built now if it is missing or stale. Looks up by borrowed ids,
    /// so a hit allocates nothing.
    pub fn get(&mut self, book: &Book, sheet: &SheetId, item: &Item) -> &Derived {
        let items = self.map.get_or_insert_with(sheet.0.as_str(), || (sheet.0.clone(), Keyed::new()));
        let id = item.meta.id.as_str();
        let d = items.get_or_insert_with(id, || (id.to_string(), Derived::of(book, item)));
        if !d.is_for(book, item) {
            *d = Derived::of(book, item);
        }
        d
    }

    /// Builds what is missing or stale for `items` of `sheet` in one go: new entries are sorted in once.
    pub fn fill<'a>(&mut self, book: &Book, sheet: &SheetId, items: impl IntoIterator<Item = &'a Item>) {
        let map = self.map.get_or_insert_with(sheet.0.as_str(), || (sheet.0.clone(), Keyed::new()));
        let mut fresh = Vec::new();
        for item in items {
            match map.get_mut(item.meta.id.as_str()) {
                Some(d) if d.is_for(book, item) => {}
                Some(d) => *d = Derived::of(book, item),
                None => fresh.push((item.meta.id.clone(), Derived::of(book, item))),
            }
        }
        map.extend(fresh);
    }

    /// Forgets everything not kept by `keep` (deleted items, removed sheets).
    pub fn retain(&mut self, mut keep: impl FnMut(&str, &str) -> bool) {
        for (s, items) in self.map.iter_mut() {
            items.retain(|i, _| keep(s, i));
        }
        self.map.retain(|_, items| !items.is_empty());
    }

    pub fn len(&self) -> usize {
        self.map.values().map(Keyed::len).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }
}
