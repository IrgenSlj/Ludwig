//! What is picked: things of the drawing in hand and solids, in one set, whichever view they were picked in (V412).

use super::Ids;
use ludwig_book::across;
use ludwig_book::edit::Edit;
use ludwig_book::extent;
use ludwig_book::group;
use ludwig_book::hit::Bounds;
use ludwig_book::model::{Anchor, Book, Item, ItemId, Part, PartId, Sheet, SheetId};
use ludwig_book::places::PlaceId;
use ludwig_book::section;
use ludwig_book::tape;

/// A solid, at one of its places or whole.
pub type Spot = (PartId, Option<PlaceId>);

/// A line of a drawing that is not in hand, with that drawing.
pub type Away = (SheetId, ItemId);

/// The same lines, those of each drawing together.
pub fn by_sheet(away: &[Away]) -> Vec<(SheetId, Vec<ItemId>)> {
    let mut all: Vec<(SheetId, Vec<ItemId>)> = Vec::new();
    for (sheet, id) in away {
        match all.iter_mut().find(|(on, _)| on == sheet) {
            Some((_, ids)) => ids.push(id.clone()),
            None => all.push((sheet.clone(), vec![id.clone()])),
        }
    }
    all
}

/// Leaves in `ids` the items of a sheet that may change, and says why the others are out. With none of them free all stay in: the
/// book refuses the change, and says why.
pub(crate) fn free(book: &Book, sheet: &SheetId, ids: &mut Vec<ItemId>) -> Option<String> {
    let mut free = ids.clone();
    let said = group::free(book, book.sheet(sheet)?, &mut free);
    if free.is_empty() {
        return None;
    }
    *ids = free;
    said
}

/// What is told of two things, in one sentence.
pub(crate) fn and(one: Option<String>, more: Option<String>) -> Option<String> {
    one.into_iter().chain(more).reduce(|a, b| format!("{a}, {b}"))
}

/// The items lie on the sheet in hand, and what is picked on other drawings is beside them, so a command of one drawing knows what it
/// can work on. The solids are of the project.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Things {
    pub items: Vec<ItemId>,
    pub away: Vec<Away>,
    pub solids: Vec<Spot>,
}

impl Things {
    /// The items `ids` of a sheet as they were picked: what stands there for a line of another drawing is that line (2.36).
    pub(crate) fn drawn(book: &Book, sheet: &SheetId, ids: Vec<ItemId>) -> Self {
        let Some(on) = book.sheet(sheet) else { return Self { items: ids, ..Self::default() } };
        let mut all = Self::default();
        for id in ids {
            match across::line_of(on, &id.0) {
                Some((of, line)) => {
                    let line = (SheetId(of.into()), ItemId(line.into()));
                    if !all.away.contains(&line) {
                        all.away.push(line);
                    }
                }
                None => all.items.push(id),
            }
        }
        all
    }

    /// Whether an item of a view stands for one of the lines that are picked on other drawings.
    pub(crate) fn stands(&self, on: &Sheet, item: &Item) -> bool {
        let of = |(sheet, id): (&str, &str)| self.away.iter().any(|line| line.0.0 == sheet && line.1.0 == id);
        !self.away.is_empty() && across::line_of(on, &item.meta.id).is_some_and(of)
    }

    /// The same with each group among the lines whole.
    pub(crate) fn whole(&self, book: &Book, sheet: &SheetId) -> Self {
        let whole = |on: &SheetId, ids: &[ItemId]| book.sheet(on).map(|s| group::whole(s, ids)).unwrap_or_default();
        let away = by_sheet(&self.away).into_iter();
        let away = away.flat_map(|(on, ids)| whole(&on, &ids).into_iter().map(move |id| (on.clone(), id)));
        Self { items: whole(sheet, &self.items), away: away.collect(), solids: self.solids.clone() }
    }

    pub fn len(&self) -> usize {
        self.items.len() + self.away.len() + self.solids.len()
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
        self.away.retain(|line| !other.away.contains(line));
        self.solids.retain(|spot| !other.has(spot));
        self
    }

