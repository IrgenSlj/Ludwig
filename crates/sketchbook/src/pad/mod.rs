//! The pad: the single writer of one sketchbook session.
//!
//! [`Pad`] is the facade every client talks to. It owns the book and its history, the derived cache, the scene,
//! the active sheet and viewport, the recognizer, the aids, the active tool and the settings. Input goes in through
//! [`Pad::handle`], [`Pad::wheel`] and [`Pad::tick`]; everything else through [`Pad::command`]. Each returns the
//! [`Effects`] it had, and the client then pulls what changed: [`Pad::take_scene`], [`Pad::chrome`],
//! [`Pad::view`]. Screen px become sheet units here, once; past this point every layer works in sheet units. The
//! drafting desk sees raw input first (`desk`), then the recognizer, then the tool.
//!
//! The pad has no clock. Input carries its time; edits are stamped with the epoch given at start plus that time,
//! and nonces come from a seeded generator, so an input log replays to the same book.

/// What the tool of `$entry` reads and writes. Each field is borrowed on its own, so the tool itself is free to run.
macro_rules! cx {
    ($pad:ident, $entry:expr) => {{
        let (style, layer, layered) = $pad.on_hand($entry);
        crate::tool::Cx {
            book: &$pad.book,
            cache: &mut $pad.cache,
            sheet: &$pad.sheet,
            style,
            layer,
            layered,
            units_per_px: $pad.places.scale().unwrap_or(1.0 / $pad.view.px_per_unit),
            pointer: $pad.places.hand(),
            in_space: $pad.in_space,
            high: $pad.places.high(),
            held: $pad.places.hold(),
            assist: $pad.places.helped($pad.assist.now).shifted($pad.mods.shift),
            points: &$pad.points,
            ids: &mut $pad.ids,
            guide: ludwig_book::model::Guide::Hand,
            edge_ink: None,
            stabilization: None,
            epoch_ms: $pad.epoch_ms,
            notes: Vec::new(),
            aim: crate::tool::Aim::default(),
            follow: $pad.catalogue.follow(),
            engine: $pad.follower.as_mut(),
        }
    }};
}

mod agent;
mod answer;
mod ask;
mod assist;
mod back;
mod been;
mod by_layer;
mod call;
mod checks;
mod choose;
mod chosen;
mod chrome;
mod cockpit;
mod command;
mod desk;
mod display;
mod dropper;
mod envelope;
mod exchange;
mod fitting;
mod gather;
mod group;
mod height;
mod hints;
mod layers;
mod life;
mod line;
mod lined;
mod lock;
mod look;
mod made_by;
mod materials;
mod mode;
mod near;
mod once;
mod own_keys;
mod pane;
mod paper;
mod places;
mod plan;
mod play;
mod points;
mod prefs;
mod prints;
mod record;
mod run;
mod scenes;
mod settings;
mod sheets;
mod sight;
mod sketch;
mod steps;
mod summary;
mod tune;
mod values;
mod weight;
mod zoom;
mod zooming;

pub use agent::{AiKept, AiView, Ask, Pace, Said, Stand, Tab};
pub use ask::AskView;
pub use assist::{AssistView, Reassist, SignView};
pub use call::{Proposal, ProposalRefusal, ProposedChange, ProposedPaper, Request};
use checks::Tried;
pub use checks::{Check, Verdict};
pub use chrome::{Chrome, EntryView, KeyView, Notice, SheetView, StockView, WheelView};
pub use command::{Command, PadError, Tint};
pub use exchange::{Did, Reader, Voice, Word};
pub use fitting::FitsView;
pub use gather::{By, Solid, Takes};
pub(crate) use group::{back_call, delete_call, dissolve_call, front_call, named, tie_call};
pub use hints::Hint;
pub use layers::{Filed, LayerView, LayersView, Relayer};
pub use life::hosted;
pub use line::{LineKept, LineView, Spoken};
pub use look::Look;
pub use mode::{ModeState, ModeView, Offer, OwnMode, OwnView};
pub use own_keys::OwnKeys;
pub use pane::Pane;
pub(crate) use paper::setup_call;
pub use paper::{CUSTOM, ENDLESS, Restyle, new_page, new_sketch};
pub use plan::{Does, Plan, PlanStep};
pub use play::{Play, Played};
pub use points::{OfPicked, PointsTo, PointsView};
pub use prefs::{Blank, Prefs};
pub use prints::{PrintsView, Touched};
pub use record::InShort;
pub use settings::{Kept, To};
pub use steps::{Step, Steps};

