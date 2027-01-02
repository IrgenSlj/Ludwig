//! The pad's commands in their lifecycle (`ludwig_ops::life`, `docs/COMMANDS.md`). The machine decides; this
//! module carries out its steps on the pad: keep or drop what the tool has in progress, take a tool in hand, lay
//! an instrument or take it away, run a command at once. The rail, the keys and the agent all come in here.

use super::assist::ASSIST;
use super::by_layer::BY_LAYER;
use super::by_thing::BY_THING;
use super::choose::CHOOSE;
use super::chosen::PROPERTIES;
use super::gather::PREVIOUS;
use super::group::{back, front};
use super::lock::LOCK;
use super::painter::{Of, To};
use super::points::POINTS;
use super::sheets::is_plan;
use super::zooming::WAYS;
use super::{Pad, PadError};
use crate::gesture::Point;
use crate::tool::catalogue::{Catalogue, Entry, Kind};
use crate::tool::{Act, Aim, Event, Outcome, Things, Tool};
use ludwig_book::Point2;
use ludwig_book::grid::GridId;
use ludwig_book::model::{Sheet, SheetKind};
use ludwig_book::pen::{Change, Opacity, Outline};
use ludwig_book::placed::{figures, is_figure, stands};
use ludwig_ops::modes::{DRAGS_POINT, DRAGS_SOLIDS};
use ludwig_ops::table::{ludwig as l, pad as p, shared as s};
use ludwig_ops::{CommandSpec, Family, Input, Life, REST, Seen, Step, Steps};

/// What an instant command does on the pad, given the chord that ran it (empty when run by id); `None` where the
/// client does it.
type Run = Option<fn(&mut Pad, &str)>;
pub(super) type Instant = (&'static CommandSpec, Run);

/// The commands the pad runs at once, and what each does here. Save and open are the client's: it has the files.
static INSTANTS: [Instant; 42] = [
    (&s::UNDO, Some(|p, _| p.undo(true))),
    (&s::REDO, Some(|p, _| p.undo(false))),
    (
        &s::ZOOM_FIT,
        Some(|p, _| {
            if !p.zoom_selection() {
                p.go_home()
            }
        }),
    ),
    (&s::ZOOM, Some(|p, _| p.zoom_waits())),
    (&s::ZOOM_SELECTION, Some(|p, _| p.show_all())),
    (&s::SET_HOME, Some(|p, _| p.set_home())),
    (&s::FULL_SCREEN, Some(|p, _| p.full = !p.full)),
    (
        &s::PRESENT,
        Some(|p, _| {
            p.presenting = !p.presenting;
            p.values_home();
        }),
    ),
    (&s::ZOOM_IN, Some(|p, _| p.step(true))),
    (&s::ZOOM_OUT, Some(|p, _| p.step(false))),
    (&s::DELETE, Some(|p, key| p.erase(key))),
    (&s::GROUP, Some(|p, _| p.group(true))),
    (&s::UNGROUP, Some(|p, _| p.group(false))),
    (&s::TO_FRONT, Some(|p, _| p.reorder(front))),
    (&s::TO_BACK, Some(|p, _| p.reorder(back))),
    (&p::CYCLE, Some(|p, _| p.cycle())),
    (&p::CYCLE_BACK, Some(|p, _| p.cycle_back())),
    (&p::CLOSE, Some(|p, _| p.close())),
    (&p::SWAP_COLOURS, Some(|p, _| p.change(Change::Swap))),
    (&p::DEFAULT_COLOURS, Some(|p, _| p.change(Change::Defaults))),
    (&p::NO_STROKE, Some(|p, _| p.change(Change::Outline(Outline::None)))),
    (&p::SMALLER, Some(|p, _| p.resize(false))),
    (&p::LARGER, Some(|p, _| p.resize(true))),
    (&p::FAINTER, Some(|p, _| p.step_opacity(false))),
    (&p::STRONGER, Some(|p, _| p.step_opacity(true))),
    (&p::OPACITY, Some(|p, key| p.digit(Of::Opacity, key))),
    (&p::STEADINESS, Some(|p, key| p.digit(Of::Steadiness, key))),
    (&p::NEXT_MEDIUM, Some(|p, _| p.medium(To::Next))),
    (&p::LAST_MEDIUM, Some(|p, _| p.medium(To::Last))),
    (&p::MEDIUM_BEFORE, Some(|p, _| p.medium(To::Before))),
    (&p::FIRST_MEDIUM, Some(|p, _| p.medium(To::First))),
    (&l::ORBIT, None),
    (&s::SAVE, None),
    (&s::OPEN, None),
    (&s::EXPORT, None),
    (&l::LAYERS, None),
    (&l::LOOK_DRAWING, None),
    (&l::LOOK_PAPER, None),
    (&l::LOOK_WHITE, None),
    (&l::LOOK_SEE_THROUGH, None),
    (&l::LOOK_LINES, None),
    (&l::LOOK_ELEMENT, None),
];

/// Those, and the other ways of Zoom.
fn instants() -> impl Iterator<Item = &'static Instant> {
    let ways = WAYS.iter().map(|(_, way)| way).filter(|(c, _)| **c != s::ZOOM_SELECTION);
    INSTANTS
        .iter()
        .chain(ways)
        .chain(PREVIOUS)
        .chain(LOCK)
        .chain(BY_LAYER)
        .chain(BY_THING)
        .chain(PROPERTIES)
        .chain(CHOOSE)
        .chain(ASSIST)
        .chain(POINTS)
}

