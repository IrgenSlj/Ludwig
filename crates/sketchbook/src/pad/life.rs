//! The pad's commands in their lifecycle (`ludwig_ops::life`, `docs/COMMANDS.md`). The machine decides; this
//! module carries out its steps on the pad: keep or drop what the tool has in progress, take a tool in hand, lay
//! an instrument or take it away, run a command at once. The rail, the keys and the agent all come in here.

use super::zooming::WAYS;
use super::{Pad, PadError};
use crate::tool::catalogue::{Catalogue, Entry, Kind, LUDWIG};
use crate::tool::{Act, Outcome, Select, Tool};
use ludwig_book::model::{ItemId, SheetKind};
use ludwig_book::pen::{Change, Opacity, Outline};
use ludwig_ops::table::{ludwig as l, pad as p, shared as s};
use ludwig_ops::{CommandSpec, Input, Life, REST, Step, Steps};

/// What an instant command does on the pad, given the chord that ran it (empty when run by id); `None` where the
/// client does it.
type Run = Option<fn(&mut Pad, &str)>;
pub(super) type Instant = (&'static CommandSpec, Run);

/// The commands the pad runs at once, and what each does here. Save and open are the client's: it has the files.
static INSTANTS: [Instant; 27] = [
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
    (&s::ZOOM, Some(|p, _| p.zoom_key())),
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
    (&s::DELETE, Some(|p, _| p.act(&Act::Delete))),
    (&s::GROUP, Some(|p, _| p.group(true))),
    (&s::UNGROUP, Some(|p, _| p.group(false))),
    (&s::TO_FRONT, Some(|p, _| p.raise())),
    (&p::CYCLE, Some(|p, _| p.act(&Act::Cycle))),
    (&p::CLOSE, Some(|p, _| p.close())),
    (&p::SWAP_COLOURS, Some(|p, _| p.change(Change::Swap))),
    (&p::DEFAULT_COLOURS, Some(|p, _| p.change(Change::Defaults))),
    (&p::NO_STROKE, Some(|p, _| p.change(Change::Outline(Outline::None)))),
    (&p::SMALLER, Some(|p, _| p.resize(false))),
    (&p::LARGER, Some(|p, _| p.resize(true))),
    (&p::FAINTER, Some(|p, _| p.step_opacity(false))),
    (&p::STRONGER, Some(|p, _| p.step_opacity(true))),
    (&p::OPACITY, Some(|p, key| p.digit_opacity(key))),
    (&l::ORBIT, None),
    (&s::SAVE, None),
    (&s::OPEN, None),
];

/// Those, and the other ways of Zoom.
fn instants() -> impl Iterator<Item = &'static Instant> {
    INSTANTS.iter().chain(WAYS.iter().map(|(_, way)| way).filter(|(c, _)| **c != s::ZOOM_SELECTION))
}

/// What a program's row does by hand with nothing said beside it.
type Bare = fn(&mut Pad) -> Result<(), PadError>;

