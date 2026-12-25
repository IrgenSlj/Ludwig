//! How wide a change is: on how many things and storeys. A program that works beside the hand asks by it whether the person
//! says yes first (V256).

use crate::keyed::Keyed;
use crate::level::{Level, LevelId};
use crate::model::{Book, Definition, Item, ItemId, Part, SheetId};
use crate::places::{PartPlace, PlaceId, Places};
use crate::reach::{Reach, pairs};

/// More things than this in one change are many.
const MANY: usize = 20;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Wide {
    /// The places of parts that are other than they were, or new or gone, and the marks, but for those a counted part is drawn with.
    pub things: usize,
    /// The levels these parts stand on, before and after, and the levels that changed themselves.
    pub storeys: Vec<LevelId>,
}

impl Wide {
    /// What goes from `before` to `after`, where `reach` is what follows from it.
    pub fn between(before: &Book, after: &Book, reach: &Reach) -> Self {
        let mut out = Self::default();
        // What the counted parts are drawn with: the part stands for it.
        let mut drawn: Vec<(&SheetId, &ItemId)> = Vec::new();
        for now in &after.parts {
            let id = now.id();
            let was = before.part(&id);
            if was.is_some_and(|was| was.meta.same(&now.meta)) && !reach.parts.iter().any(|p| p.id == id) {
                continue;
            }
            let there = |part: &&Part| !part.meta.deleted;
            let states = [(before, was.filter(there)), (after, Some(now).filter(there))];
            let drawing = |book: &Book, part: &Part| -> Vec<Option<(u32, u32)>> {
                let of = book.sheet(&part.def.of);
                part.def.drawn().map(|i| of?.item(i).map(|i| (i.meta.version, i.meta.nonce))).collect()
            };
            let drawings = states.map(|(book, part)| part.map(|part| drawing(book, part)));
            for place in changed(states.map(|(_, part)| part), drawings[0] == drawings[1]) {
                out.things += 1;
                for (book, part) in states {
                    let at = part.and_then(|part| Some((part, part.def.places.find(place)?)));
                    out.stands(at.and_then(|(part, at)| book.level_of(part, Some(at))));
                }
            }
            drawn.extend(
                states.iter().filter_map(|(_, part)| *part).flat_map(|p| p.def.drawn().map(|i| (&p.def.of, i))),
            );
        }
        for sheet in &after.sheets {
            let on = sheet.id();
            let was = before.sheet(&on);
            let counts = |i: &Item| !drawn.iter().any(|(of, d)| **of == on && d.0 == i.meta.id);
            let other = |was| pairs(was, sheet).filter(|(a, b)| !a.meta.same(&b.meta) && counts(b)).count();
            out.things += was.map_or(0, other);
            // An item is never taken out of the list, so new ones make it longer.
            if was.is_none_or(|was| was.items.len() < sheet.items.len()) {
                let mut known: Keyed<&str, ()> = Keyed::default();
                known.extend(was.iter().flat_map(|was| &was.items).map(|i| (&*i.meta.id, ())).collect::<Vec<_>>());
                out.things += sheet.live().filter(|i| !known.contains_key(&*i.meta.id) && counts(i)).count();
            }
        }
        for level in &after.levels {
            let same = before.levels.iter().any(|was| was.meta.id == level.meta.id && was.meta.same(&level.meta));
            out.stands(Some(level).filter(|_| !same));
        }
        out
    }

    fn stands(&mut self, on: Option<&Level>) {
        let id = on.map(|level| LevelId(level.meta.id.clone()));
        self.storeys.extend(id.filter(|id| !self.storeys.contains(id)));
    }

    /// On more than one storey, or on many things.
    pub fn matters(&self) -> bool {
        self.storeys.len() > 1 || self.things > MANY
    }
}

/// The places of a part that are not as they were: those that moved, or all of them where the part itself is another, or
/// its drawing is not the `same_drawing`.
fn changed(states: [Option<&Part>; 2], same_drawing: bool) -> Vec<PlaceId> {
    let places = |part: Option<&Part>| part.map_or_else(Vec::new, |p| p.def.places.to_vec());
    let [was, now] = states.map(places);
    let shape = |part: &Part| Definition { places: Places::default(), ..part.def.clone() };
    let moved = match states {
        [Some(a), Some(b)] => same_drawing && was != now && shape(a) == shape(b),
        _ => false,
    };
    let other = |p: &&PartPlace| !(moved && was.contains(p) && now.contains(p));
    let new = |p: &&PartPlace| !was.iter().any(|w| w.id == p.id);
    was.iter().filter(other).chain(now.iter().filter(other).filter(new)).map(|p| p.id).collect()
}