/// What a program's row does by hand with nothing said beside it.
type Bare = fn(&mut Pad) -> Result<(), PadError>;

/// The rows that a panel has a key for too, or a window, run by their name.
static BARE: [(&CommandSpec, Bare); 4] = [
    (&l::MATERIAL, Pad::show_materials),
    (&l::NEW_FIGURE, |p| p.new_figure(String::new())),
    (&l::NEW_SHEET, |p| p.new_sheet(SheetKind::Paper, String::new())),
    (&l::VIEW, Pad::show_scenes),
];

/// Every command a session with `catalogue` hosts: its rail's and those it runs at once. Variants share their
/// command.
pub fn hosted(catalogue: &Catalogue) -> impl Iterator<Item = &'static CommandSpec> + use<> {
    let mut rail: Vec<&'static CommandSpec> = Vec::new();
    for e in catalogue.entries() {
        if !rail.contains(&e.cmd) {
            rail.push(e.cmd);
        }
    }
    for (c, _) in instants() {
        if !rail.contains(c) {
            rail.push(c);
        }
    }
    rail.into_iter()
}

/// Whether the pad runs this row at once, and the client does where the mode shows no drawing.
pub(super) fn is_instant(row: &CommandSpec) -> bool {
    instants().any(|(c, _)| *c == row)
}

/// Whether only a program calls the row: a hand has a panel or a key of the page's for it.
pub(super) fn is_called(catalogue: &Catalogue, row: &CommandSpec) -> bool {
    let instant = catalogue.entries().iter().any(|e| e.cmd == row && matches!(e.kind, Kind::Instant(_)));
    instant && !is_instant(row) && !BARE.iter().any(|(c, _)| *c == row)
}

/// Whether the row is the client's to run: it has the files.
pub(super) fn is_clients(row: &CommandSpec) -> bool {
    INSTANTS.iter().any(|(c, run)| *c == row && run.is_none())
}

impl Pad {
    /// Picks an entry by id as the mode takes it, or a group of the mode by id: its last used entry. The key of the
    /// tool in hand, tapped again, puts it down: the pad rests in select.
    pub(super) fn pick(&mut self, name: &str) -> Result<(), PadError> {
        self.zoom_ends();
        self.look_ends();
        self.layer_ends();
        let entry = self
            .catalogue
            .find_in(self.mode, name)
            .or_else(|| self.rail().find(|g| g.id == name).and_then(|g| self.last_in(g)))
            .ok_or_else(|| PadError::UnknownTool(name.to_owned()))?;
        if entry.aid().is_none() && std::ptr::eq(entry, self.current()) {
            let steps = self.life.step(Input::Again(entry.cmd));
            if !steps.is_empty() {
                self.changed.chrome = true;
                return self.carry(steps, None, "");
            }
        }
        self.start(entry);
        Ok(())
    }