use crate::aid::{AidCx, Aids};
use crate::gesture::{Gesture, Mods, Phase, Point, PointerInput, Recognizer, Resting, SETTLE_GRACE_MS, ViewMove};
use crate::scene::{Delta, Scene};
use crate::taps::{LiftOn, Pairs, Pointer};
use crate::tool::catalogue::{Catalogue, Entry};
use crate::tool::talk::Talk;
use crate::tool::{Act, Aim, Cx, Event, Ids, InSpace, Outcome, Seeks, Status, Style, Tool};
use crate::{Point2, Vec2};
use ludwig_book::cache::Cache;
use ludwig_book::edit::{self, Edit, Follower, History, Stamp};
use ludwig_book::gone;
use ludwig_book::layer::{LayerId, Own};
use ludwig_book::model::{Book, SheetId, SheetKind};
use ludwig_book::pen::Pen;
use ludwig_book::section::{self, Built};
use ludwig_book::view::{CSS_PX_PER_MM, Viewport};
use ludwig_ops::modes::{Mode, Program};

/// How a pad starts.
#[derive(Clone, Debug)]
pub struct Config {
    pub project: String,
    /// Seeds nonces and the id prefix; give each device or session its own.
    pub seed: u32,
    /// Wall-clock ms at input time zero.
    pub epoch_ms: f64,
    /// The tools on offer: the pad's, or a host's on top.
    pub catalogue: Catalogue,
}

/// What a call changed, so the client pulls only that.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Effects {
    /// The scene has queued changes: take them.
    pub scene: bool,
    /// Tool, style, history or sheet state changed: read the chrome.
    pub chrome: bool,
    /// The view transform changed: read it.
    pub view: bool,
    /// A tap series is open: call [`Pad::tick`] until this clears.
    pub tick: bool,
    /// The persisted book changed: schedule a save.
    pub book: bool,
    /// A press woke the resting keys where it landed: show them.
    pub wake: bool,
}

impl Effects {
    /// As bits: 1 scene, 2 chrome, 4 view, 8 tick, 16 book, 32 wake.
    pub fn bits(self) -> u32 {
        u32::from(self.scene)
            | u32::from(self.chrome) << 1
            | u32::from(self.view) << 2
            | u32::from(self.tick) << 3
            | u32::from(self.book) << 4
            | u32::from(self.wake) << 5
    }
}

/// A small deterministic generator for nonces (xorshift32).
#[derive(Clone, Copy, Debug)]
struct Nonces(u32);

impl Nonces {
    fn next(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }
}

