//! What a command works on, picked once it has started (V219): lines and shapes on the drawing, by a tool of its own
//! ([`Select::for_command`]), or solids in 3D, which the command's own tool holds. Each click takes one more until Enter; what was
//! picked before the command goes in at once, and P brings back the things of the last one.

use super::Pad;
use super::life::Instant;
use crate::tool::catalogue::{Entry, Kind, LUDWIG};
use crate::tool::talk::{Talk, plain};
use crate::tool::{Act, Select, Tool};
use ludwig_book::model::{ItemId, PartId};
use ludwig_book::places::PlaceId;
use ludwig_ops::table::ludwig as l;

/// P, beside the pad's own instants.
pub(super) static PREVIOUS: &[Instant] = if LUDWIG { &[(&l::PREVIOUS, Some(|p, _| p.previous()))] } else { &[] };

/// What a command worked on.
#[derive(Clone, Debug, Default)]
pub(super) struct Things {
    items: Vec<ItemId>,
    solids: Vec<(PartId, Option<PlaceId>)>,
}

impl Pad {
    /// Whether an entry's command has what it works on picked, when it starts with nothing selected.
    pub(super) fn gathers(entry: &Entry) -> bool {
        LUDWIG && entry.cmd.needs.selection && matches!(entry.kind, Kind::Plug(_))
    }

    /// Puts the tool of a command in hand, with the lines that are selected, or in 3D the solid that is picked. With none it asks
    /// for them first; in 3D lines are none, for they are not in sight. Returns the tool it replaces.
    pub(super) fn begin(&mut self, entry: &'static Entry, op: Box<dyn Tool>, handed: Vec<ItemId>) -> Box<dyn Tool> {
        let of_solids = LUDWIG && !self.profile().on_drawing() && op.solids().is_some();
        if !Self::gathers(entry) || !of_solids && !handed.is_empty() {
            return self.swap(entry, op, handed);
        }
        let under = self.swap(entry, Box::new(Select::for_command()), Vec::new());
        self.gathering = true;
        if of_solids && let Some((part, place)) = self.picked.clone() {
            self.takes_solid(&Act::Part(part, Some(PlaceId(place))));
            self.go_on();
        }
        under
    }

    /// The command in hand goes on with what was picked for it, when it waits for that and something is.
    pub(super) fn go_on(&mut self) -> bool {
        if !LUDWIG || !self.gathering || self.tool.selection().is_empty() {
            return false;
        }
        self.changed.chrome = true;
        if self.tool.aims() {
            self.gathering = false;
            return true;
        }
        let items = self.tool.selection();
        let Some(tool) = self.entry.make() else { return false };
        self.swap(self.entry, tool, items);
        self.recall();
        self.surface();
        true
    }

    /// The first solid picked in 3D for the command that waits, where it takes solids: its own tool holds it, and those after it.
    pub(super) fn takes_solid(&mut self, act: &Act) -> bool {
        if !LUDWIG || !self.gathering || self.tool.aims() {
            return false;
        }
        let Some(tool) = self.entry.make() else { return false };
        let waits = self.swap(self.entry, tool, Vec::new());
        let out = self.tell(act);
        let takes = !self.tool.selection().is_empty();
        if takes {
            self.gathering = self.tool.aims();
            self.apply(out);
            self.recall();
        } else {
            self.swap(self.entry, waits, Vec::new());
            self.gathering = true;
        }
        takes
    }

    /// A solid was picked in place of the lines a command started with: more are asked for, as with none.
    pub(super) fn asks_more(&mut self) {
        self.gathering |= Self::gathers(self.entry) && self.tool.aims() && !self.tool.busy();
    }

    /// Whether the tool in hand works on solids now, and not on lines.
    pub(super) fn holds_solids(&self) -> bool {
        LUDWIG && self.tool.solids().is_some_and(|held| !held.is_empty())
    }

    /// What a command says while its own tool holds the solids that are picked for it.
    pub(super) fn gathers_solids(&self) -> Option<Talk> {
        let held = self.tool.solids().filter(|_| LUDWIG && self.gathering && self.tool.aims())?;
        Some(Talk::picked(held.len()))
    }

    /// The words of a command that asks for its things name P, once there was a command before.
    pub(super) fn offers_previous(&self, mut talk: Talk) -> Talk {
        if LUDWIG && self.gathering && !self.things.items.is_empty() {
            talk.wants = format!("{} · P the last ones", talk.wants).into();
        }
        talk
    }

    /// Keeps what the command in hand works on, as its tool goes down.
    pub(super) fn keep_things(&mut self) {
        if !Self::gathers(self.entry) || self.gathering && !self.tool.aims() {
            return;
        }
        let things = Things { items: self.tool.selection(), solids: self.tool.solids().unwrap_or_default() };
        if !things.items.is_empty() {
            self.things = things;
        }
    }

    /// P: the things of the last command that are still there, beside those that are picked already.
    fn previous(&mut self) {
        if !self.gathering {
            return self.refuse("P is for a command that asks what it works on".into());
        }
        let Things { items, solids } = self.things.clone();
        let held = self.tool.solids().unwrap_or_default();
        let before = self.tool.selection().len().max(held.len());
        if !solids.is_empty() {
            for (part, place) in solids.into_iter().filter(|s| !held.contains(s)) {
                self.act(&Act::Part(part, place));
            }
        } else if !self.tool.aims() && self.profile().on_drawing() {
            let mut all = self.tool.selection();
            all.extend(items.into_iter().filter(|id| !all.contains(id)).collect::<Vec<_>>());
            let mut cx = cx!(self, self.entry);
            let out = self.tool.hand(all, &mut cx);
            self.apply(out);
        }
        if before == 0 && self.tool.selection().is_empty() {
            self.refuse("nothing was picked before".into());
        }
        self.changed.chrome = true;
    }

    /// Whether P, or its name, was typed for that.
    pub(super) fn previous_typed(&self, text: &str) -> bool {
        let word = plain(text);
        LUDWIG && self.gathering && !word.is_empty() && l::PREVIOUS.id.starts_with(&word)
    }
}