    /// Runs a command of the table by id, or a rail entry by its own. A command the rail offers in variants (the
    /// eraser's ways) runs as the variant last picked.
    pub(super) fn run_id(&mut self, id: &str, key: &str) -> Result<(), PadError> {
        self.fits_end();
        self.ask_ends();
        let for_home = self.home_waits();
        self.zoom_ends();
        let row = self.catalogue.of(self.mode).find(|e| e.cmd.id == id);
        if id == s::DELETE.id && self.idle() && !self.modelled().solids.is_empty() {
            self.erase_solids();
            return Ok(());
        }
        // The chord says whether it asks for its things.
        if self.erases(id) {
            let steps = self.life.step(Input::Start(&s::DELETE));
            return self.carry(steps, None, key);
        }
        if let Some(e) = row {
            let last = self.group_of(e).and_then(|g| self.last_in(g)).filter(|l| l.cmd == e.cmd);
            self.start(last.or_else(|| self.catalogue.find_in(self.mode, id)).unwrap_or(e));
            return Ok(());
        }
        if let Some(e) = self.catalogue.find_in(self.mode, id) {
            self.start(e);
            return Ok(());
        }
        let (cmd, _) = instants().find(|(c, _)| c.id == id).ok_or_else(|| PadError::UnknownTool(id.into()))?;
        let steps = self.life.step(Input::Start(cmd));
        let ran = self.carry(steps, None, key);
        if for_home {
            self.home_chosen(id);
        }
        ran
    }

    /// Starts an entry's command. Another preset of the command in hand keeps what is in progress and takes over.
    pub(super) fn start(&mut self, entry: &'static Entry) {
        let asks = Self::gathers(entry) || self.erases(entry.id);
        if entry.cmd.needs.selection && !asks && self.holds_none() {
            return self.refuse("nothing is selected".into());
        }
        if !self.lies_on_one(entry) {
            return;
        }
        if matches!(entry.kind, Kind::Instant(_)) {
            if INSTANTS.iter().any(|(c, _)| *c == entry.cmd) {
                let steps = self.life.step(Input::Start(entry.cmd));
                let _ = self.carry(steps, None, "");
                return;
            }
            if let Some((_, run)) = BARE.iter().find(|(c, _)| *c == entry.cmd) {
                return run(self).unwrap_or_else(|e| self.refuse(e.to_string()));
            }
            return self.refuse(format!("{} has a key of its own", entry.name));
        }
        if let Some(g) = self.group_of(entry) {
            self.last.insert(g.id, entry.id);
        }
        self.looks_further(entry.cmd);
        self.finds_its_view(entry);
        if entry.cmd != REST {
            self.line.at_once = None;
        }
        self.changed.chrome = true;
        let out = entry.aid().is_some_and(|kind| self.in_sight(kind));
        let steps = self.life.step(if out { Input::Again(entry.cmd) } else { Input::Start(entry.cmd) });
        let tool = entry.aid().is_none();
        if tool && steps.is_empty() && !std::ptr::eq(entry, self.entry) {
            // The same command again, as another entry: a preset keeps the tool (and a line in progress), a
            // variant of another kind (the eraser's ways) puts its own in hand.
            self.put_down();
            if entry.kind != self.entry.kind
                && let Some(tool) = entry.make()
            {
                self.end_run();
                self.tool = tool;
            }
            self.entry = entry;
            self.recall();
        }
        let _ = self.carry(steps, Some(entry), "");
        if tool {
            self.style = entry.preset(self.style);
        }
    }

    /// `[` or `]`: the size the tool in hand reads (the pen's, the circle eraser's) a ladder stop down or up.
    fn resize(&mut self, up: bool) {
        let mut style = self.style();
        let Some((control, _)) = self.entry.kind.sized(&style) else {
            self.step_number(up);
            return;
        };
        let size = style.size(control);
        *size = size.step(up);
        self.wear(style);
        self.changed.chrome = true;
    }

    /// Shift+`[` or Shift+`]`: the opacity to the next tenth down or up, 10 % to full.
    fn step_opacity(&mut self, up: bool) {
        let is = self.shown().pen.opacity;
        let tenths = is.fraction() * 10.0;
        let next = if up { tenths.floor() + 1.0 } else { tenths.ceil() - 1.0 };
        if let Some(o) = Opacity::new(next.clamp(1.0, 10.0) / 10.0)
            && o != is
        {
            self.change(Change::Opacity(o));
        }
    }

