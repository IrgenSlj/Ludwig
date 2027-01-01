//! Derived geometry of every item, cached by sheet, item id and state.
//!
//! The pad owns one [`Cache`]. Tools read it for hit tests (the eraser), the scene reads it for painting, so an
//! outline is traced once per item state however many readers want it. An entry is rebuilt when the item's version
//! or nonce differs from the one it was built for: every edit, undo and merge changes one of them. A placed view is
//! rebuilt too when the figure it shows changes, which leaves the view's own version alone, and so is everything on a
//! sheet whose print look changes.

use crate::dry;
use crate::hit::{Bounds, Shape};
use crate::keyed::Keyed;
use crate::model::{Body, Book, Item, SheetId};
use crate::paint::{self, Geom, Part};
use crate::placed;
use crate::prints::Print;
use crate::veil;

/// What is derived from one state of an item.
#[derive(Clone, Debug)]
pub struct Derived {
    pub version: u32,
    pub nonce: u32,
    /// The state of the layer, of the look the sheet prints in, and of the figure a view was built from ([`placed::seen`]).
    pub seen: u64,
    pub shape: Shape,
    /// The shape's box, grown by its ink; `None` for an empty item.
    pub bounds: Option<Bounds>,
    pub parts: Vec<Part>,
}

impl Derived {
    /// `item` in the colours it is drawn in.
    pub fn of(book: &Book, item: &Item) -> Self {
        Self::on(book, None, item)
    }

    /// `item` as it shows on a sheet that prints in `print`.
    pub fn on(book: &Book, print: Option<&Print>, item: &Item) -> Self {
        let drawn = book.dressed(item, print);
        let (shape, mut parts) = match &item.body {
            _ if book.hides(item) => (Shape::Seen(Vec::new()), Vec::new()),
            Body::View(view) => {
                (Shape::of(book, &drawn), placed::parts(book, print, view, item.place, drawn.pen(), &[]))
            }
            _ if item.veil.is_some() => veiled(book, drawn.into_owned()),
            _ => one(book, &drawn),
        };
        let bounds = shape.bounds();
        if book.fades(item) {
            paint::faint(&mut parts);
        }
        if let Body::Stroke(stroke) = &item.body {
            dry::begin(&mut parts, stroke.began);
        }
        dry::lie_on(&mut parts, item.on.as_ref().map(|on| &on.layer));
        Self {
            version: item.meta.version,
            nonce: item.meta.nonce,
            seen: placed::seen(book, print, item),
            shape,
            bounds,
            parts,
        }
    }

    /// The box to zoom to or to frame it by; `None` for an empty item and for a line without end.
    pub fn extent(&self) -> Option<Bounds> {
        self.bounds.filter(|_| !self.endless())
    }

    pub fn endless(&self) -> bool {
        self.parts.iter().any(|p| matches!(p.geom, Geom::Endless { .. }))
    }

    fn is_for(&self, book: &Book, print: Option<&Print>, item: &Item) -> bool {
        (self.version, self.nonce) == (item.meta.version, item.meta.nonce)
            && self.seen == placed::seen(book, print, item)
    }
}

/// Where a hand reaches `item`: what of it is drawn.
pub(crate) fn in_sight(book: &Book, item: &Item) -> Shape {
    if item.veil.is_some() { veiled(book, item.clone()).0 } else { Shape::of(book, item) }
}

fn one(book: &Book, item: &Item) -> (Shape, Vec<Part>) {
    let shape = Shape::of(book, item);
    let parts = match &shape {
        Shape::Line(nodes) => paint::item(item, nodes),
        Shape::Stretches(all) => paint::stretches(all, item.pen()),
        _ => paint::item(item, &[]),
    };
    (shape, parts)
}

/// A line of which the solids hide a part. What is left of a freehand one is its stretches, as where it crossed papers.
fn veiled(book: &Book, item: Item) -> (Shape, Vec<Part>) {
    let all: Vec<(Shape, Vec<Part>)> = veil::shown(item).iter().map(|item| one(book, item)).collect();
    let (shapes, parts): (Vec<Shape>, Vec<Vec<Part>>) = all.into_iter().unzip();
    let mut kept = Vec::new();
    let mut others = Vec::new();
    for shape in shapes {
        match shape {
            Shape::Stretches(all) => kept.extend(all),
            shape => others.extend(shape.bounds().map(|b| (b, shape))),
        }
    }
    let shape = if kept.is_empty() { Shape::Seen(others) } else { Shape::Stretches(kept) };
    (shape, parts.concat())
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
        let (id, print) = (item.meta.id.as_str(), book.print_on(sheet));
        let d = items.get_or_insert_with(id, || (id.to_string(), Derived::on(book, print, item)));
        if !d.is_for(book, print, item) {
            *d = Derived::on(book, print, item);
        }
        d
    }

    /// Builds what is missing or stale for `items` of `sheet` in one go: new entries are sorted in once.
    pub fn fill<'a>(&mut self, book: &Book, sheet: &SheetId, items: impl IntoIterator<Item = &'a Item>) {
        let map = self.map.get_or_insert_with(sheet.0.as_str(), || (sheet.0.clone(), Keyed::new()));
        let (mut fresh, print) = (Vec::new(), book.print_on(sheet));
        for item in items {
            match map.get_mut(item.meta.id.as_str()) {
                Some(d) if d.is_for(book, print, item) => {}
                Some(d) => *d = Derived::on(book, print, item),
                None => fresh.push((item.meta.id.clone(), Derived::on(book, print, item))),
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
