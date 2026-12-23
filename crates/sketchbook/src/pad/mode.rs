//! The mode the pad is in and the program it serves (`ludwig_ops::modes`): which groups the rail shows, whose
//! entries a row takes (the catalogue's [`of`](crate::tool::catalogue::Catalogue::of)), and which keys run.

use super::{Pad, PadError};
use crate::tool::catalogue::Entry;
use ludwig_book::json::names;
use ludwig_ops::modes::{Group, Mode, Profile, Program};
use ludwig_ops::{CommandSpec, Family};

/// What a mode's place on the switch does when pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModeState {
    /// Takes the mode at once.
    Ready,
    /// The page loads the host's module first (Ludwig's 2D tools), then takes the mode.
    Load,
    /// Waits for its work: not shown.
    Asleep,
}

names!(ModeState { Ready: "ready", Load: "load", Asleep: "asleep" });

/// A mode on the switch: its id, its word, whether the pad is in it.
#[derive(Clone, Debug, PartialEq)]
pub struct ModeView {
    pub id: &'static str,
    pub name: &'static str,
    pub on: bool,
    pub state: ModeState,
}

impl ludwig_book::json::ToJson for ModeView {
    fn write(&self, out: &mut ludwig_book::json::Out) {
        out.obj().field("id", &self.id).field("name", &self.name).field("on", &self.on).field("state", &self.state);
    }
}

impl Pad {
    pub(super) fn profile(&self) -> &'static Profile {
        self.mode.profile()
    }

    /// The entries a group lists in the mode: its rows' in order, each row's variants after its own. What makes a
    /// solid is listed only where the program has 3D to see it in.
    pub(super) fn entries_of(&self, g: &'static Group) -> impl Iterator<Item = &'static Entry> + '_ {
        let seen = |r: &&&CommandSpec| r.family != Family::Solid || self.program.modes.contains(&Mode::Solid);
        g.rows.iter().filter(seen).flat_map(move |r| self.catalogue.of_row(self.mode, r))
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

    fn state(&self, mode: Mode) -> ModeState {
        if !mode.profile().awake {
            ModeState::Asleep
        } else if mode != Mode::Sketch && !self.catalogue.hosted() {
            ModeState::Load
        } else {
            ModeState::Ready
        }
    }

    /// The mode switch: the program's modes that do something, none while fewer than two do. A key that does
    /// nothing does not show (V37).
    pub(super) fn modes(&self) -> Vec<ModeView> {
        let modes: Vec<_> = (self.program.modes.iter())
            .map(|&m| ModeView { id: m.id(), name: self.program.word(m), on: m == self.mode, state: self.state(m) })
            .filter(|v| v.state != ModeState::Asleep)
            .collect();
        if modes.len() < 2 { Vec::new() } else { modes }
    }

    /// Takes a mode the program offers, if it is ready. The tool in hand stays where the mode lists it, or its id;
    /// else the mode's drawing key, the first it shows after Select, gives its last used tool. A mode without a drawing
    /// leaves the tool and what it holds as they are, for the way back.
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
        if !self.profile().on_drawing() {
            return Ok(());
        }
        let held = self.entry.id;
        let same = self.catalogue.of(mode).find(|&e| e.id == held && self.group_of(e).is_some());
        let next = same.or_else(|| self.rail().nth(1).and_then(|g| self.last_in(g)));
        if let Some(e) = next
            && !std::ptr::eq(e, self.entry)
        {
            self.start(e);
        }
        Ok(())
    }

    /// Serves another program: a mode it does not offer gives way to its first ready one, and a book nothing has been
    /// done to begins as that program's do.
    pub(super) fn set_program(&mut self, id: &str) -> Result<(), PadError> {
        let program: &'static Program = Program::of(id).ok_or(PadError::Invalid("no such program"))?;
        self.program = program;
        if self.pristine() {
            self.book.sheets.clear();
            self.first_sheet();
            self.book_changed();
            self.scene.sync(&self.book, &self.sheet, &mut self.cache);
            self.go_home();
        }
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