    /// Enter.
    pub(super) fn enter(&mut self) {
        if self.zoom_entered() {
            return;
        }
        if self.layer_goes()
            || self.go_on()
            || self.moves_lines()
            || self.life.current() == REST && (!self.tool.busy() || self.holds_solids()) && self.again()
        {
            return;
        }
        let none = self.none_picked();
        let steps = self.life.step(Input::Enter { busy: self.tool.busy() });
        let _ = self.carry(steps, None, "");
        none.into_iter().for_each(|said| self.refuse(said));
        self.changed.chrome = true;
    }

    /// Enter in the empty command line, and a quick secondary click with something in progress, the same in every mode: it finishes
    /// the command and leaves it, and at rest starts the last one again, on what is selected (B25, V149, V438); two fingers
    /// there open the keys that fit in Ludwig ([`Pad::secondary`]). Held, the button brings the values (C7), and a quick click sends them home.
    pub(super) fn aside(&mut self) {
        let resting = self.life.current() == REST;
        if self.zoom_ends()
            || self.layer_goes()
            || self.presenting
            || self.values_home()
            || self.go_on()
            || resting && (self.again() || self.tool.busy())
        {
            return;
        }
        let none = self.none_picked();
        let steps = self.life.step(Input::Finish { busy: self.tool.busy() });
        let _ = self.carry(steps, None, "");
        none.into_iter().for_each(|said| self.refuse(said));
        self.changed.chrome = true;
    }

    /// Starts the last command again, as it was picked and with the colour it had; whether there is one the mode runs.
    pub(super) fn again(&mut self) -> bool {
        let Some(c) = self.life.again() else { return false };
        // An instrument that is out needs no starting, and its key would take it away.
        !self.life.is_out(c) && self.run_id(c.id, "").is_ok()
    }

    /// A command works in the view in hand (V428): only what cannot be used there is brought to one where it can, and says why
    /// ([`Seen`]). What is drawn or made in 3D lies on a figure too, and in 2D what makes a solid: a page has none to make it from
    /// (V385).
    fn finds_its_view(&mut self, entry: &'static Entry) {
        let makes = matches!(entry.cmd.family, Family::Solid | Family::Building);
        let why = match entry.cmd.needs.seen {
            Seen::Flat(why) if self.in_space => {
                self.in_space = false;
                why
            }
            Seen::Plan(why) => {
                if !self.finds_a_drawing(true) {
                    return;
                }
                why
            }
            _ => {
                let bare = !self.book.sheet(&self.sheet).is_some_and(is_figure);
                if self.in_space && entry.cmd != REST || makes && bare {
                    self.finds_a_drawing(false);
                }
                return;
            }
        };
        self.brought(entry.cmd, why);
    }

    /// Says why a command brought the hand to another view.
    pub(super) fn brought(&mut self, cmd: &CommandSpec, why: &str) {
        let name = self.book.sheet(&self.sheet).map(|s| s.head.name.clone()).unwrap_or_default();
        self.report(format!("{} {why}: {name} is in hand now", cmd.name));
    }

    /// What is made in the model stands on a drawing, some of it on a floor plan alone: where the sheet in hand is none, the plan that was
    /// in hand last is turned to, else the first that is free, and with none one is begun. Whether it was turned to.
    fn finds_a_drawing(&mut self, plan: bool) -> bool {
        if self.book.sheet(&self.sheet).is_some_and(if plan { is_plan } else { stands }) {
            return false;
        }
        let free = || figures(&self.book).filter(|s| is_plan(s) && !s.head.hidden && !s.head.locked);
        let last = free().find(|s| self.plan.as_ref() == Some(&s.id()));
        let there = last.or_else(|| free().next()).map(Sheet::id);
        self.put_down();
        self.drops_the_sketch(there.as_ref());
        match there {
            Some(id) => self.turn_to(id),
            None => drop(self.new_figure(String::new())),
        }
        true
    }

    /// Beside 3D an empty page gives way to a drawing in the model's own millimetres, on which an outline becomes a solid (V390); a
    /// page with something on it stays, and so does a sketch.
    pub(super) fn beside_solids(&mut self) {
        let empty = |s: &Sheet| s.head.kind == SheetKind::Paper && s.live().next().is_none();
        if self.book.sheet(&self.sheet).is_some_and(empty) {
            self.finds_a_drawing(false);
        }
    }