/// The session.
pub struct Pad {
    book: Book,
    history: History,
    cache: Cache,
    scene: Scene,
    sheet: SheetId,
    view: Viewport,
    /// The size of what is worked on, screen px; its middle is at `view.at`.
    room: Vec2,
    lift: LiftOn,
    stabilization: Option<u32>,
    recognizer: Recognizer,
    aids: Aids,
    tool: Box<dyn Tool>,
    /// The rail entry in hand: its command, or a preset of it.
    entry: &'static Entry,
    /// The tool an operator in hand runs over, with its entry; it comes back when the operator ends.
    beneath: Option<(&'static Entry, Box<dyn Tool>)>,
    /// The operator in hand waits for what it works on: the select tool picks it.
    gathering: bool,
    /// How many tools have been in hand, and how many when the last press began: a contact is the tool's that had its press.
    hands: [u32; 2],
    /// What the last command worked on, for P.
    things: gather::Things,
    /// The lines that 3D shows.
    lines: lined::Lines,
    catalogue: Catalogue,
    /// Which command has the turn and which instruments are out (`ludwig_ops::life`).
    life: ludwig_ops::Lifecycle,
    /// The drafting instruments and what the current stroke has to do with them.
    instruments: desk::Instruments,
    /// The entry last used from each group, by the group's id (`ludwig_ops::modes`).
    last: std::collections::BTreeMap<&'static str, &'static str>,
    /// The tool each mode was left with, by the mode's place in [`Mode::ALL`].
    left: [Option<&'static Entry>; Mode::ALL.len()],
    /// The mode the rail shows; the program says which modes there are.
    mode: Mode,
    /// Whether 3D is the view in hand, and no drawing: the page says so, and no mode does (V411).
    in_space: bool,
    /// Whether it was before the sketch that is drawn now.
    under_sketch: bool,
    /// The modes a person made, and which of them it is in; `mode` is then the one that started as.
    own_modes: Vec<OwnMode>,
    /// What the window at the pointer has, where the person changed it.
    own_keys: Vec<OwnKeys>,
    own_at: Option<usize>,
    /// Whether the chrome lists the tools a mode of one's own can have: one is being made.
    offering: bool,
    program: &'static Program,
    /// What new marks are made with where no layer says otherwise ([`Pad::style`]).
    style: Style,
    /// The solids that the tool in hand was given last, for one that does not say itself which it works on: they stay lit.
    lit: Vec<gather::Solid>,
    /// The command in hand has changed the solids it works on: it lets them go.
    spent: bool,
    /// The layer picked for what is drawn.
    layer: Option<LayerId>,
    /// The one picked of a sketch's own (2.7); it counts while that sketch is in hand.
    sketch_layer: Option<LayerId>,
    /// The layer last touched to ask how it prints, and the page.
    touched: Option<(SheetId, LayerId)>,
    /// What the pen in hand has of its own on a layer, until another one takes its marks.
    own: (Option<LayerId>, Own),
    /// The pen of a tool that says its own look ([`crate::tool::Tool::look`]), so that the pen of the others stays as it is.
    apart: Option<Pen>,
    /// The revision that turning a size made last of what the tool in hand has made.
    turned: Option<u64>,
    /// What the tool in hand has made so far.
    run_made: run::Run,
    /// The floor plan that was in hand last, for what is made on one alone.
    plan: Option<SheetId>,
    /// Where the view was on the stacks of sheets left before.
    away: Vec<(sheets::Stack, Viewport)>,
    /// What the view was fitted to, while it stands so.
    fitted: Option<zoom::Fitted>,
    /// The view of the solids that a tool opened last.
    led: Option<sheets::Opened>,
    /// Zoom waits for what to show.
    zooming: Option<zooming::Zooming>,
    /// The next thing clicked gives the pen its look.
    dropper: Option<dropper::Dropper>,
    /// The views before this one.
    been: been::Been,
    /// A layer command waits for what tells its layer.
    asking: Option<by_layer::Asking>,
    /// Whether the properties window is open.
    properties: bool,
    /// The window that chooses by what things are.
    choosing: choose::Choosing,
    /// The window of the scenes is open.
    scenes: bool,
    /// The window of the materials is open.
    materials: bool,
    /// The material whose solids are lit, by its id.
    lit_material: Option<String>,
    /// What helps the hand to be exact, and its window.
    assist: assist::Assisting,
    /// The command in hand was begun by a drag, which is still under way.
    dragged: bool,
    /// Where what is picked shows its points, as far as it was said of a view or a thing.
    points: crate::tool::Points,
    /// The keys that fit what is chosen, while they are out.
    fitting: Option<fitting::Fitting>,
    /// Screen px per mm: nominal until the screen is calibrated.
    px_per_mm: f64,
    /// How the next paper sheet and the next trace sheet are cut.
    blanks: [Blank; 2],
    /// How the client draws the chrome (`ludwig_ops::display`).
    display: ludwig_ops::Display,
    /// The command line.
    line: line::Line,
    /// Where the tool in hand takes its places from (`places.rs`).
    places: places::Places,
    /// What it shows in the model (`sight.rs`).
    space: Option<Box<InSpace>>,
    /// What the next step of the tool in hand looks for in a 3D view.
    seeks: Seeks,
    /// What the tools were last set to (`settings.rs`).
    settings: Vec<Kept>,
    /// Full screen, with the keys as they are; not kept for the next session.
    full: bool,
    /// Presenting: the sheet alone, no key in sight. Not kept: a new session opens with its keys.
    presenting: bool,
    ids: Ids,
    nonces: Nonces,
    epoch_ms: f64,
    now_ms: f64,
    /// Where the current contact began, in sheet units (for aids).
    origin: Option<Point2>,
    mods: Mods,
    /// Shift is held for a finger, by its key beside the words.
    shift: bool,
    /// Pointers whose press woke resting keys, until they lift.
    waking: Vec<u32>,
    gestures: Vec<Gesture>,
    notice: Option<Notice>,
    /// Why the last press, and the contact and tap series it began, are kept from the tool.
    barred: Option<String>,
    /// Where the value keys were brought, screen px (C7, `near.rs`).
    values_at: Option<Point2>,
    /// The first thing picked, whose look the values show ([`Tool::held`]).
    held: Option<crate::tool::Away>,
    /// The last press sent them home: it and its tap series are kept from the tool.
    homing: bool,
    /// An Alt drag on the paper setting size or opacity (C2, `tune.rs`).
    tune: Option<tune::Tune>,
    /// The tool's status and words as the chrome last showed them.
    status: Status,
    words: Talk,
    changed: Effects,
    /// Moves with each change to the book: what a proposal is made on (`call.rs`).
    revision: u64,
    /// The rows of the sheets, for the revision and the sheet in hand.
    sheet_rows: once::Once<(u64, SheetId), Vec<SheetView>>,
    /// The last dry call's answer, until it is committed or the book changes.
    proposal: Option<call::Proposal>,
    proposal_sequence: u64,
    /// The proposals committed last and the revisions they made.
    committed: Vec<(String, u64)>,
    /// How many of the last steps, one after another, were a program's: those it may take back.
    own_steps: usize,
    /// Which of the steps are a program's, and which took others back.
    marks: Vec<back::Mark>,
    /// The sketch that a press or a view laid, until something comes onto it.
    laid: Option<sketch::Laid>,
    /// The drawing that was in hand before a sketch over the model, for when it is left.
    before: Option<SheetId>,
    /// The kind of what is chosen that Properties is about.
    only: Option<chosen::Only>,
    /// What a program beside the hand proposed last, and how the person answered.
    said: Vec<Said>,
    exchange: exchange::Exchange,
    /// What the program said it will do, as the person has it.
    planned: Option<Plan>,
    along: agent::Along,
    ai: AiKept,
    /// What the host of the program asks for, where the person has chosen no key.
    host_asks: Ask,
    /// The person shut the AI window on this visit.
    ai_shut: bool,
    session_seed: u32,
    /// How often a book was opened here: each time what a program read before holds no more.
    opened: u32,
    /// Brings the sections up to the parts, where the host has an engine ([`Pad::follow_with`]).
    follower: Option<Follower>,
}

impl Pad {
    #[expect(clippy::too_many_lines, reason = "one line for each field of the session")]
    pub fn new(config: Config) -> Self {
        let seed = config.seed.max(1);
        let mode = if config.catalogue.hosted() { Mode::Design } else { Mode::Sketch };
        let entry = config.catalogue.first_in(mode);
        let mut pad = Self {
            in_space: false,
            under_sketch: false,
            book: Book::new(config.project),
            history: History::default(),
            cache: Cache::default(),
            scene: Scene::new(),
            sheet: SheetId("sheet-1".into()),
            view: Viewport::new(Point2::default(), Point2::default(), CSS_PX_PER_MM),
            room: Vec2::ZERO,
            fitted: None,
            led: None,
            zooming: None,
            dropper: None,
            been: Default::default(),
            asking: None,
            properties: false,
            choosing: Default::default(),
            scenes: false,
            materials: false,
            lit_material: None,
            assist: Default::default(),
            dragged: false,
            points: Default::default(),
            fitting: None,
            lift: LiftOn::default(),
            stabilization: None,
            recognizer: Recognizer::new(LiftOn::default()),
            aids: Aids::standard(),
            tool: entry.make().expect("the first entry is a tool"),
            entry,
            beneath: None,
            gathering: false,
            hands: [0; 2],
            things: gather::Things::default(),
            lines: lined::Lines::default(),
            catalogue: config.catalogue,
            life: ludwig_ops::Lifecycle::new(entry.cmd),
            instruments: desk::Instruments::default(),
            last: Default::default(),
            left: Default::default(),
            mode,
            own_modes: Vec::new(),
            own_keys: Vec::new(),
            own_at: None,
            offering: false,
            program: &ludwig_ops::modes::PAD,
            style: entry.preset(Style::default()),
            lit: Vec::new(),
            spent: false,
            layer: None,
            sketch_layer: None,
            touched: None,
            own: Default::default(),
            apart: None,
            turned: None,
            run_made: Default::default(),
            plan: None,
            px_per_mm: CSS_PX_PER_MM,
            blanks: [Blank::for_kind(SheetKind::Paper), Blank::for_kind(SheetKind::Trace)],
            display: ludwig_ops::Display::default(),
            line: line::Line::default(),
            places: places::Places::default(),
            settings: Vec::new(),
            full: false,
            presenting: false,
            ids: Ids::new(format!("{seed:x}")),
            nonces: Nonces(seed),
            epoch_ms: config.epoch_ms,
            now_ms: 0.0,
            origin: None,
            mods: Mods::default(),
            shift: false,
            waking: Vec::new(),
            gestures: Vec::new(),
            away: Vec::new(),
            space: None,
            seeks: Seeks::Place,
            notice: None,
            barred: None,
            values_at: None,
            held: None,
            homing: false,
            tune: None,
            status: Status::default(),
            words: Talk::default(),
            changed: Effects::default(),
            revision: 0,
            sheet_rows: once::Once::default(),
            proposal: None,
            proposal_sequence: 0,
            committed: Vec::new(),
            own_steps: 0,
            laid: None,
            before: None,
            marks: Vec::new(),
            only: None,
            said: Vec::new(),
            exchange: exchange::Exchange::default(),
            planned: None,
            along: agent::Along::default(),
            ai: AiKept::default(),
            host_asks: Ask::Each,
            ai_shut: false,
            session_seed: seed,
            opened: 0,
            follower: None,
        };
        pad.first_sheet();
        pad.scene.sync(&pad.book, &pad.sheet, &mut pad.cache);
        if let Some(g) = pad.group_of(entry) {
            pad.last.insert(g.id, entry.id);
        }
        pad
    }

    pub fn book(&self) -> &Book {
        &self.book
    }

    /// Moves with each change to the book; a proposal names the one it was made on.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// The tools on offer, the host's included.
    pub fn catalogue(&self) -> &Catalogue {
        &self.catalogue
    }

    pub fn viewport(&self) -> &Viewport {
        &self.view
    }

    pub fn active_sheet(&self) -> &SheetId {
        &self.sheet
    }

    /// The view transform for painters, see [`Viewport::matrix`].
    pub fn view(&self) -> [f64; 6] {
        self.view.matrix()
    }

    /// The scene changes queued since the last take.
    pub fn take_scene(&mut self) -> Delta {
        self.scene.take()
    }

    /// The stamp of a change to the book.
    fn stamp(&mut self) -> Stamp {
        Stamp { nonce: self.nonces.next(), at_ms: (self.epoch_ms + self.now_ms).max(0.0) as u64 }
    }

    fn finish_call(&mut self) -> Effects {
        self.shift_ends();
        self.note_view(false);
        self.sync_desk();
        self.show_proposal();
        let busy = self.tool.busy();
        let turned = (self.changed.view || self.changed.chrome) && self.points_turned();
        if (!busy || self.changed.book || turned) && self.tune.is_none() {
            let mut cx = cx!(self, self.entry);
            let shown = if busy { self.tool.follow(&mut cx) } else { self.tool.refresh(&mut cx) };
            if let Some(d) = shown {
                self.scene.draft(&self.sheet, &d, &[]);
            }
        }
        self.show_looked();
        self.line.read();
        self.fit_again();
        self.scene.thin(&self.book, &self.sheet, self.shows_thin());
        let mut fx = std::mem::take(&mut self.changed);
        fx.scene = self.scene.dirty();
        self.recognizer.goes_on = self.tool.goes_on();
        fx.tick = self.recognizer.pending() || self.ask_waits();
        fx
    }

    /// One pointer event.
    pub fn handle(&mut self, input: &PointerInput) -> Effects {
        let held = self.shift && input.pointer == Pointer::Touch;
        let input = &PointerInput { mods: Mods { shift: held || input.mods.shift, ..input.mods }, ..*input };
        self.now_ms = self.now_ms.max(input.t_ms);
        self.mods = input.mods;
        self.places.point(input);
        if input.phase == Phase::Down {
            self.hand_on();
        }
        if self.wakes(input)
            || self.zoom_input(input)
            || self.look_input(input)
            || self.desk_input(input)
            || self.tune_input(input)
        {
            return self.finish_call();
        }
        self.contact(input);
        self.finish_call()
    }

    /// An event for the tool in hand, through the recognizer.
    fn contact(&mut self, input: &PointerInput) {
        // A press that sends the values home, and its series, never latches the pen.
        let homes = self.values_at.is_some() || self.homing;
        self.recognizer.latching = self.tool.latching() && !homes;
        self.recognizer.pairs = if homes { Pairs::Near } else { self.tool.pairs() };
        let was_latched = self.recognizer.latched();
        let mut gestures = std::mem::take(&mut self.gestures);
        self.recognizer.feed(input, &mut gestures);
        self.dispatch(&mut gestures);
        self.gestures = gestures;
        if self.recognizer.latched() != was_latched {
            self.changed.chrome = true;
        }
    }

    /// A press that wakes resting keys draws nothing, nor does its pointer until it lifts: one on a key's own place,
    /// or near a resting group but for a touch, since the hand rests near the keys (B20, T2).
    fn wakes(&mut self, e: &PointerInput) -> bool {
        let held = self.waking.contains(&e.id);
        if e.phase != Phase::Move {
            self.waking.retain(|&w| w != e.id);
        }
        let wake = e.phase == Phase::Down
            && (e.resting == Resting::On || e.resting == Resting::Near && e.pointer != Pointer::Touch);
        if wake {
            self.waking.push(e.id);
            self.changed.wake = true;
        }
        wake || held && e.phase != Phase::Down
    }

    /// A scroll at a screen point, by a trackpad or by what cannot be told from one: Ctrl zooms about the point, otherwise the sheet pans.
    pub fn wheel(&mut self, at: Point2, delta: Point2, mods: Mods, t_ms: f64) -> Effects {
        self.scroll(ViewMove::wheel(at, delta, mods), t_ms)
    }

    /// A mouse's wheel turned at a screen point: it zooms, and with Shift or Alt, or with the right button held, the sheet scrolls
    /// (V287, V318).
    pub fn notch(&mut self, at: Point2, delta: Point2, mods: Mods, t_ms: f64) -> Effects {
        let held = self.recognizer.rolled();
        if held {
            self.values_home();
        }
        self.scroll(ViewMove::notch(at, delta, Mods { shift: mods.shift || held && !mods.alt, ..mods }), t_ms)
    }

    fn scroll(&mut self, m: ViewMove, t_ms: f64) -> Effects {
        self.now_ms = self.now_ms.max(t_ms);
        self.hand_on();
        self.move_view(m);
        let mut gestures = std::mem::take(&mut self.gestures);
        self.recognizer.tick(t_ms, &mut gestures);
        self.dispatch(&mut gestures);
        self.gestures = gestures;
        self.finish_call()
    }

    /// Time passes with no input; settles tap series.
    pub fn tick(&mut self, t_ms: f64) -> Effects {
        self.now_ms = self.now_ms.max(t_ms);
        self.ask_at(t_ms - SETTLE_GRACE_MS);
        let mut gestures = std::mem::take(&mut self.gestures);
        self.recognizer.tick(t_ms, &mut gestures);
        self.dispatch(&mut gestures);
        self.gestures = gestures;
        self.finish_call()
    }

    fn move_view(&mut self, m: ViewMove) {
        self.ask_ends();
        self.view = m.of(self.view);
        self.changed.view = true;
        self.changed.chrome = true; // the shown scale
    }

    fn dispatch(&mut self, gestures: &mut Vec<Gesture>) {
        let mut events = Vec::new();
        for g in gestures.drain(..) {
            match g {
                Gesture::View(m) => {
                    if self.recognizer.panning() {
                        self.values_home();
                    }
                    self.move_view(m);
                }
                Gesture::Aside { at } => self.secondary(at, None, false),
                Gesture::Values { at, fingers } => self.values_here(at, fingers),
                _ => {}
            }
            if matches!(g, Gesture::View(_) | Gesture::Aside { .. } | Gesture::Values { .. }) {
                continue;
            }
            let Some(ev) = self.event_of(g) else { continue };
            self.guide_event(ev, &mut events);
            for ev in events.drain(..) {
                // A contact, and the tap series it opens, is let through or kept off whole, as its press began.
                // Hover passes: a tool latches only through a press it was given.
                if let Event::Begin { p, count, .. } = ev {
                    let homing = self.homing(count);
                    if !homing {
                        self.takes_a_sketch(p.at);
                    }
                    self.barred = if homing { None } else { self.barred_at(p.at) };
                    if let Some(why) = self.barred.clone() {
                        self.refuse(why);
                    }
                }
                let kept_off = (self.barred.is_some() || self.homing) && !matches!(ev, Event::Hover { .. });
                if !kept_off && self.blocked().is_none() {
                    self.feed(ev, Aim::default());
                }
                if matches!(ev, Event::End { .. } | Event::Cancel) {
                    self.let_go();
                }
            }
        }
    }

    /// The tool in hand gets the event; one that begins to drag what a command moves gives it to that.
    fn feed(&mut self, ev: Event, aim: Aim) {
        if let Some(why) = self.misses(&ev) {
            return self.refuse(why);
        }
        let out = self.run(Some(&ev), aim);
        let refused = out.refusal.is_some();
        self.apply(out);
        match ev {
            Event::Move { p } => {
                if let Some(from) = self.tool.drags() {
                    self.drags_on(from, p);
                }
            }
            Event::End { .. } if std::mem::take(&mut self.dragged) && refused => self.drag_fails(),
            _ => {}
        }
    }

    /// A gesture in screen px as a tool event in sheet units, through the aids.
    fn event_of(&mut self, g: Gesture) -> Option<Event> {
        let units_per_px = 1.0 / self.view.px_per_unit;
        let aided = self.tool.aided() && !self.held();
        // A tool with an anchor (the last vertex of a polyline) has the aids measure from it, its first press too.
        let anchor = self.tool.anchor();
        let point = |p: Point, origin: Option<Point2>, aids: &Aids, view: &Viewport| {
            let at = view.to_sheet(p.at);
            let at = if aided { aids.apply(&AidCx { origin, mods: p.mods, units_per_px }, at) } else { at };
            Point { at, ..p }
        };
        Some(match g {
            Gesture::Begin { p, count, latched } => {
                let p = match anchor {
                    Some(_) => point(p, anchor, &self.aids, &self.view),
                    None => Point { at: self.view.to_sheet(p.at), ..p },
                };
                self.origin = Some(p.at);
                Event::Begin { p, count, latched }
            }
            Gesture::Move { p } => Event::Move { p: point(p, anchor.or(self.origin), &self.aids, &self.view) },
            Gesture::End { p, tap } => {
                let p = point(p, anchor.or(self.origin), &self.aids, &self.view);
                self.origin = None;
                Event::End { p, tap }
            }
            Gesture::Cancel => {
                self.origin = None;
                Event::Cancel
            }
            Gesture::Settled { count, at } => Event::Settled { count, at: self.view.to_sheet(at) },
            Gesture::Hover { p } => Event::Hover { p: point(p, anchor, &self.aids, &self.view) },
            Gesture::View(_) | Gesture::Aside { .. } | Gesture::Values { .. } => return None,
        })
    }

    fn run(&mut self, ev: Option<&Event>, aim: Aim) -> Outcome {
        match ev {
            Some(Event::Begin { .. }) => self.hands[1] = self.hands[0],
            // A command that ended with the press gave the hand back: the release is no pick of the tool that is there now.
            Some(Event::End { .. } | Event::Settled { .. }) if self.hands[0] != self.hands[1] => {
                return Outcome::default();
            }
            _ => {}
        }
        // What begins with this event: what it seeks, asked before the tool goes on to the next step.
        let begins = ((!self.tool.busy()).then_some(self.seeks), self.flat());
        let draws = !self.in_space && self.draws();
        let guide = self.guide();
        let edge_ink = self.edge_ink();
        let stabilization = if self.held() { None } else { self.stabilization };
        let mut cx = Cx { guide, edge_ink, stabilization, aim, ..cx!(self, self.entry) };
        let Some(ev) = ev else { return self.tool.finish(&mut cx) };
        let out = self.tool.on(ev, &mut cx);
        // A click at rest selects: it is no place to measure from.
        if self.life.current() != ludwig_ops::REST {
            let (book, sheet) = (&self.book, &self.sheet);
            let there = |at| section::height_at(book, book.sheet(sheet).filter(|_| draws)?, at);
            self.places.note(ev, &cx.aim, self.tool.anchor(), begins, there);
        }
        out
    }

    /// C: the line in progress runs back to its first point and ends. Of Copy it asks how many.
    fn close(&mut self) {
        if !self.tool.closes() {
            return self.refuse("no line is being drawn to close".into());
        }
        if let Some(count) = self.talk().settings.iter().find(|s| s.name == "Copies") {
            self.line.asks = Some(count.name.clone());
            self.changed.chrome = true;
            return;
        }
        self.act(&Act::Close);
    }

    /// Passes a key or typed text to the tool.
    fn act(&mut self, act: &Act) {
        if let Some(why) = self.blocked() {
            return self.refuse(why);
        }
        let out = self.tell(act);
        self.apply(out);
        if matches!(act, Act::Cycle) {
            self.recall_numbers();
        }
        if matches!(act, Act::Cycle | Act::Text { .. }) {
            self.keep_settings();
        }
    }

    /// Applies a tool's outcome: commits its edits as one step, shows its draft, moves the view.
    fn apply(&mut self, mut out: Outcome) {
        self.scene.frame(&self.book, &self.sheet, self.tool.framing());
        out.edits.extend(self.as_high(&out.edits));
        let out = self.ran(out);
        let kept = !out.edits.is_empty();
        let before = self.revision;
        let ends = out.ends && self.run_made.is_last(before);
        if !kept || self.commit(out.edits) {
            if kept {
                if ends {
                    self.history.join();
                }
                self.run_made.made(ends, before, self.revision);
            }
            self.spent |= kept;
            if let Some(said) = out.said {
                if out.read {
                    self.line.reads = Some(said.clone());
                }
                self.report(self.seen_here(said));
            }
            if let Some(id) = &out.wears {
                self.look_of(id, None);
            }
            if let Some(id) = out.opens {
                self.led = Some(sheets::Opened { sheet: id.clone(), from: self.sheet.clone(), empty: true });
                self.turn_to(id);
            }
        }
        if let Some(mut d) = out.draft {
            self.seen_flat(&mut d, out.space.as_deref());
            self.scene.draft(&self.sheet, &d, &out.aside);
            self.space = self.drafted(&d.parts, out.space);
        }
        if let Some(s) = out.shift {
            self.view.centre = self.view.centre + s;
            self.changed.view = true;
        }
        let (status, words) = (self.tool.status(), self.talk());
        let takes = self.takes(&words);
        let seeks = self.tool.seeks(&cx!(self, self.entry));
        if self.seeks != seeks {
            self.seeks = seeks;
            self.changed.chrome = true;
        }
        let held = self.tool.held(&self.sheet);
        let anew = self.held != held;
        self.held = held;
        let slides = self.tool.grid_now().is_some();
        if anew || slides || status != self.status || words != self.words || takes != self.line.takes {
            (self.status, self.words, self.line.takes) = (status, words, takes);
            self.changed.chrome = true;
        }
        if let Some(message) = out.refusal {
            self.refuse(message.into());
        }
        // Only the operator whose turn it is ends itself: one put down as another starts leaves the turn as it is.
        if out.done && self.entry.cmd.life == ludwig_ops::Life::Operator && self.life.current() == self.entry.cmd {
            self.life.step(ludwig_ops::Input::Done);
            self.spent = true;
            self.surface();
        }
    }

    /// Tells the person something: why it did not happen, or what happened out of sight.
    /// Says why nothing was done.
    fn refuse(&mut self, text: String) {
        self.notes(text, true);
    }

    /// Says what was done.
    fn report(&mut self, text: String) {
        self.notes(text, false);
    }

    fn notes(&mut self, text: String, refused: bool) {
        let seq = self.notice.as_ref().map_or(1, |n| n.seq.wrapping_add(1));
        self.notice = Some(Notice { seq, text, refused });
        self.changed.chrome = true;
    }

    /// What a tool says on a drawing of a solid it made; who is in 3D sees it.
    fn seen_here(&self, mut said: String) -> String {
        let end = [": it shows in 3D", ": they show in 3D"].iter().find_map(|w| said.strip_suffix(w)).map(str::len);
        if let Some(end) = end.filter(|_| self.in_space) {
            said.truncate(end);
        }
        said
    }

    fn book_changed(&mut self) {
        self.revision += 1;
        self.own_steps = 0;
        self.changed.book = true;
    }

    /// Has the sections cut by the host from now on, in the step of each change (S1b).
    pub fn follow_with(&mut self, follower: Follower) {
        self.follower = Some(follower);
    }

    /// Cuts the sections again without a change of the book: the host's engine has just come.
    pub fn follow(&mut self) -> Effects {
        let stamp = self.stamp();
        if self.cut_again(stamp) {
            self.book_changed();
            self.scene.sync(&self.book, &self.sheet, &mut self.cache);
            self.changed.chrome = true;
        }
        self.finish_call()
    }

    /// Why `to` cannot stand in the book's place: a part of it has no solid that has one now. What the engine leaves open is
    /// a note: a part that had none before, or that it is not there yet to answer. The solids there would be come with it, and
    /// what lies at `points`. A call that touches no part does not ask, unless `asked` to.
    fn unbuilt(&mut self, to: &Book, asked: bool, points: &[[f64; 3]]) -> Result<Tried, String> {
        // As text, for which the code is there already.
        let made_from = |book: &Book| book.of_parts().to_json();
        let asks = |_: &&mut Follower| asked || !to.parts.is_empty() && made_from(to) != made_from(&self.book);
        let Some(engine) = self.follower.as_mut().filter(asks) else { return Ok(Default::default()) };
        let Some(Built { left, solids, held, apart, .. }) = engine.built(to, points) else {
            let note = Some("not tried as a solid yet: the engine is still loading".into());
            return Ok(Tried { note, ..Tried::default() });
        };
        let mut tried = Tried { solids: Some(solids), held, ..Tried::default() };
        if !left.is_empty() || !apart.is_empty() {
            let was = engine.built(&self.book, &[]).unwrap_or_default();
            if let Some(new) = left.iter().find(|l| !was.left.iter().any(|w| w.part == l.part)) {
                return Err(new.why.clone());
            }
            tried.note = left.first().map(|l| format!("still without a solid, {}", l.why));
            let mut seen: std::collections::HashSet<_> = was.apart.into_iter().collect();
            for pair in apart {
                if seen.insert(pair.clone()) {
                    tried.missed.push(pair);
                }
            }
        }
        Ok(tried)
    }

    fn cut_again(&mut self, stamp: Stamp) -> bool {
        let Some(follow) = &mut self.follower else { return false };
        let done = follow.follow(&mut self.book, &mut self.history, stamp);
        if let Some(why) = done.notice {
            self.refuse(why);
        }
        done.changed
    }

    /// Commit an edit batch and publish the resulting book and scene changes. A solid whose outline goes, goes with it.
    fn commit(&mut self, mut edits: Vec<Edit>) -> bool {
        let stamp = self.stamp();
        edits.extend(gone::delete(&self.book, &gone::bodiless(&self.book, &edits), &edits));
        edits.extend(gone::emptied(&self.book, &edits, &self.sheet));
        self.marks_end();
        match edit::commit(&mut self.book, &mut self.history, edits, stamp) {
            Ok(()) => {
                self.joins_the_sketch();
                self.cut_again(stamp);
                self.book_changed();
                self.scene.sync(&self.book, &self.sheet, &mut self.cache);
                self.changed.chrome = true;
                true
            }
            Err(e) => {
                self.refuse(e.to_string());
                false
            }
        }
    }

    /// Ends any contact, keeping what was drawn.
    fn release(&mut self) {
        let mut gestures = std::mem::take(&mut self.gestures);
        self.recognizer.release(&mut gestures);
        self.dispatch(&mut gestures);
        self.gestures = gestures;
    }

    /// Ends any contact (keeping what was drawn) and lets the tool keep what is pending, before a tool change,
    /// undo, or a sheet switch.
    fn put_down(&mut self) {
        self.release();
        let out = self.run(None, Aim::default());
        self.apply(out);
    }
}
