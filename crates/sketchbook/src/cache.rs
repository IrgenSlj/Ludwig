//! Derived geometry of every item, cached by sheet, item id and state.
//!
//! The pad owns one [`Cache`]. Tools read it for hit tests (the eraser), the scene reads it for painting, so an
//! outline is traced once per item state however many readers want it. An entry is rebuilt when the item's version
//! or nonce differs from the one it was built for: every edit, undo and merge changes one of them.

use std::collections::BTreeMap;

use crate::hit::{Bounds, Shape};
use crate::model::{Item, SheetId};
use crate::outline::Node;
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
        let line: &[Node] = match &shape {
            Shape::Line(nodes) => nodes,
            _ => &[],
        };
        let parts = paint::item(item, line);
        Self { version: item.meta.version, nonce: item.meta.nonce, shape, bounds, parts }
    }

    fn is_for(&self, item: &Item) -> bool {
        self.version == item.meta.version && self.nonce == item.meta.nonce
    }
}

/// Derived geometry for the items of a book, by sheet id and then item id.
#[derive(Clone, Debug, Default)]
pub struct Cache {
    map: BTreeMap<String, BTreeMap<String, Derived>>,
}

impl Cache {
    /// The derived geometry of `item` on `sheet`, built now if it is missing or stale. Looks up by borrowed ids,
    /// so a hit allocates nothing.
    pub fn get(&mut self, sheet: &SheetId, item: &Item) -> &Derived {
        if !self.map.contains_key(&sheet.0) {
            self.map.insert(sheet.0.clone(), BTreeMap::new());
        }
        let items = self.map.get_mut(&sheet.0).expect("inserted above");
        if !items.get(&item.meta.id).is_some_and(|d| d.is_for(item)) {
            items.insert(item.meta.id.clone(), Derived::of(item));
        }
        &items[&item.meta.id]
    }

    /// Forgets everything not kept by `keep` (deleted items, removed sheets).
    pub fn retain(&mut self, mut keep: impl FnMut(&str, &str) -> bool) {
        for (s, items) in &mut self.map {
            items.retain(|i, _| keep(s, i));
        }
        self.map.retain(|_, items| !items.is_empty());
    }

    pub fn len(&self) -> usize {
        self.map.values().map(BTreeMap::len).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }
}
