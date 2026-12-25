//! The properties window (G6b, V235): what is chosen, told as one thing by the book ([`ludwig_book::chosen`]). The window is
//! open or not, and shows while something is chosen; what it sets is a row's call ([`super::Command::Row`]).

use super::Pad;
use super::life::Instant;
use crate::tool::catalogue::LUDWIG;
use ludwig_book::chosen::Chosen;
use ludwig_book::model::PlaceId;
use ludwig_ops::table::ludwig as l;

pub(super) static PROPERTIES: &[Instant] =
    if LUDWIG { &[(&l::PROPERTIES, Some(|p, _| p.show_properties()))] } else { &[] };

impl Pad {
    /// Whether the building's grid is what the hand is at: chosen, or there while its own command is in hand.
    pub(super) fn on_grid(&self) -> bool {
        let chosen = self.status.grid && self.book.live_grid().is_some();
        LUDWIG && (chosen || self.tool.look(&self.book).is_some_and(|(_, there)| there))
    }

    /// What is chosen on the sheet, and in 3D where that is `seen`; `None` where nothing is. `alone`: of a solid in several
    /// places, the one picked.
    pub fn chosen(&self, seen: bool, alone: bool) -> Option<Chosen> {
        if self.on_grid() {
            return Chosen::grid(&self.book);
        }
        let lit = self.lit().into_iter().filter(|_| seen);
        let solids: Vec<_> = lit.map(|s| (s.part, s.place.map(PlaceId))).collect();
        Chosen::of(&self.book, &self.sheet, &self.laid(), &solids, alone)
    }

    /// Opens or shuts the window; with nothing chosen it says what it waits for.
    fn show_properties(&mut self) {
        let none = !self.on_grid() && self.laid().is_empty() && self.lit().is_empty();
        self.properties = !self.properties || none;
        if none {
            self.refuse("choose something: its properties show then".into());
        }
        self.changed.chrome = true;
    }
}