    pub(crate) fn add(&mut self, more: Self) {
        for id in more.items {
            if !self.items.contains(&id) {
                self.items.push(id);
            }
        }
        for line in more.away {
            if !self.away.contains(&line) {
                self.away.push(line);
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
        let mut all = Self { items: Vec::new(), ..self };
        for id in self.items {
            match on.item(&id).and_then(|i| section::solid_of(on, i)) {
                Some((part, place)) => all.add(Self::solid((part, Some(place)))),
                None => all.items.push(id),
            }
        }
        all
    }

    /// These in place of what there is, or with `more` beside it; with that, all of them once more are let go.
    pub(crate) fn takes(&mut self, those: Self, more: bool) {
        let held = |own: &Self| {
            those.items.iter().all(|id| own.items.contains(id))
                && those.away.iter().all(|line| own.away.contains(line))
                && those.solids.iter().all(|s| own.solids.contains(s))
        };
        if !more {
            *self = those;
        } else if held(self) {
            self.items.retain(|id| !those.items.contains(id));
            self.away.retain(|line| !those.away.contains(line));
            self.solids.retain(|spot| !those.solids.contains(spot));
        } else {
            self.add(those);
        }
    }

    /// The lines, each with its drawing; `sheet` is the one in hand.
    pub(crate) fn lines(&self, sheet: &SheetId) -> impl Iterator<Item = Away> {
        self.items.iter().map(move |id| (sheet.clone(), id.clone())).chain(self.away.iter().cloned())
    }

    /// The lines, and the drawing they lie on: the one in hand, or another where all of them are on that.
    pub(crate) fn on_one(&self, sheet: &SheetId) -> (SheetId, Vec<ItemId>) {
        match &mut by_sheet(&self.away)[..] {
            [one] if self.items.is_empty() => std::mem::replace(one, (sheet.clone(), Vec::new())),
            _ => (sheet.clone(), self.items.clone()),
        }
    }

    /// Lets go what is not there any more, and has the line itself for what stands on a view for one (2.36).
    pub(crate) fn prune(&mut self, book: &Book, sheet: &SheetId) {
        let stood = Self::drawn(book, sheet, std::mem::take(&mut self.items));
        self.add(stood);
        let there = |sheet: &SheetId, id: &ItemId| {
            let on = book.sheet(sheet).filter(|s| !s.head.meta.deleted);
            on.and_then(|s| s.item(id)).is_some_and(|i| !i.meta.deleted)
        };
        self.items.retain(|id| there(sheet, id));
        self.away.retain(|(sheet, id)| there(sheet, id));
        self.solids.retain(|(part, place)| {
            let part = book.part(part).filter(|p| !p.meta.deleted);
            part.is_some_and(|p| place.is_none_or(|at| p.def.places.find(at).is_some()))
        });
    }

    /// Lets go the lines that are locked, on whichever drawing they lie, and says why.
    pub(crate) fn free(&mut self, book: &Book, sheet: &SheetId) -> Option<String> {
        let mut said = book.sheet(sheet).and_then(|on| group::free(book, on, &mut self.items));
        for (sheet, mut ids) in by_sheet(&std::mem::take(&mut self.away)) {
            let why = book.sheet(&sheet).and_then(|on| group::free(book, on, &mut ids));
            said = and(said, why);
            self.away.extend(ids.into_iter().map(|id| (sheet.clone(), id)));
        }
        said
    }

    /// The edits that delete the lines, on whichever drawing they lie, and what is said of those that are locked and stay.
    pub(crate) fn erased(mut self, book: &Book, sheet: &SheetId, ids: &mut Ids) -> (Vec<Edit>, Option<String>) {
        let said = self.free(book, sheet);
        let here = self.items.into_iter().map(|id| (sheet.clone(), id));
        let edits = here.chain(self.away).map(|(sheet, id)| Edit::Delete { sheet, id }).collect();
        (tape::deleted(book, edits, |sheet| ids.item(Some(sheet))), said)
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

    /// The drawings that the lines lie on, and with `solids` those that the outlines of the solids held whole lie on; each once.
    pub(crate) fn drawings(&self, book: &Book, sheet: &SheetId, solids: bool) -> Vec<SheetId> {
        fn once<'a>(all: &mut Vec<&'a SheetId>, on: &'a SheetId) {
            if !all.contains(&on) {
                all.push(on);
            }
        }
        let (mut all, mut of) = (Vec::new(), Vec::new());
        Some(sheet).filter(|_| !self.items.is_empty()).into_iter().for_each(|on| once(&mut all, on));
        self.away.iter().for_each(|(on, _)| once(&mut all, on));
        if solids {
            self.solids.iter().filter_map(|(part, _)| book.part(part)).for_each(|p| once(&mut of, &p.def.of));
        }
        of.into_iter().filter(|on| !self.outlines(book, on).is_empty()).for_each(|on| once(&mut all, on));
        all.into_iter().cloned().collect()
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

    fn solid(spot: Spot) -> Self {
        Self { solids: vec![spot], ..Self::default() }
    }

    /// The same things with the sheet `to` in hand in place of `from`: nothing that is picked is let go (V437).
    pub(crate) fn on(self, book: &Book, from: &SheetId, to: &SheetId) -> Self {
        if from == to {
            return self;
        }
        let Self { items, away, solids } = self.of_model(book, from);
        let mut all = Self { solids, ..Self::default() };
        for (sheet, id) in items.into_iter().map(|id| (from.clone(), id)).chain(away) {
            if sheet == *to {
                all.items.push(id);
            } else {
                all.away.push((sheet, id));
            }
        }
        all
    }

    /// What shows of these on another sheet than `from` (V437): its own lines and those that stand there, and the solids, those too whose
    /// outline is picked.
    pub(crate) fn seen_on(self, book: &Book, from: &SheetId, to: &SheetId) -> Self {
        let mut all = self.on(book, from, to);
        let outlined =
            |p: &&Part| !p.meta.deleted && all.away.iter().any(|(s, id)| p.def.of == *s && p.def.outline == *id);
        let based: Vec<PartId> = book.parts.iter().filter(outlined).map(Part::id).collect();
        if book.sheet(to).is_none_or(|on| on.head.stands.is_none()) {
            all.away.clear();
        }
        based.into_iter().for_each(|part| all.add(Self::solid((part, None))));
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
        Self { solids: left, ..Self::default() }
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
