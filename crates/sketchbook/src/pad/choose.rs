//! Choosing by what things are (G7b, V234): a window whose steps narrow what is chosen, one after the other
//! ([`ludwig_book::sift`]). It starts from what the hand has chosen, else from all there is: on the sheet, or in 3D the solids.
//! Whatever else changes the choice starts it anew.

use super::Pad;
use super::command::PadError;
use super::gather::Solid;
use super::life::Instant;
use crate::tool::catalogue::LUDWIG;
use ludwig_book::json::{Out, ToJson};
use ludwig_book::model::{ItemId, SheetId};
use ludwig_book::sift::{self, Kept, Sifted, Thing};
use ludwig_ops::REST;
use ludwig_ops::table::ludwig as l;

pub(super) static CHOOSE: &[Instant] = if LUDWIG { &[(&l::CHOOSE, Some(|p, _| p.show_choose()))] } else { &[] };

/// What is chosen: items of the open sheet, or solids.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Held {
    items: Vec<ItemId>,
    solids: Vec<Solid>,
}

impl Held {
    pub(super) fn len(&self) -> usize {
        self.items.len() + self.solids.len()
    }
}

#[derive(Debug, Default)]
pub(super) struct Choosing {
    open: bool,
    /// What the steps narrow; none is all there is.
    among: Option<Held>,
    steps: Kept,
    /// What the last of them chose: while that is still chosen, the steps hold.
    gave: Held,
}

/// What the window shows.
#[derive(Clone, Debug, PartialEq)]
pub struct ChooseView {
    sifted: Sifted,
    /// It narrows what the hand had chosen, not all there is.
    chosen: bool,
    solids: bool,
    /// The other places to look, with how many things are there; none in 3D.
    sheets: Vec<(String, String, usize)>,
}

impl Pad {
    fn show_choose(&mut self) {
        self.choosing.open = !self.choosing.open;
        self.changed.chrome = true;
    }

    pub(super) fn at_hand(&self) -> Held {
        if self.profile().on_drawing() {
            Held { items: self.laid(), solids: Vec::new() }
        } else {
            Held { items: Vec::new(), solids: self.lit() }
        }
    }

    /// The steps that still hold, and what they narrow.
    fn narrowing(&self) -> (Option<Held>, Kept) {
        let now = self.at_hand();
        if now == self.choosing.gave {
            return (self.choosing.among.clone(), self.choosing.steps.clone());
        }
        // One thing alone is nothing to narrow.
        let several = now.items.len().max(now.solids.len()) > 1;
        (several.then_some(now), Kept::default())
    }

    fn among<'a>(&'a self, held: Option<&Held>) -> Vec<Thing<'a>> {
        let mut all = match self.book.sheet(&self.sheet) {
            _ if !self.profile().on_drawing() => sift::solids(&self.book),
            Some(sheet) => sift::on(&self.book, sheet),
            None => Vec::new(),
        };
        if let Some(held) = held {
            all.retain(|t| match t {
                Thing::Item(item) => held.items.iter().any(|id| id.0 == item.meta.id),
                Thing::Solid(part, place) => {
                    held.solids.iter().any(|s| s.part.0 == part.meta.id && s.place.is_none_or(|p| p == place.id.0))
                }
            });
        }
        all
    }

    /// Chooses what is left after `steps`, on another sheet where one is named; without a step what they started from.
    pub(super) fn sift(&mut self, sheet: Option<String>, steps: Kept) -> Result<(), PadError> {
        let (mut among, _) = self.narrowing();
        if let Some(sheet) = sheet.map(SheetId).filter(|s| *s != self.sheet) {
            if self.book.sheet(&sheet).is_none_or(|s| s.head.meta.deleted) {
                return Err(PadError::NoSheet(sheet.0));
            }
            self.put_down();
            self.turn_to(sheet);
            among = None;
        }
        let mut gives = Held::default();
        if among.is_some() || !steps.0.is_empty() {
            for thing in sift::left(&self.book, self.among(among.as_ref()), &steps) {
                match thing {
                    Thing::Item(item) => gives.items.push(ItemId(item.meta.id.clone())),
                    Thing::Solid(part, place) => gives.solids.push(Solid { part: part.id(), place: Some(place.id.0) }),
                }
            }
        }
        if self.profile().on_drawing() {
            // A command that asks what it works on is given it; any other tool gives way.
            if !self.gathering && self.entry.cmd != REST {
                self.pick(REST.id)?;
            }
            let mut cx = cx!(self, self.entry);
            let out = self.tool.hand(gives.items, &mut cx);
            self.apply(out);
        } else {
            if self.life.current() != REST && self.works() {
                self.pick(REST.id)?;
            }
            self.picked = gives.solids;
        }
        self.changed.chrome = true;
        self.choosing = Choosing { open: self.choosing.open, among, steps, gave: self.at_hand() };
        Ok(())
    }

    pub(super) fn choose_view(&self) -> Option<ChooseView> {
        if !LUDWIG || !self.choosing.open {
            return None;
        }
        let (among, steps) = self.narrowing();
        let solids = !self.profile().on_drawing();
        let mut sheets = Vec::new();
        if !solids {
            for sheet in self.book.sheets.iter().filter(|s| !s.head.meta.deleted) {
                sheets.push((sheet.id().0, sheet.head.name.clone(), sift::on(&self.book, sheet).len()));
            }
        }
        let sifted = Sifted::of(&self.book, self.among(among.as_ref()), &steps);
        Some(ChooseView { sifted, chosen: among.is_some(), solids, sheets })
    }
}

impl ToJson for ChooseView {
    fn write(&self, out: &mut Out) {
        struct There<'a>(&'a (String, String, usize));
        impl ToJson for There<'_> {
            fn write(&self, out: &mut Out) {
                out.obj().field("id", &self.0.0).field("name", &self.0.1).field("of", &self.0.2);
            }
        }
        let mut o = out.obj();
        self.sifted.fields(&mut o);
        o.field("chosen", &self.chosen).field("solids", &self.solids);
        o.field("sheets", &self.sheets.iter().map(There).collect::<Vec<_>>());
    }
}
