//! The properties window (G6b, V235): what is chosen, told as one thing by the book ([`ludwig_book::chosen`]). The window is
//! open or not, and shows while something is chosen; what it sets is a row's call ([`super::Command::Row`]).

use super::Pad;
use super::life::Instant;
use crate::tool::catalogue::LUDWIG;
use ludwig_book::chosen::Chosen;
use ludwig_book::grid::GridId;
use ludwig_book::grid::table::Table;
use ludwig_book::model::PlaceId;
use ludwig_ops::table::ludwig as l;

pub(super) static PROPERTIES: &[Instant] =
    if LUDWIG { &[(&l::PROPERTIES, Some(|p, _| p.show_properties()))] } else { &[] };

impl Pad {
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
        Chosen::of(&self.book, &self.sheet, &self.laid(), &solids, alone)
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
