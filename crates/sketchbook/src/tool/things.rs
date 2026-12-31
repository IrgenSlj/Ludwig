//! What is picked: things of the drawing in hand and solids, in one set, whichever view they were picked in (V412).

use ludwig_book::extent;
use ludwig_book::hit::Bounds;
use ludwig_book::model::{Anchor, Book, ItemId, PartId, SheetId};
use ludwig_book::places::PlaceId;
use ludwig_book::section;

/// A solid, at one of its places or whole.
pub type Spot = (PartId, Option<PlaceId>);

/// The items lie on the sheet in hand; the solids are of the project, so they stay from sheet to sheet.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Things {
    pub items: Vec<ItemId>,
    pub solids: Vec<Spot>,
}

impl Things {
    pub fn len(&self) -> usize {
        self.items.len() + self.solids.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Whether the solid goes with these, by itself or with all of its places.
    pub fn has(&self, (part, place): &Spot) -> bool {
        self.solids.iter().any(|(p, at)| p == part && (at.is_none() || at == place))
    }

    /// Without those that are in `other`.
    pub(crate) fn less(mut self, other: &Self) -> Self {
        self.items.retain(|id| !other.items.contains(id));
        self.solids.retain(|spot| !other.has(spot));
        self
    }

    pub(crate) fn add(&mut self, more: Self) {
        for id in more.items {
            if !self.items.contains(&id) {
                self.items.push(id);
            }
        }
        for spot in more.solids {
            if !self.solids.contains(&spot) {
                // One that was held whole narrows to the place that is picked.
                self.solids.retain(|(part, at)| *part != spot.0 || at.is_some() && spot.1.is_some());
                self.solids.push(spot);
            }
        }
    }

    /// With the solid in place of each line that shows it: what is drawn of the solids in a section or an elevation is theirs, so
    /// what is done to it there is done to them (V412).
    pub(crate) fn of_model(self, book: &Book, sheet: &SheetId) -> Self {
        let Some(on) = book.sheet(sheet) else { return self };
        let mut all = Self { items: Vec::new(), solids: self.solids };
        for id in self.items {
            match on.item(&id).and_then(|i| section::solid_of(on, i)) {
                Some((part, place)) => all.add(Self { items: Vec::new(), solids: vec![(part, Some(place))] }),
                None => all.items.push(id),
            }
        }
        all
    }

    /// These in place of what there is, or with `more` beside it; with that, all of them once more are let go.
    pub(crate) fn takes(&mut self, those: Self, more: bool) {
        let held = |own: &Self| {
            those.items.iter().all(|id| own.items.contains(id)) && those.solids.iter().all(|s| own.solids.contains(s))
        };
        if !more {
            *self = those;
        } else if held(self) {
            self.items.retain(|id| !those.items.contains(id));
            self.solids.retain(|spot| !those.solids.contains(spot));
        } else {
            self.add(those);
        }
    }

    /// Lets go what is not there any more.
    pub(crate) fn prune(&mut self, book: &Book, sheet: &SheetId) {
        let sheet = book.sheet(sheet);
        self.items.retain(|id| sheet.and_then(|s| s.item(id)).is_some_and(|i| !i.meta.deleted));
        self.solids.retain(|(part, place)| {
            let part = book.part(part).filter(|p| !p.meta.deleted);
            part.is_some_and(|p| place.is_none_or(|at| p.def.places.find(at).is_some()))
        });
    }

    /// The outlines on this sheet of the solids that are held in all of their places: on the drawing such a solid is its outline.
    pub(crate) fn outlines(&self, book: &Book, sheet: &SheetId) -> Vec<ItemId> {
        let whole = self.solids.iter().filter_map(|(part, place)| {
            let def = &book.part(part)?.def;
            let all = def.places.iter().all(|p| self.has(&(part.clone(), Some(p.id))));
            (def.of == *sheet && (place.is_none() || all)).then(|| def.outline.clone())
        });
        let mut all: Vec<ItemId> = Vec::new();
        whole.for_each(|id| {
            if !all.contains(&id) {
                all.push(id);
            }
        });
        all
    }

    /// How many of the solids are not held in all of their places, or are drawn on another sheet.
    pub(crate) fn not_whole(&self, book: &Book, sheet: &SheetId) -> usize {
        let whole = self.outlines(book, sheet);
        let drawn =
            |part: &PartId| book.part(part).is_some_and(|p| p.def.of == *sheet && whole.contains(&p.def.outline));
        self.solids.iter().filter(|(part, _)| !drawn(part)).count()
    }

    /// Lets go the solids whose outlines on this sheet are among `ids`; whether there were any.
    pub(crate) fn lets_go_by(&mut self, ids: &[ItemId], book: &Book, sheet: &SheetId) -> bool {
        let had = self.solids.len();
        let drawn = |part: &PartId| book.part(part).is_some_and(|p| p.def.of == *sheet && ids.contains(&p.def.outline));
        self.solids.retain(|(part, _)| !drawn(part));
        self.solids.len() < had
    }

    /// These as another sheet has them (V437): the solids, those too whose line or outline on `from` is picked, and no line of it.
    pub(crate) fn elsewhere(self, book: &Book, from: &SheetId, to: &SheetId) -> Self {
        if from == to {
            return self;
        }
        let Self { items, solids } = self.of_model(book, from);
        let mut all = Self { items: Vec::new(), solids };
        let based =
            book.parts.iter().filter(|p| !p.meta.deleted && p.def.of == *from && items.contains(&p.def.outline));
        based.for_each(|p| all.add(Self { items: Vec::new(), solids: vec![(PartId(p.meta.id.clone()), None)] }));
        all
    }

    /// The solids that no line of this sheet shows, each at the places where that is so. A section, an elevation or a floor plan has the
    /// lines of all that is to be seen there; any other drawing has the outline of a solid that is held whole, at its first place.
    pub(crate) fn undrawn(&self, book: &Book, sheet: &SheetId) -> Self {
        if book.sheet(sheet).is_none_or(section::follows) {
            return Self::default();
        }
        let whole = self.outlines(book, sheet);
        let mut left = Vec::new();
        for (id, only) in &self.solids {
            let Some(def) = book.part(id).map(|p| &p.def) else { continue };
            let drawn = def.of == *sheet && whole.contains(&def.outline);
            let places = def.places.iter().skip(usize::from(drawn)).filter(|p| only.is_none_or(|at| at == p.id));
            left.extend(places.map(|p| (id.clone(), Some(p.id))));
        }
        Self { items: Vec::new(), solids: left }
    }

    /// The box of each solid as the sheet sees it, where that is a view of the model.
    pub(crate) fn boxes(&self, book: &Book, sheet: &SheetId) -> Vec<Bounds> {
        let Some(Anchor::View { frame, .. }) = book.sheet(sheet).map(|s| &s.head.anchor) else { return Vec::new() };
        let mut all = Vec::new();
        for (part, only) in &self.solids {
            let Some(part) = book.part(part) else { continue };
            let places = part.def.places.iter().filter(|p| only.is_none_or(|id| id == p.id));
            all.extend(places.filter_map(|place| extent::on(book, part, place.pose, frame)));
        }
        all
    }
}
