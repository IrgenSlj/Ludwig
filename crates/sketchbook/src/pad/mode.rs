//! The mode the pad is in and the program it serves (`ludwig_ops::modes`): which groups the rail shows, whose
//! entries a row takes (the catalogue's [`of`](crate::tool::catalogue::Catalogue::of)), and which keys run.

use super::chrome::EntryView;
use super::{Pad, PadError};
use crate::tool::catalogue::Entry;
use ludwig_book::json::{Error, Fields, FromJson, Out, ToJson, Value, names};
use ludwig_ops::modes::{self, Group, Mode, Profile, Program};
use ludwig_ops::{CommandSpec, Family, REST};

/// What a mode's place on the switch does when pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModeState {
    /// Takes the mode at once.
    Ready,
    /// Waits for its work, or for tools this build has none of: not shown.
    Asleep,
}

names!(ModeState { Ready: "ready", Asleep: "asleep" });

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

/// What the id of a mode a person made begins with; its name follows.
const OWN: &str = "own:";

/// A mode a person made (decision "A person makes modes; ours are presets"): the tools it shows. It started as one of ours,
/// whose side it takes where both programs have a tool, and shows its tools in the groups they have in ours.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnMode {
    pub name: String,
    /// The id of the mode it started as.
    pub from: String,
    /// Its rows, by id; none for all that mode has.
    pub rows: Vec<String>,
}

impl ToJson for OwnMode {
    fn write(&self, out: &mut Out) {
        out.obj().field("name", &self.name).field("from", &self.from).field("rows", &self.rows);
    }
}

impl FromJson for OwnMode {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Self { name: f.req("name")?, from: f.req("from")?, rows: f.or("rows", Vec::new())? })
    }
}

impl OwnMode {
    fn mode(&self) -> Option<Mode> {
        Mode::of(&self.from).filter(|m| m.profile().on_drawing())
    }

    fn has(&self, row: &CommandSpec) -> bool {
        self.rows.iter().any(|id| id == row.id)
    }
}

/// A mode a person made as the switch shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct OwnView {
    pub id: String,
    pub name: String,
    /// The mode it started as.
    pub from: &'static str,
    pub on: bool,
    pub state: ModeState,
}

impl ToJson for OwnView {
    fn write(&self, out: &mut Out) {
        out.obj()
            .field("id", &self.id)
            .field("name", &self.name)
            .field("from", &self.from)
            .field("on", &self.on)
            .field("state", &self.state);
    }
}

/// The tools a mode of one's own can have, by the name of the group they show in: both programs have a Draw.
#[derive(Clone, Debug, PartialEq)]
pub struct Offer {
    pub name: &'static str,
    pub rows: Vec<EntryView>,
}

impl ToJson for Offer {
    fn write(&self, out: &mut Out) {
        out.obj().field("name", &self.name).field("rows", &self.rows);
    }
}

impl Pad {
    fn own_mode(&self) -> Option<&OwnMode> {
        self.own_at.and_then(|i| self.own_modes.get(i))
    }

    /// Whether the command in hand has something begun: a line its first point, or Move what was selected.
    pub(super) fn begun(&self) -> bool {
        self.life.current() != REST && (self.tool.busy() || !self.tool.selection().is_empty())
    }

    /// The id of the mode it is in.
    pub(super) fn mode_id(&self) -> String {
        self.own_mode().map_or_else(|| self.mode.id().to_owned(), |o| format!("{OWN}{}", o.name))
    }

