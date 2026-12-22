//! Derived geometry of every item, cached by sheet, item id and state.
//!
//! The pad owns one [`Cache`]. Tools read it for hit tests (the eraser), the scene reads it for painting, so an
//! outline is traced once per item state however many readers want it. An entry is rebuilt when the item's version
//! or nonce differs from the one it was built for: every edit, undo and merge changes one of them.

use crate::hit::{Bounds, Shape};
use crate::keyed::Keyed;
use crate::model::{Item, SheetId};
use crate::paint::{self, Part};

/// What is derived from one state of an item.
#[derive(Clone, Debug)]
pub struct Derived {
    pub version: u32,
    pub nonce: u32,
    pub shape: Shape,
    /// The shape's box, grown by its ink; `None` for an empty item.
    pub bounds: Option<Bounds>,
    pub parts: Vec<Part>,
}

impl Derived {
    pub fn of(item: &Item) -> Self {
        let shape = Shape::of(item);
        let bounds = shape.bounds();
        let parts = match &shape {
            Shape::Line(nodes) => paint::item(item, nodes),
            Shape::Stretches(all) => paint::stretches(all, item.pen()),
            _ => paint::item(item, &[]),
        };
        Self { version: item.meta.version, nonce: item.meta.nonce, shape, bounds, parts }
    }

    fn is_for(&self, item: &Item) -> bool {
        self.version == item.meta.version && self.nonce == item.meta.nonce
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
    pub fn get(&mut self, sheet: &SheetId, item: &Item) -> &Derived {
        let items = self.map.get_or_insert_with(sheet.0.as_str(), || (sheet.0.clone(), Keyed::new()));
        let id = item.meta.id.as_str();
        let d = items.get_or_insert_with(id, || (id.to_string(), Derived::of(item)));
        if !d.is_for(item) {
            *d = Derived::of(item);
        }
        d
    }

    /// Builds what is missing or stale for `items` of `sheet` in one go: new entries are sorted in once.
    pub fn fill<'a>(&mut self, sheet: &SheetId, items: impl IntoIterator<Item = &'a Item>) {
        let map = self.map.get_or_insert_with(sheet.0.as_str(), || (sheet.0.clone(), Keyed::new()));
        let mut fresh = Vec::new();
        for item in items {
            match map.get_mut(item.meta.id.as_str()) {
                Some(d) if d.is_for(item) => {}
                Some(d) => *d = Derived::of(item),
                None => fresh.push((item.meta.id.clone(), Derived::of(item))),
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