/// The rows that a panel has a key for too, run by their name.
static BARE: [(&CommandSpec, Bare); 2] = [
    (&l::NEW_FIGURE, |p| p.new_figure(String::new())),
    (&l::NEW_SHEET, |p| p.new_sheet(SheetKind::Paper, String::new())),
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

/// Whether the row is the client's to run: it has the files.
pub(super) fn is_clients(row: &CommandSpec) -> bool {
    INSTANTS.iter().any(|(c, run)| *c == row && run.is_none())
}

impl Pad {
    /// Picks an entry by id as the mode takes it, or a group of the mode by id: its last used entry. The key of the
    /// tool in hand, tapped again, puts it down: the pad rests in select.
    pub(super) fn pick(&mut self, name: &str) -> Result<(), PadError> {
        self.zoom_ends();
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
        // Z twice.
        let id = if self.zoom_ends() && id == s::ZOOM.id { s::ZOOM_SELECTION.id } else { id };
        let row = self.catalogue.of(self.mode).find(|e| e.cmd.id == id);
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
        self.carry(steps, None, key)
    }

    /// Whether an entry's command has what it works on picked, when it starts with nothing selected.
    fn gathers(entry: &Entry) -> bool {
        LUDWIG && entry.cmd.needs.selection && matches!(entry.kind, Kind::Plug(_))
    }

    /// The command in hand goes on with what was picked for it, when it waits for that and something is.
    fn go_on(&mut self) -> bool {
        if !LUDWIG || !self.gathering || self.tool.selection().is_empty() {
            return false;
        }
        let items = self.tool.selection();
        let Some(tool) = self.entry.make() else { return false };
        self.swap(self.entry, tool, items);
        self.recall();
        self.surface();
        true
    }

    /// A solid picked in 3D is what the command in hand waits for, where it takes solids: it goes on with that one.
    pub(super) fn takes_solid(&mut self, act: &Act) -> bool {
        if !LUDWIG || !self.gathering {
            return false;
        }
        let Some(tool) = self.entry.make() else { return false };
        let waits = self.swap(self.entry, tool, Vec::new());
        let out = self.tell(act);
        let takes = !self.tool.selection().is_empty();
        if takes {
            self.apply(out);
            self.recall();
        } else {
            self.swap(self.entry, waits, Vec::new());
            self.gathering = true;
        }
        takes
    }

    /// Starts an entry's command. Another preset of the command in hand keeps what is in progress and takes over.
    pub(super) fn start(&mut self, entry: &'static Entry) {
        if entry.cmd.needs.selection && !Self::gathers(entry) && self.tool.selection().is_empty() {
            return self.refuse("nothing is selected".into());
        }
        if matches!(entry.kind, Kind::Instant(_)) {
            if INSTANTS.iter().any(|(c, _)| *c == entry.cmd) {
                let steps = self.life.step(Input::Start(entry.cmd));
                let _ = self.carry(steps, None, "");
                return;
            }
            if LUDWIG && let Some((_, run)) = BARE.iter().find(|(c, _)| *c == entry.cmd) {
                return run(self).unwrap_or_else(|e| self.refuse(e.to_string()));
            }
            return self.refuse(format!("{} has a key of its own", entry.name));
        }
        if let Some(g) = self.group_of(entry) {
            self.last.insert(g.id, entry.id);
        }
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
        let Some((control, _)) = self.entry.kind.sized(&style) else { return };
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

    /// A digit: the opacity in tens, 0 for full (the common design editors' keys).
    fn digit_opacity(&mut self, key: &str) {
        let tens = match key.parse::<u8>() {
            Ok(0) => 10,
            Ok(d) => d,
            Err(_) => return,
        };
        if let Some(o) = Opacity::new(f64::from(tens) / 10.0) {
            self.change(Change::Opacity(o));
        }
    }

    /// Enter.
    pub(super) fn enter(&mut self) {
        if self.zoom_ends() {
            return self.show_all();
        }
        if self.go_on() || !self.works() || self.life.current() == REST && !self.tool.busy() && self.again() {
            return;
        }
        let steps = self.life.step(Input::Enter { busy: self.tool.busy() });
        let _ = self.carry(steps, None, "");
        self.changed.chrome = true;
    }

    /// A quick secondary click, the same in every mode: it finishes the command and leaves it, and at rest starts the last one
    /// again, on what is selected (B25, V149). Held, the button brings the values (C7), and a quick click sends them home.
    pub(super) fn aside(&mut self) {
        let resting = self.life.current() == REST;
        if self.zoom_ends()
            || !self.works()
            || self.presenting
            || self.values_home()
            || self.go_on()
            || resting && (self.again() || self.tool.busy())
        {
            return;
        }
        let steps = self.life.step(Input::Finish { busy: self.tool.busy() });
        let _ = self.carry(steps, None, "");
        self.changed.chrome = true;
    }

    /// Starts the last command again, as it was picked and with the colour it had; whether there is one the mode runs.
    fn again(&mut self) -> bool {
        let Some(c) = self.life.again() else { return false };
        // An instrument that is out needs no starting, and its key would take it away.
        !self.life.is_out(c) && self.run_id(c.id, "").is_ok()
    }

    /// Whether the tool in hand has something to work on: a drawing in sight, or it is one of a mode without one.
    pub(super) fn works(&self) -> bool {
        self.profile().on_drawing() || self.group_of(self.entry).is_some()
    }

    /// Escape. With nothing in progress it first brings the keys back, then leaves full screen; then, with no instrument's turn, the tool is
    /// put down and the pad rests in select.
    pub(super) fn esc(&mut self) {
        self.changed.chrome = true;
        if self.zoom_ends() || self.line.asks.take().is_some() || self.places.let_half_go() {
            return;
        }
        // Behind a mode without a drawing the drawing's tool waits as it is; only presenting and full screen are there to
        // leave, and a tool of that mode's own.
        let on = self.works();
        if on && (self.tune_restore() || self.values_home()) {
            return;
        }
        if (self.presenting || self.full) && !(on && self.tool.busy()) {
            let keys = std::mem::take(&mut self.presenting);
            self.full &= keys;
            return;
        }
        if !on {
            return;
        }
        let steps = self.life.step(Input::Esc { busy: self.tool.busy() });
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
    fn carry(&mut self, steps: Steps, entry: Option<&'static Entry>, key: &str) -> Result<(), PadError> {
        // Taken before the tool in hand is put down: putting it down may let its selection go.
        let mut handed = self.tool.selection();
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
                        let bare = handed.is_empty() && Self::gathers(e);
                        let op = if bare { Box::new(Select::for_command()) } else { op };
                        let under = self.swap(e, op, std::mem::take(&mut handed));
                        self.gathering = bare;
                        self.recall();
                        self.beneath.get_or_insert((was, under));
                    }
                }
            }
            self.changed.chrome = true;
        }
        self.surface();
        Ok(())
    }

    /// Puts `tool` in hand for `entry` with the selection `items`, and returns the tool it replaces.
    fn swap(&mut self, entry: &'static Entry, tool: Box<dyn Tool>, items: Vec<ItemId>) -> Box<dyn Tool> {
        // What the tool going down drew goes with it (edit paper's handles after Esc).
        self.apply(Outcome::clear());
        self.values_home();
        self.line.asks = None;
        self.places.renew();
        self.gathering = false;
        self.entry = entry;
        let old = std::mem::replace(&mut self.tool, tool);
        let mut cx = cx!(self, self.entry);
        let out = self.tool.hand(items, &mut cx);
        self.apply(out);
        self.changed.chrome = true;
        old
    }

    /// Once the machine has ended the operator in hand, brings back the tool it ran over, with its selection.
    pub(super) fn surface(&mut self) {
        if self.life.current().life == Life::Operator {
            return;
        }
        if let Some((entry, tool)) = self.beneath.take() {
            let items = self.tool.selection();
            self.swap(entry, tool, items);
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
