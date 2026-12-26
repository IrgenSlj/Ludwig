//! The properties window (G6b, V235): what is chosen, told as one thing by the book ([`ludwig_book::chosen`]). The window is
//! open or not, and shows while something is chosen; what it sets is a row's call ([`super::Command::Row`]).

use super::Pad;
use super::Solid;
use super::life::Instant;
use crate::tool::Act;
use crate::tool::catalogue::LUDWIG;
use ludwig_book::chosen::{self, Chosen};
use ludwig_book::grid::GridId;
use ludwig_book::grid::table::Table;
use ludwig_book::model::{ItemId, PlaceId};
use ludwig_ops::table::ludwig as l;

pub(super) static PROPERTIES: &[Instant] =
    if LUDWIG { &[(&l::PROPERTIES, Some(|p, _| p.show_properties()))] } else { &[] };

/// The one kind of what is chosen that the window shows and changes; it holds for as long as the same things are chosen.
#[derive(Clone, Debug)]
pub(super) struct Only {
    kind: String,
    things: Vec<ItemId>,
    solids: Vec<Solid>,
}

impl Pad {
    /// The kind that alone is shown and changed.
    fn only(&self) -> Option<&str> {
        let only = self.only.as_ref().filter(|_| LUDWIG)?;
        (only.things == self.laid() && only.solids == self.lit()).then_some(&*only.kind)
    }

    /// Shows and changes the chosen things of this kind alone, or all of them again. All stay chosen; only those stay lit.
    pub(super) fn show_kind(&mut self, kind: Option<String>) {
        let (things, solids) = (self.laid(), self.lit());
        let sheet = self.book.sheet(&self.sheet);
        let of_kind = |id: &ItemId| {
            let item = sheet.and_then(|s| s.item(id));
            kind.is_none() || item.map(chosen::kind) == kind.as_deref()
        };
        let lit = things.iter().filter(|id| of_kind(id)).cloned().collect();
        self.only = kind.map(|kind| Only { kind, things, solids });
        let shown = self.tell(&Act::Light(lit));
        self.apply(shown);
        self.changed.chrome = true;
    }

    /// The solids that are lit in 3D: those chosen, or of one kind of them.
    pub(super) fn lit_now(&self) -> Vec<Solid> {
        let mut lit = self.lit();
        if let Some(only) = self.only() {
            lit.retain(|s| chosen::solid_kind(&self.book, &s.part, s.place.map(PlaceId)) == Some(only));
        }
        lit
    }

    /// The grid of the building that the hand is at: chosen, or the one that its own command goes on with.
    pub(super) fn on_grid(&self) -> Option<GridId> {
        if !LUDWIG {
            return None;
        }
        let chosen = self.status.grid.clone().filter(|id| self.book.live_grids().any(|g| g.meta.id == id.0));
        chosen.or_else(|| self.tool.look(&self.book)?.1)
    }

    /// The building's grid as its window lists it, with the floors (V249): the one the hand is at, or the `which`th from 1.
    pub fn grid_table(&self, which: usize) -> Table {
        let at = self.on_grid();
        let at = which.checked_sub(1).and_then(|n| self.book.live_grids().nth(n)).or_else(|| self.book.grid(&at?));
        Table::of(&self.book, at)
    }

    /// What is chosen on the sheet, and in 3D where that is `seen`; `None` where nothing is. `alone`: of a solid in several
    /// places, the one picked.
    pub fn chosen(&self, seen: bool, alone: bool) -> Option<Chosen> {
        if let Some(grid) = self.on_grid() {
            return Chosen::grid(&self.book, &grid);
        }
        let lit = self.lit().into_iter().filter(|_| seen);
        let solids: Vec<_> = lit.map(|s| (s.part, s.place.map(PlaceId))).collect();
        Chosen::of_kind(&self.book, &self.sheet, &self.laid(), &solids, alone, self.only())
    }

    /// Opens or shuts the window; with nothing chosen it says what it waits for.
    fn show_properties(&mut self) {
        let none = self.on_grid().is_none() && self.laid().is_empty() && self.lit().is_empty();
        self.properties = !self.properties || none;
        if none {
            self.refuse("choose something: its properties show then".into());
        }
        self.changed.chrome = true;
    }
}