    /// Escape. A line half drawn ends there and stays (V244). With nothing in progress it first brings the keys back, then leaves full screen; then, with no instrument's turn, the tool is
    /// put down and the pad rests in select.
    pub(super) fn esc(&mut self) {
        self.changed.chrome = true;
        if self.fits_end()
            || self.ask_ends()
            || self.zoom_ends()
            || self.look_ends()
            || self.layer_ends()
            || self.line.asks.take().is_some()
            || self.places.let_half_go()
        {
            return;
        }
        if self.tune_restore() || self.turn_restore() || self.values_home() {
            return;
        }
        if (self.presenting || self.full) && !self.tool.busy() {
            let keys = std::mem::take(&mut self.presenting);
            self.full &= keys;
            return;
        }
        if self.leaves_grid() {
            return;
        }
        let busy = self.tool.busy();
        let steps = self.life.step(if self.tool.keeps() { Input::Stop } else { Input::Esc { busy } });
        let _ = self.carry(steps, None, "");
    }

    /// An instrument was taken off the desk by hand.
    pub(super) fn removed(&mut self, kind: crate::instrument::Kind) {
        if let Some(&e) = self.catalogue.entries().iter().find(|e| e.aid() == Some(kind)) {
            let steps = self.life.step(Input::Removed(e.cmd));
            let _ = self.carry(steps, None, "");
        }
    }

    /// Carries out the machine's steps. `entry` is the one picked, for the tool it puts in hand; `key` the chord that
    /// ran an instant.
    pub(super) fn carry(&mut self, steps: Steps, entry: Option<&'static Entry>, key: &str) -> Result<(), PadError> {
        // Taken before the tool in hand is put down: putting it down may let its selection go.
        let mut handed = self.leaves();
        let mut grid = self.of_grid();
        for step in steps {
            match step {
                Step::Keep => self.put_down(),
                Step::Drop => self.drop_pending(),
                Step::Hand(cmd) => {
                    let e = entry
                        .filter(|e| e.cmd == cmd)
                        .or_else(|| self.catalogue.entries().iter().find(|e| e.cmd == cmd).copied());
                    if let Some((e, tool)) = e.and_then(|e| Some((e, e.make()?))) {
                        self.beneath = None;
                        self.swap(e, tool, std::mem::take(&mut handed));
                        self.recall();
                        self.gives_grid(grid.take());
                    }
                }
                Step::Lay(cmd) | Step::Show(cmd) => {
                    if let Some(kind) = self.catalogue.of_aid(cmd).and_then(Entry::aid) {
                        self.lay(kind);
                    }
                }
                Step::Remove(cmd) => {
                    if let Some(kind) = self.catalogue.of_aid(cmd).and_then(Entry::aid) {
                        self.instruments.desk.remove(kind);
                    }
                }
                Step::Run(cmd) => {
                    let run = instants().find(|(c, _)| *c == cmd).and_then(|(_, run)| *run);
                    run.ok_or(PadError::Invalid("the page saves and opens files"))?(self, key);
                }
                Step::Begin(cmd) => {
                    // Only a host's plug brings an operator; it runs over the tool in hand.
                    let e = entry
                        .filter(|e| e.cmd == cmd)
                        .or_else(|| self.catalogue.entries().iter().find(|e| e.cmd == cmd).copied());
                    if let Some((e, op)) = e.and_then(|e| Some((e, e.make()?))) {
                        let was = self.entry;
                        let line = grid.as_ref().is_some_and(|(_, lines)| !lines.is_empty()) && cmd == &l::MOVE;
                        let handed = std::mem::take(&mut handed);
                        let under = if line { self.swap(e, op, handed) } else { self.begin(e, op, handed) };
                        self.recall();
                        self.beneath.get_or_insert((was, under));
                        self.gives_grid(grid.take());
                    }
                }
            }
            self.changed.chrome = true;
        }
        self.surface();
        Ok(())
    }

