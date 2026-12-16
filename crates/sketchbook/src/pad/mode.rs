//! The mode the pad is in and the program it serves (`ludwig_ops::modes`): which groups the rail shows, whose
//! entries a row takes (the catalogue's [`of`](crate::tool::catalogue::Catalogue::of)), and which keys run.

use super::{Pad, PadError};
use crate::json::names;
use crate::tool::catalogue::Entry;
use ludwig_ops::CommandSpec;
use ludwig_ops::modes::{self, Group, Mode, Profile, Program};

/// What a mode key does when pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModeState {
    /// Takes the mode at once.
    Ready,
    /// The page loads the host's module first (Ludwig's 2D tools), then takes the mode.
    Load,
    /// Waits for its work: the key shows and does nothing.
    Asleep,
    /// Opens another program: Ludwig's Sketch key opens the pad.
    Opens,
}

names!(ModeState { Ready: "ready", Load: "load", Asleep: "asleep", Opens: "opens" });

/// A mode key: a mode's id, or the row an opening key runs; its word; whether the pad is in it.
#[derive(Clone, Debug, PartialEq)]
pub struct ModeView {
    pub id: &'static str,
    pub name: &'static str,
    pub on: bool,
    pub state: ModeState,
}

impl crate::json::ToJson for ModeView {
    fn write(&self, out: &mut crate::json::Out) {
        out.obj().field("id", &self.id).field("name", &self.name).field("on", &self.on).field("state", &self.state);
    }
}

impl Pad {
    pub(super) fn profile(&self) -> &'static Profile {
        self.mode.profile()
    }

    /// The entries a group lists in the mode: its rows' in order, each row's variants after its own.
    pub(super) fn entries_of(&self, g: &'static Group) -> impl Iterator<Item = &'static Entry> + '_ {
        g.rows.iter().flat_map(move |r| self.catalogue.of_row(self.mode, r))
    }

    /// The group of the mode that lists this entry.
    pub(super) fn group_of(&self, e: &'static Entry) -> Option<&'static Group> {
        self.profile().group_of(e.cmd).filter(|g| self.entries_of(g).any(|x| std::ptr::eq(x, e)))
    }

    /// A group's last used entry, or its first; `None` while nothing in it is built.
    pub(super) fn last_in(&self, g: &'static Group) -> Option<&'static Entry> {
        let last = self.last.get(g.id).and_then(|id| self.entries_of(g).find(|e| e.id == *id));
        last.or_else(|| self.entries_of(g).next())
    }

    /// The groups the rail shows: the mode's, less those with nothing built.
    pub(super) fn rail(&self) -> impl Iterator<Item = &'static Group> + '_ {
        self.profile().groups.iter().copied().filter(|g| self.last_in(g).is_some())
    }

    /// Whether a key of this command runs in the mode: a row of the mode's groups, or of no mode's.
    pub(super) fn keyed(&self, c: &CommandSpec) -> bool {
        let mut shown = modes::modes(c).peekable();
        shown.peek().is_none() || shown.any(|m| m == self.mode)
    }

    fn state(&self, mode: Mode) -> ModeState {
        if !mode.profile().awake {
            ModeState::Asleep
        } else if mode != Mode::Sketch && !self.catalogue.hosted() {
            ModeState::Load
        } else {
            ModeState::Ready
        }
    }

    /// The mode keys: the program's opening key first, then its modes.
    pub(super) fn modes(&self) -> Vec<ModeView> {
        let opens =
            self.program.opens.map(|(name, row)| ModeView { id: row.id, name, on: false, state: ModeState::Opens });
        let modes = self.program.modes.iter().map(|&m| ModeView {
            id: m.id(),
            name: self.program.word(m),
            on: m == self.mode,
            state: self.state(m),
        });
        modes.chain(opens).collect()
    }

    /// Takes a mode the program offers, if it is ready. The tool in hand stays where the mode lists it, or its id;
    /// else the mode's drawing key, the first after Select, gives its last used tool.
    pub(super) fn set_mode(&mut self, id: &str) -> Result<(), PadError> {
        let mode = Mode::of(id)
            .filter(|m| self.program.modes.contains(m))
            .ok_or(PadError::Invalid("the program offers no such mode"))?;
        if self.state(mode) != ModeState::Ready {
            return Err(PadError::Invalid("the mode is not ready"));
        }
        if mode == self.mode {
            return Ok(());
        }
        self.mode = mode;
        self.changed.chrome = true;
        let held = self.entry.id;
        let same = self.catalogue.of(mode).find(|&e| e.id == held && self.group_of(e).is_some());
        let next = same.or_else(|| self.profile().groups.get(1).and_then(|&g| self.last_in(g)));
        if let Some(e) = next
            && !std::ptr::eq(e, self.entry)
        {
            self.start(e);
        }
        Ok(())
    }

    /// Serves another program: a mode it does not offer gives way to its first ready one.
    pub(super) fn set_program(&mut self, id: &str) -> Result<(), PadError> {
        let program: &'static Program = Program::of(id).ok_or(PadError::Invalid("no such program"))?;
        self.program = program;
        self.changed.chrome = true;
        if program.modes.contains(&self.mode) {
            return Ok(());
        }
        match program.modes.iter().find(|&&m| self.state(m) == ModeState::Ready) {
            Some(m) => self.set_mode(m.id()),
            None => Err(PadError::Invalid("the program has no mode ready")),
        }
    }
}