    /// Every group of a drawing once, `first`'s before the others'.
    fn all_groups(first: Mode) -> impl Iterator<Item = &'static Group> {
        let others = Mode::ALL.into_iter().filter(move |&m| m != first && m.profile().on_drawing());
        let mut all: Vec<&'static Group> = Vec::new();
        for g in std::iter::once(first).chain(others).flat_map(|m| m.profile().groups) {
            if !all.iter().any(|o| o.id == g.id) {
                all.push(g);
            }
        }
        all.into_iter()
    }

    /// Whether the mode shows a row in this group: one of ours all of the group, one's own what is on its list, each
    /// under the first key that lists it.
    fn shows(&self, g: &'static Group, row: &CommandSpec) -> bool {
        let lists = |g: &&Group| g.rows.iter().any(|r| r.id == row.id);
        let first = || Self::all_groups(self.mode).find(lists).is_some_and(|f| f.id == g.id);
        self.own_mode().is_none_or(|own| own.has(row) && first())
    }

    /// Whether the program has 3D to see a solid or a building in, or the row makes neither.
    pub(super) fn seen(&self, row: &CommandSpec) -> bool {
        !matches!(row.family, Family::Solid | Family::Building) || self.program.modes.contains(&Mode::Solid)
    }

    /// Whether a row runs in the mode by its key. Tab runs in 3D for a tool that works there, as it goes through its ways.
    pub(super) fn runs(&self, row: &CommandSpec) -> bool {
        if row.id == ludwig_ops::table::pad::CYCLE.id && !self.profile().on_drawing() {
            let (there, row) = (self.profile(), self.entry.cmd);
            let own = there.group_of(row).is_some() && !there.opens_drawing(row);
            return self.life.current() != REST && self.works() && (own || self.tool.aims());
        }
        self.own_mode().map_or_else(|| self.profile().runs(row), |o| o.has(row) || modes::modes(row).next().is_none())
    }

    /// The modes a person made, for the switch.
    pub(super) fn own_views(&self) -> Vec<OwnView> {
        let view = |(i, own): (usize, &OwnMode)| {
            let mode = own.mode().filter(|m| self.program.modes.contains(m))?;
            let built = |id: &String| self.catalogue.entries().iter().any(|e| e.cmd.id == *id);
            let whole = self.catalogue.hosted() || own.rows.iter().all(built);
            let state = if whole { self.state(mode) } else { ModeState::Asleep };
            let (id, name) = (format!("{OWN}{}", own.name), own.name.clone());
            Some(OwnView { id, name, from: mode.id(), on: self.own_at == Some(i), state })
        };
        self.own_modes.iter().enumerate().filter_map(view).collect()
    }

    /// The tools a mode of one's own can have; none unless one is being made.
    pub(super) fn offer(&self) -> Vec<Offer> {
        let mut offers: Vec<Offer> = Vec::new();
        for g in Self::all_groups(self.program.modes[0]).filter(|_| self.offering) {
            let built = |r: &CommandSpec| self.seen(r) && self.catalogue.entries().iter().any(|e| e.cmd == r);
            let new = |r: &CommandSpec| !offers.iter().any(|o| o.rows.iter().any(|e| e.id == r.id));
            let rows = g.rows.iter().filter(|r| built(r) && new(r)).map(|r| EntryView {
                id: r.id,
                name: r.name,
                by: String::new(),
                alone: false,
            });
            let rows: Vec<_> = rows.collect();
            match offers.iter_mut().find(|o| o.name == g.name) {
                Some(same) => same.rows.extend(rows),
                None if rows.is_empty() => {}
                None => offers.push(Offer { name: g.name, rows }),
            }
        }
        offers
    }

    /// Takes the modes a person made, all of them: what has no name or a taken one, or started as none of ours, drops out. The mode
    /// it is in stays, also under a new name; a mode that is gone gives way to the one it started as.
    pub(super) fn set_own_modes(&mut self, own: Vec<OwnMode>) {
        let was = self.own_mode().map(|o| o.name.clone());
        let same = own.len() == self.own_modes.len();
        self.own_modes.clear();
        for mut o in own {
            o.name = o.name.trim().to_owned();
            let Some(mode) = o.mode().filter(|_| !o.name.is_empty()) else { continue };
            if self.own_modes.iter().any(|x| x.name == o.name) {
                continue;
            }
            if o.rows.is_empty() {
                o.rows = mode.profile().groups.iter().flat_map(|g| g.rows).map(|r| r.id.to_owned()).collect();
            }
            self.own_modes.push(o);
        }
        let named = was.and_then(|name| self.own_modes.iter().position(|o| o.name == name));
        self.own_at = named.or(self.own_at.filter(|&i| same && i < self.own_modes.len()));
        self.changed.chrome = true;
    }

    pub(super) fn profile(&self) -> &'static Profile {
        self.mode.profile()
    }

    /// The entries a group lists in the mode: its rows' in order, each row's variants after its own. What makes a
    /// solid is listed only where the program has 3D to see it in.
    pub(super) fn entries_of(&self, g: &'static Group) -> impl Iterator<Item = &'static Entry> + '_ {
        g.rows
            .iter()
            .filter(move |r| self.seen(r) && self.shows(g, r))
            .flat_map(move |r| self.catalogue.of_row(self.mode, r))
    }

    /// The group of the mode that lists this entry.
    pub(super) fn group_of(&self, e: &'static Entry) -> Option<&'static Group> {
        // An entry that opens another mode stays at rest behind this one.
        if self.in_space && self.profile().opens_drawing(e.cmd) {
            return None;
        }
        let listed = |g: &&Group| g.rows.iter().any(|r| r.id == e.cmd.id);
        self.groups().filter(listed).find(|g| self.entries_of(g).any(|x| std::ptr::eq(x, e)))
    }

    /// A group's last used entry, or its first; `None` while nothing in it is built.
    pub(super) fn last_in(&self, g: &'static Group) -> Option<&'static Entry> {
        let last = self.last.get(g.id).and_then(|id| self.entries_of(g).find(|e| e.id == *id));
        last.or_else(|| self.entries_of(g).next())
    }

    /// The mode's groups, and in one of one's own the others' after them.
    fn groups(&self) -> impl Iterator<Item = &'static Group> + use<> {
        let all = if self.own_at.is_some() { usize::MAX } else { self.profile().groups.len() };
        Self::all_groups(self.mode).take(all)
    }

    /// The groups the rail shows: the mode's, less those with nothing built.
    pub(super) fn rail(&self) -> impl Iterator<Item = &'static Group> + '_ {
        self.groups().filter(|g| self.last_in(g).is_some())
    }

    pub(super) fn state(&self, mode: Mode) -> ModeState {
        let tools = mode == Mode::Sketch || self.catalogue.hosted();
        if mode.profile().awake && tools { ModeState::Ready } else { ModeState::Asleep }
    }

    /// The mode switch: the program's modes that do something, none while fewer than two do. A key that does
    /// nothing does not show (V37).
    pub(super) fn modes(&self) -> Vec<ModeView> {
        let modes: Vec<_> = (self.program.modes.iter())
            .map(|&m| ModeView {
                id: m.id(),
                name: self.program.word(m),
                on: m == self.mode && self.own_at.is_none(),
                state: self.state(m),
            })
            .filter(|v| v.state != ModeState::Asleep)
            .collect();
        if modes.len() < 2 { Vec::new() } else { modes }
    }

    /// Takes a mode the program offers, if it is ready: other keys, over the views as they are (V411). A command that is begun goes on.
    /// Else the mode opens with the tool it was left with; at first the group that draws gives its last used one, or in a mode of
    /// one's own that has none of it the first key that does, and a mode that has no such group rests. A sketch alone is a sheet of
    /// its own: it is drawn on flat, and the view from before is in hand again when it is left.
    pub(super) fn set_mode(&mut self, id: &str) -> Result<(), PadError> {
        let own = id.strip_prefix(OWN).and_then(|name| self.own_modes.iter().position(|o| o.name == name));
        let mode = own
            .map_or_else(|| Mode::of(id), |i| self.own_modes[i].mode())
            .filter(|m| self.program.modes.contains(m))
            .ok_or(PadError::Invalid("the program offers no such mode"))?;
        if self.state(mode) != ModeState::Ready {
            return Err(PadError::Invalid("the mode is not ready"));
        }
        if (mode, own) == (self.mode, self.own_at) {
            return Ok(());
        }
        self.layer_ends();
        let was = self.mode;
        self.left[was as usize] = Some(self.entry);
        (self.mode, self.own_at) = (mode, own);
        self.changed.chrome = true;
        if mode == Mode::Sketch {
            self.under_sketch = std::mem::take(&mut self.in_space);
        } else if was == Mode::Sketch {
            self.in_space |= std::mem::take(&mut self.under_sketch);
        }
        if mode != Mode::Sketch {
            self.drops_the_sketch(None);
        }
        if mode == Mode::Design || (mode != Mode::Sketch && self.over_the_model()) {
            self.leaves_the_sketch();
        }
        // Between 2D and 3D what is begun, waits for its things or is selected is the hand's and no mode's.
        if ![mode, was].contains(&Mode::Sketch)
            && (self.gathering || self.tool.busy() || !self.tool.selection().is_empty())
        {
            return Ok(());
        }
        let left = self.left[mode as usize].filter(|e| self.group_of(e).is_some());
        if left.is_none() && self.profile().draws.is_none() {
            return self.pick(REST.id);
        }
        let draws = || self.rail().find(|g| self.profile().draws.is_some_and(|d| d.id == g.id));
        let any = || self.rail().find(|g| g.id != modes::SELECT.id);
        let next = left.or_else(|| draws().or_else(any).and_then(|g| self.last_in(g)));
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