    /// Puts `tool` in hand for `entry` with these things picked, and returns the tool it replaces.
    pub(super) fn swap(&mut self, entry: &'static Entry, tool: Box<dyn Tool>, things: Things) -> Box<dyn Tool> {
        self.keep_things();
        // What the tool going down drew goes with it (edit paper's handles after Esc).
        self.apply(Outcome::clear());
        self.end_run();
        self.values_home();
        (self.line.asks, self.line.counted, self.line.way) = (None, None, None);
        self.line.lent = false;
        self.places.renew();
        (self.gathering, self.spent) = (false, false);
        self.lit.clear();
        self.asking = None;
        self.unpeeks();
        self.entry = entry;
        self.hands[0] = self.hands[0].wrapping_add(1);
        let old = std::mem::replace(&mut self.tool, tool);
        self.hold(things);
        self.changed.chrome = true;
        old
    }

    /// Once the machine has ended the operator in hand, brings back the tool it ran over, with its selection.
    pub(super) fn surface(&mut self) {
        if self.life.current().life == Life::Operator {
            return;
        }
        if let Some((entry, tool)) = self.beneath.take() {
            let (left, grid) = (self.leaves(), self.of_grid());
            self.swap(entry, tool, left);
            self.gives_grid(grid);
        }
    }

    /// What is chosen of a grid, and the keys of its lines.
    fn of_grid(&self) -> Option<(GridId, Vec<u32>)> {
        let grid = self.status.grid.clone()?;
        Some((grid, self.status.grid_lines.clone()))
    }

    /// The tool in hand gets it. It may be what the tool works on, so nothing is asked of its selection first.
    fn gives_grid(&mut self, of: Option<(GridId, Vec<u32>)>) {
        if let Some((grid, lines)) = of {
            let out = self.tell(&Act::Grid(grid, lines));
            self.apply(out);
        }
    }

    /// Enter with lines of the grid chosen begins to move them; whether there were any.
    pub(super) fn moves_lines(&mut self) -> bool {
        let lines = self.life.current() == REST && !self.status.grid_lines.is_empty();
        if lines {
            let steps = self.life.step(Input::Lend(&l::MOVE));
            let _ = self.carry(steps, None, "");
        }
        lines
    }

    /// What was pressed at `from` follows the pointer, which is at `to` now, in hand of the command that moves it: the line of the grid
    /// that is chosen, or the solids whose lines are picked in a section and the lines of other drawings that stand there, with Alt as copies.
    pub(super) fn drags_on(&mut self, from: Point2, to: Point) {
        let pull = self.tool.pulls().cloned().filter(|_| self.life.current() == REST);
        let picked = if pull.is_some() { Things::default() } else { self.modelled() };
        let solids = self.life.current() == REST && !(picked.solids.is_empty() && picked.away.is_empty());
        if solids {
            let steps = self.life.step(Input::Lend(DRAGS_SOLIDS[usize::from(to.mods.alt)]));
            let _ = self.carry(steps, None, "");
        }
        if let Some(pull) = &pull {
            let whole = pull.takes.is_none();
            let steps = self.life.step(Input::Lend(DRAGS_POINT[usize::from(whole)]));
            let _ = self.carry(steps, None, "");
            if !whole {
                let out = self.tell(&Act::Pull(pull.clone()));
                self.apply(out);
            }
        }
        if !(pull.is_some() || solids || self.moves_lines()) || self.life.current() == REST {
            return; // it is locked
        }
        self.dragged = true;
        for ev in [Event::Begin { p: Point { at: from, ..to }, count: 1, latched: false }, Event::Move { p: to }] {
            let out = self.run(Some(&ev), Aim::default());
            self.apply(out);
        }
    }

    /// What a drag began could not be done where it ended: no next pick could do better, so its command ends with it.
    pub(super) fn drag_fails(&mut self) {
        if self.life.current().life == Life::Operator {
            let steps = self.life.step(Input::Esc { busy: false });
            let _ = self.carry(steps, None, "");
        }
    }

    /// Drops what the tool has in progress, and any contact under way.
    fn drop_pending(&mut self) {
        let mut gestures = std::mem::take(&mut self.gestures);
        self.recognizer.release(&mut gestures);
        self.gestures = gestures;
        self.origin = None;
        let out = self.tool.abort();
        self.apply(out);
    }

    /// The entry whose key shows pressed: the tool in hand's, or the instrument's whose turn it is.
    pub(super) fn current(&self) -> &'static Entry {
        let cmd = self.life.current();
        if cmd == self.entry.cmd { self.entry } else { self.catalogue.of_aid(cmd).unwrap_or(self.entry) }
    }
}
