//! The tool catalogue: the pad's binding of the command table (`ludwig_ops::table`) to its rail.
//!
//! An entry binds one command row to a state machine and maybe a medium; the row says what the command is (id,
//! name, lifecycle, keys, what it needs), the entry how the pad offers it. The catalogue is data plus one factory
//! ([`Entry::make`]); nothing else switches on tool ids. A variant is an entry bound to its command under an id of its
//! own: "circle_eraser" is the erase command cutting what a circle covers. Colours and hatch patterns are values on
//! the rail, not entries: one pencil draws in every colour (E4), one hatch key lays every pattern (H5). The rail's
//! groups are the mode's (`ludwig_ops::modes`): a group lists its rows' entries, a row's variants after its own. Each
//! kind names the style controls it reads ([`Kind::controls`]), and the client shows only those. An instrument's
//! entry is an aid, not a tool: picking it lays the instrument on the desk, and the tool in hand stays.
//!
//! A session offers a [`Catalogue`]: the pad's entries, and a host's beside them (Ludwig's 2D tools). The mode says
//! whose entries a row takes ([`Catalogue::of`]): Sketch the pad's, Design the host's. A host's entry is a [`Plug`]:
//! the host's factory, so this crate never names the host's tools, and maybe the row's batch as a [`Call`].

use super::taper::WIDE_PX;
use super::{
    CIRCLE_PX, Compass, Dimensioner, Erase, Eraser, Framer, Freehand, Hand, Hatcher, Matcher, Polyline, Select, Style,
    Sweep, Sweeper, Taper, Tool, Writer, Writes,
};
use crate::Vec2;
use crate::instrument;
use core::fmt;
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::json::{Value, names};
use ludwig_book::layer;
use ludwig_book::media;
use ludwig_book::model::{Book, ItemId, SheetId};
use ludwig_book::paint::HATCH_PX;
use ludwig_book::pen::Medium;
use ludwig_book::pen::em_px;
use ludwig_book::used::UseDef;
use ludwig_ops::CommandSpec;
use ludwig_ops::modes::{Mode, SHAPES};
use ludwig_ops::table::{pad as p, shared as s};

/// A style control the client shows beside the tools.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Size,
    Dash,
    Colour,
    Pattern,
    /// A sticky note's paper.
    Paper,
    /// The drawer of papers a collage is cut from.
    Craft,
    /// The colours of a light.
    Glow,
    /// The circle eraser's size, and how wide a tape is.
    Radius,
    /// How see-through the marks are (C6).
    Opacity,
    /// A hatch's outline: none or a colour; its key carries the swap with the fill (H10).
    Outline,
    /// The section hatch's material, from the material catalogue.
    Material,
}

names!(Control {
    Size: "size",
    Dash: "dash",
    Colour: "colour",
    Pattern: "pattern",
    Paper: "paper",
    Craft: "craft",
    Glow: "glow",
    Radius: "radius",
    Opacity: "opacity",
    Outline: "outline",
    Material: "material",
});

/// Which state machine an entry runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Select,
    /// Match properties: takes one item's style and gives it to others (H6).
    Match,
    Hand,
    Freehand,
    Polyline,
    Erase(Erase),
    Hatch,
    /// The hatch command's sweeping ways: the regions a circle or a window takes (H8).
    Sweep(Sweep),
    Text,
    Sticky,
    /// A plain dimension: its number the length where the sheet is to scale, else typed (G4).
    Dimension,
    Compass,
    /// Lays paper tape and takes it off.
    Tape,
    Stencil,
    /// The sheet's paper by hand.
    Paper,
    /// Lays an instrument on the desk and keeps the tool in hand.
    Desk(instrument::Kind),
    /// A host's own tool.
    Plug(Plug),
    /// A drawing's label, which a program may call.
    Label(Call),
    /// A label on a typewriter's type.
    Typed(Call),
    /// A host's command with nothing to point at: a program calls it, and a hand has a key of the page's for it.
    Instant(Call),
}

/// A host's own tool: its id, its factory and the style controls it reads. It draws in the pen's hand, so a size
/// control sizes its line like the pen's.
#[derive(Clone, Copy)]
pub struct Plug {
    pub id: &'static str,
    pub make: fn() -> Box<dyn Tool>,
    pub controls: &'static [Control],
    /// What it makes, where that is no line: a layer may be kept for it.
    pub makes: Option<layer::Kind>,
    /// The same command as a batch, for a program: the edits it makes from its JSON arguments on the active sheet,
    /// or why it makes none. The session runs it dry first (`Pad::call`).
    pub call: Option<Call>,
}

type RunCall = fn(&Value, &mut super::Cx) -> Result<Vec<Edit>, String>;
type RunRead = fn(&Value, &mut super::Cx) -> Result<Vec<Measure>, String>;
type RunRows = fn(&Value, &mut super::Cx) -> Result<Rows, String>;

/// Other rows that a row runs, each as in a call of several: `{"id", "args", "layer", …}`.
pub enum Rows {
    /// They run in its place, under this name in a refusal. Then all that they made goes `over` in turn, and is remembered as `used`.
    Run { called: String, steps: Vec<Value>, over: Vec<Over>, used: UseDef },
    /// Each list is tried alone, under what it is called, and let go. If all of them can be, these edits are what it makes. The first
    /// is held against what it was written from, where there is such a thing.
    Try { each: Vec<(String, Vec<Value>)>, edits: Vec<Edit>, proof: Option<Proof> },
    /// The two lists run apart, as they ran before and as they run now, `on` the drawing where they did, and are taken `over` alike. What
    /// came of both says what is to change in the project.
    Again { called: String, on: SheetId, runs: [Vec<Value>; 2], over: Vec<Over>, settle: Box<dyn Settle> },
}

/// What came of rows that ran apart.
pub struct Came {
    /// The project after them, with nothing else in it.
    pub book: Book,
    pub edits: Vec<Edit>,
    /// The lines, solids and drawings that they made, in turn, each with the steps that lead to it: of a recipe in a recipe more than one.
    pub things: Vec<(Vec<usize>, String)>,
}

/// What is made of the two runs.
pub trait Settle {
    /// What takes both over in place of what did, where the project has what they made elsewhere: told by the first, as it ran before.
    fn elsewhere(&mut self, book: &Book, was: &Came) -> Result<Option<Vec<Over>>, String>;

    /// The edits for the project, and what there is to say of them.
    fn edits(self: Box<Self>, book: &Book, both: [&Came; 2]) -> Result<(Vec<Edit>, Vec<String>), String>;
}

/// What rows were written from.
pub struct Proof {
    /// The drawing that they draw on, which need not be the one in hand.
    pub on: SheetId,
    pub holds: Holds,
}

/// What there is to say of what rows made: the project after them, and the ids of what each made.
pub type Holds = Box<dyn Fn(&Book, &[Vec<String>]) -> Vec<String>>;

type Lays = Box<dyn Fn(&Frame) -> Option<Frame>>;

/// What takes all that rows made to another place.
pub struct Over {
    /// It takes the lines and the solids as its `items` and `parts`.
    pub row: Value,
    /// Where it takes the plane of a drawing of their own.
    pub plane: Lays,
}

/// What a row's batch does: make edits, which the session proposes, or read the sheet and keep nothing.
#[derive(Clone, Copy)]
pub enum Run {
    Make(RunCall),
    Read(RunRead),
    Rows(RunRows),
    /// Take back what a program changed last, while nothing has changed since.
    Back,
}

/// A row's batch and an example JSON argument object.
#[derive(Clone, Copy)]
pub struct Call {
    pub run: Run,
    pub example: &'static str,
    pub file: Option<FileText>,
    pub follow: Option<Follow>,
}

/// What goes along when these items of the sheet are moved by so much, though nobody picked it: more items of the sheet, and the
/// edits for what is elsewhere. A host says it, for it knows what is made from the lines.
pub type Follow = fn(&super::Cx, &[ItemId], Vec2) -> (Vec<ItemId>, Vec<Edit>);

/// An argument that holds a file's whole text. The page's module has no reader for one, so a program beside the page reads
/// it and hands over what it read.
#[derive(Clone, Copy)]
pub struct FileText {
    pub argument: &'static str,
    /// What the row takes in the text's place, as JSON; it reads the text with the call's other arguments.
    pub read: fn(&str, &Value) -> Result<String, String>,
}

impl Call {
    pub const fn new(run: RunCall, example: &'static str) -> Self {
        Self { run: Run::Make(run), example, file: None, follow: None }
    }

    /// A reading's batch: exact values, nothing kept (`Pad::measure`).
    pub const fn read(run: RunRead, example: &'static str) -> Self {
        Self { run: Run::Read(run), example, file: None, follow: None }
    }

    /// A batch of other rows, as a recipe's.
    pub const fn rows(run: RunRows, example: &'static str) -> Self {
        Self { run: Run::Rows(run), example, file: None, follow: None }
    }

    /// The undo of a program ([`Run::Back`]), which takes no argument.
    pub const fn back() -> Self {
        Self { run: Run::Back, example: "{}", file: None, follow: None }
    }

    pub const fn with_file(self, file: FileText) -> Self {
        Self { file: Some(file), ..self }
    }

    /// With what goes along where the hand drags a selection itself.
    pub const fn taking(self, follow: Follow) -> Self {
        Self { follow: Some(follow), ..self }
    }

    pub const fn reads(&self) -> bool {
        matches!(self.run, Run::Read(_))
    }
}

/// Calls are the same when their examples are: a function has no identity to compare.
impl PartialEq for Call {
    fn eq(&self, other: &Self) -> bool {
        self.example == other.example
    }
}

impl Eq for Call {}

impl fmt::Debug for Call {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Call").field(&self.example).finish()
    }
}

/// One exact value a reading gives.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measure {
    pub name: &'static str,
    pub value: Quantity,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Quantity {
    /// In the sheet's units, as the two after it.
    Length(f64),
    Area(f64),
    Point(crate::Point2),
    /// In mm of the project to this power: 1 for a length in space, 2 for a surface, 3 for a volume.
    Real(f64, i32),
    /// An angle.
    Degrees(f64),
}

/// How a program writes the arguments of a catalogue's callable rows, for an agent's tools. Only native hosts name
/// it, so a wasm module that does not leaves it out.
#[derive(Clone, Copy, Debug)]
pub struct Arguments {
    /// How a point reference is written, in words.
    pub references: &'static str,
    /// A JSON object of the shared schemas the fields name as `{"$ref": "#/$defs/<name>"}`.
    pub parts: &'static str,
    /// Each callable row and what it takes, in the catalogue's order.
    pub rows: &'static [Takes],
}

/// A field of a call and its JSON Schema (2020-12): one meaning per name in the catalogue.
pub type Field = (&'static str, &'static str);

/// What one callable row takes; the row itself says which combinations.
#[derive(Clone, Copy, Debug)]
pub struct Takes {
    pub id: &'static str,
    /// What the command does, in one line.
    pub does: &'static str,
    /// It reads and keeps nothing.
    pub reads: bool,
    pub fields: &'static [Field],
}

/// Plugs are the same when their ids are: a factory has no identity to compare.
impl PartialEq for Plug {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl Eq for Plug {}

impl fmt::Debug for Plug {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Plug").field(&self.id).finish()
    }
}

impl Kind {
    /// The style controls this kind reads, in the order they are shown.
    pub fn controls(self) -> &'static [Control] {
        match self {
            Kind::Select | Kind::Match | Kind::Hand | Kind::Paper | Kind::Desk(_) | Kind::Instant(_) => &[],
            Kind::Erase(Erase::Circle) | Kind::Tape | Kind::Stencil => &[Control::Radius],
            Kind::Erase(_) => &[],
            Kind::Freehand | Kind::Polyline | Kind::Compass => {
                &[Control::Size, Control::Opacity, Control::Dash, Control::Colour]
            }
            Kind::Hatch | Kind::Sweep(Sweep::Window) => {
                &[Control::Pattern, Control::Size, Control::Opacity, Control::Colour, Control::Outline]
            }
            Kind::Sweep(Sweep::Circle) => {
                &[Control::Pattern, Control::Radius, Control::Opacity, Control::Colour, Control::Outline]
            }
            Kind::Text | Kind::Label(_) | Kind::Typed(_) | Kind::Dimension => &[Control::Size, Control::Colour],
            Kind::Sticky => &[Control::Paper, Control::Size, Control::Colour],
            Kind::Plug(plug) => plug.controls,
        }
    }

    /// The size control the kind reads, if any, and what its size draws, screen px at the zoom it is drawn at: a
    /// line's width at half pressure, a hatch line's, a note's letters, the eraser's circle across.
    pub fn sized(self, style: &Style) -> Option<(Control, f64)> {
        let size = style.pen.size;
        let px = match self {
            Kind::Freehand | Kind::Polyline | Kind::Compass => media::of(style.pen.medium).nib_px() * size.factor(),
            Kind::Plug(plug) if plug.controls.contains(&Control::Size) => {
                media::of(style.pen.medium).nib_px() * size.factor()
            }
            Kind::Hatch | Kind::Sweep(Sweep::Window) => HATCH_PX * size.factor(),
            Kind::Text | Kind::Label(_) | Kind::Typed(_) | Kind::Sticky | Kind::Dimension => em_px(size),
            Kind::Erase(Erase::Circle) | Kind::Sweep(Sweep::Circle) => {
                return Some((Control::Radius, CIRCLE_PX * style.radius.factor()));
            }
            Kind::Tape | Kind::Stencil => return Some((Control::Radius, WIDE_PX * style.radius.factor())),
            _ => return None,
        };
        Some((Control::Size, px))
    }

    /// Whether what it draws is as large as its paper says ([`super::Cx::nib`]), not as the zoom shows it.
    pub fn exact(self) -> bool {
        self.words() || matches!(self, Kind::Polyline | Kind::Hatch | Kind::Sweep(Sweep::Window) | Kind::Plug(_))
    }

    /// Whether its size is that of its letters.
    pub fn words(self) -> bool {
        matches!(self, Kind::Text | Kind::Label(_) | Kind::Typed(_) | Kind::Sticky | Kind::Dimension)
    }

    /// Whether it draws lines that take a layer's weight and dash.
    pub fn rules(self) -> bool {
        match self {
            Kind::Polyline => true,
            Kind::Plug(plug) => plug.makes.is_none() && plug.controls.contains(&Control::Dash),
            _ => false,
        }
    }

    /// What it makes, where a layer may be kept for that.
    pub fn makes(self) -> Option<layer::Kind> {
        match self {
            Kind::Dimension => Some(layer::Kind::Dimension),
            Kind::Text | Kind::Label(_) | Kind::Typed(_) | Kind::Sticky => Some(layer::Kind::Text),
            Kind::Hatch | Kind::Sweep(_) => Some(layer::Kind::Hatch),
            Kind::Plug(plug) => plug.makes,
            _ => None,
        }
    }

    /// What a sample of the kind's size shows: a line (`Some`, and whether it takes the pen's dash), or a spot.
    pub fn sample_line(self) -> Option<bool> {
        match self {
            Kind::Freehand | Kind::Polyline | Kind::Compass | Kind::Plug(_) => Some(true),
            Kind::Hatch | Kind::Sweep(Sweep::Window) => Some(false),
            _ => None,
        }
    }
}

/// One tool on offer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Entry {
    /// Stable id, used by commands and settings: the command's own, or the preset's.
    pub id: &'static str,
    /// The command this entry offers.
    pub cmd: &'static CommandSpec,
    /// The command's name, or the variant's.
    pub name: &'static str,
    pub kind: Kind,
    /// The medium picking this entry sets; `None` keeps the current one. The colour stays: it is a value.
    pub medium: Option<Medium>,
}

impl Entry {
    /// The command `cmd` as it stands in the table, run by `kind`.
    pub const fn of(cmd: &'static CommandSpec, kind: Kind) -> Self {
        Self { id: cmd.id, cmd, name: cmd.name, kind, medium: None }
    }

    /// The command `cmd` with a tool for the hand and a call for a program.
    pub const fn tool(cmd: &'static CommandSpec, make: fn() -> Box<dyn Tool>, call: Call) -> Self {
        Self::of(cmd, Kind::Plug(Plug { id: cmd.id, make, controls: &[], makes: None, call: Some(call) }))
    }

    /// The command `cmd` for a program alone: the page has a panel of its own for it.
    pub const fn program(cmd: &'static CommandSpec, call: Call) -> Self {
        Self::of(cmd, Kind::Instant(call))
    }

    /// A program's call of it reads, and keeps nothing.
    pub const fn reads(&self) -> bool {
        matches!(self.kind, Kind::Plug(Plug { call: Some(call), .. }) if call.reads())
    }

    /// The style controls its tool reads, in the order they are shown.
    pub const fn controls(mut self, controls: &'static [Control]) -> Self {
        if let Kind::Plug(plug) = &mut self.kind {
            plug.controls = controls;
        }
        self
    }

    /// The kind of layer its items go on.
    pub const fn makes(mut self, kind: layer::Kind) -> Self {
        if let Kind::Plug(plug) = &mut self.kind {
            plug.makes = Some(kind);
        }
        self
    }

    /// The batch call this entry hosts.
    pub fn call(&self) -> Option<Call> {
        match self.kind {
            Kind::Plug(plug) => plug.call,
            Kind::Label(call) | Kind::Typed(call) | Kind::Instant(call) => Some(call),
            Kind::Match => Some(Call::new(super::matcher::call, r#"{"like":"wall","items":["table"]}"#)),
            Kind::Paper => Some(Call::new(crate::pad::setup_call, r#"{"format":"A4","scale":null}"#)),
            _ => None,
        }
    }

    /// The style after picking this entry.
    pub fn preset(&self, mut style: Style) -> Style {
        if let Some(m) = self.medium {
            style.pen.medium = m;
        }
        style
    }

    /// The factory: a fresh tool for this entry, or `None` for an aid on the desk and for an instant.
    pub fn make(&self) -> Option<Box<dyn Tool>> {
        Some(match self.kind {
            Kind::Select => Box::new(Select::new()),
            Kind::Match => Box::new(Matcher::new()),
            Kind::Hand => Box::new(Hand::new()),
            Kind::Freehand => Box::new(Freehand::new()),
            Kind::Polyline => Box::new(Polyline::new()),
            Kind::Erase(way) => Box::new(Eraser::new(way)),
            Kind::Hatch => Box::new(Hatcher::new()),
            Kind::Sweep(way) => Box::new(Sweeper::new(way)),
            Kind::Text => Box::new(Writer::new(Writes::Note)),
            Kind::Label(_) => Box::new(Writer::new(Writes::Label)),
            Kind::Typed(_) => Box::new(Writer::new(Writes::Typed)),
            Kind::Sticky => Box::new(Writer::new(Writes::Sticky)),
            Kind::Dimension => Box::new(Dimensioner::new()),
            Kind::Compass => Box::new(Compass::new()),
            Kind::Tape => Box::new(Taper::new()),
            Kind::Stencil => Box::new(Hatcher::stencils()),
            Kind::Paper => Box::new(Framer::new()),
            Kind::Plug(plug) => (plug.make)(),
            Kind::Desk(_) | Kind::Instant(_) => return None,
        })
    }

    /// The instrument this entry lays on the desk.
    pub fn aid(&self) -> Option<instrument::Kind> {
        match self.kind {
            Kind::Desk(a) => Some(a),
            _ => None,
        }
    }
}

const fn tool(cmd: &'static CommandSpec, kind: Kind) -> Entry {
    Entry { id: cmd.id, cmd, name: cmd.name, kind, medium: None }
}

const fn medium(cmd: &'static CommandSpec, m: Medium) -> Entry {
    Entry { medium: Some(m), ..tool(cmd, Kind::Freehand) }
}

/// A way of erasing on the erase command, under an id of its own.
const fn erase(id: &'static str, name: &'static str, way: Erase) -> Entry {
    Entry { id, name, ..tool(&p::ERASER, Kind::Erase(way)) }
}

/// A way of hatching on the hatch command, under an id of its own.
const fn sweep(id: &'static str, name: &'static str, way: Sweep) -> Entry {
    Entry { id, name, ..tool(&s::HATCH, Kind::Sweep(way)) }
}

const fn lay(cmd: &'static CommandSpec, k: instrument::Kind) -> Entry {
    tool(cmd, Kind::Desk(k))
}

/// Every entry, a command's variants after its own entry.
pub static ENTRIES: [Entry; 49] = [
    tool(&p::FREE, Kind::Freehand),
    tool(&s::LINE, Kind::Polyline),
    tool(&s::PAN, Kind::Hand),
    tool(&s::SELECT, Kind::Select),
    tool(&s::MATCH, Kind::Match),
    medium(&p::PENCIL, Medium::Pencil),
    medium(&p::PEN, Medium::Pen),
    medium(&p::INK, Medium::TechnicalPen),
    medium(&p::BRUSH, Medium::Brush),
    medium(&p::MARKER, Medium::Marker),
    tool(&p::ERASER, Kind::Erase(Erase::Item)),
    erase("circle_eraser", "Circle eraser", Erase::Circle),
    erase("window_eraser", "Window eraser", Erase::Window),
    lay(&p::RULE, instrument::Kind::Rule),
    lay(&p::SQUARE45, instrument::Kind::Square45),
    lay(&p::SQUARE60, instrument::Kind::Square60),
    lay(&p::HEAD, instrument::Kind::Head),
    lay(&p::PROTRACTOR, instrument::Kind::Protractor),
    lay(&p::TEMPLATE, instrument::Kind::Template),
    lay(&p::GLASSES, instrument::Kind::Glasses),
    lay(&p::COCKTAIL, instrument::Kind::Cocktail),
    tool(&p::COMPASS, Kind::Compass),
    tool(&s::DIMENSION, Kind::Dimension),
    tool(&s::HATCH, Kind::Hatch),
    sweep("circle_hatch", "Circle hatch", Sweep::Circle),
    sweep("window_hatch", "Window hatch", Sweep::Window),
    tool(&s::TEXT, Kind::Text),
    tool(&p::STICKY, Kind::Sticky),
    tool(&s::EDIT_PAPER, Kind::Paper),
    tool(&s::UNDO, Kind::Instant(Call::back())),
    tool(&s::DELETE, Kind::Instant(Call::new(crate::pad::delete_call, r#"{"items":["table"]}"#))),
    tool(&s::GROUP, Kind::Instant(Call::new(crate::pad::tie_call, r#"{"items":["table","chair"]}"#))),
    tool(&s::UNGROUP, Kind::Instant(Call::new(crate::pad::dissolve_call, r#"{"items":["table"]}"#))),
    tool(&s::TO_FRONT, Kind::Instant(Call::new(crate::pad::front_call, r#"{"items":["table"]}"#))),
    tool(&s::TO_BACK, Kind::Instant(Call::new(crate::pad::back_call, r#"{"items":["table"]}"#))),
    medium(&p::CHALK, Medium::Chalk),
    medium(&p::PASTEL, Medium::Pastel),
    medium(&p::CHARCOAL, Medium::Charcoal),
    medium(&p::INK_WASH, Medium::InkWash),
    medium(&p::COFFEE, Medium::Coffee),
    medium(&p::WATERCOLOUR, Medium::Watercolour),
    medium(&p::SPRAY, Medium::Spray),
    medium(&p::OIL, Medium::Oil),
    medium(&p::ACRYLIC, Medium::Acrylic),
    medium(&p::KNIFE, Medium::Knife),
    medium(&p::HAIR, Medium::Hair),
    medium(&p::BRISTLE, Medium::Bristle),
    tool(&p::TAPE, Kind::Tape),
    tool(&p::STENCIL, Kind::Stencil),
];

/// The entries a session offers: the pad's, and a host's beside them.
#[derive(Clone, Debug)]
pub struct Catalogue {
    entries: Vec<&'static Entry>,
    host: &'static [Entry],
    follow: Option<Follow>,
}

impl Catalogue {
    /// The pad's own.
    pub fn pad() -> Self {
        Self::with(&[])
    }

    /// The pad's, with `host`'s beside them.
    pub fn with(host: &'static [Entry]) -> Self {
        let pad = ENTRIES.iter().filter(|e| !host.iter().any(|h| h.id == e.id));
        let follow = host.iter().find_map(|e| e.call()?.follow);
        Self { entries: host.iter().chain(pad).collect(), host, follow }
    }

    /// What goes along with a selection that is dragged, where a host knows it.
    pub(crate) fn follow(&self) -> Option<Follow> {
        self.follow
    }

    /// Every entry: the host's, then the pad's under ids the host does not take.
    pub fn entries(&self) -> &[&'static Entry] {
        &self.entries
    }

    /// Whether a host brings entries: a mode other than Sketch has them to offer.
    pub fn hosted(&self) -> bool {
        !self.host.is_empty()
    }

    /// The entries a mode takes: Sketch the pad's own, another mode the host's, each with the other side's for the
    /// rows its own side lacks. So the hatch is the hand's in Sketch and the section hatch in Design. An exact shape is the
    /// host's in both.
    pub fn of(&self, mode: Mode) -> impl Iterator<Item = &'static Entry> + '_ {
        let hand = mode == Mode::Sketch;
        let (own, other): (&'static [Entry], &'static [Entry]) =
            if hand { (&ENTRIES, self.host) } else { (self.host, &ENTRIES) };
        let has = |all: &[Entry], e: &Entry| all.iter().any(|o| o.cmd == e.cmd);
        let gives = move |e: &Entry| hand && SHAPES.rows.contains(&e.cmd) && has(other, e);
        let rest = other.iter().filter(move |e| gives(e) || !has(own, e));
        own.iter().filter(move |e| !gives(e)).chain(rest)
    }

    /// The entries a mode takes for one row, its own first and then its variants.
    pub fn of_row(&self, mode: Mode, row: &'static CommandSpec) -> impl Iterator<Item = &'static Entry> + '_ {
        self.of(mode).filter(move |e| e.cmd == row)
    }

    /// The entry with this id, the host's first.
    pub fn find(&self, id: &str) -> Option<&'static Entry> {
        self.entries.iter().find(|e| e.id == id).copied()
    }

    /// The entry with this id as a mode takes it, else as any mode does.
    pub fn find_in(&self, mode: Mode, id: &str) -> Option<&'static Entry> {
        self.of(mode).find(|e| e.id == id).or_else(|| self.find(id))
    }

    /// The entry that lays this instrument command.
    pub fn of_aid(&self, cmd: &CommandSpec) -> Option<&'static Entry> {
        self.entries.iter().find(|e| e.cmd == cmd && e.aid().is_some()).copied()
    }

    /// The entry a session starts with.
    pub fn first(&self) -> &'static Entry {
        self.find(p::PENCIL.id).unwrap_or(&ENTRIES[0])
    }

    /// The entry a session starts with in a mode: the first of the group that draws.
    pub fn first_in(&self, mode: Mode) -> &'static Entry {
        mode.profile()
            .draws
            .and_then(|g| g.rows.iter().find_map(|&r| self.of_row(mode, r).next()))
            .unwrap_or_else(|| self.first())
    }

    /// Breaks of the catalogue's rules, for a host's tests: ids unique, a tool or an aid each, an entry under its
    /// command's id unless it is a variant of its command's own entry, and the lifecycle its kind runs.
    pub fn faults(&self) -> Vec<String> {
        use ludwig_ops::Life;
        let all = &self.entries;
        let mut faults = Vec::new();
        for (i, e) in all.iter().enumerate() {
            if all[i + 1..].iter().any(|b| b.id == e.id) {
                faults.push(format!("{} is listed twice", e.id));
            }
            let instant = matches!(e.kind, Kind::Instant(_));
            if e.make().is_some() == e.aid().is_some() && !instant {
                faults.push(format!("{} is neither a tool nor an aid alone", e.id));
            }
            let own = all.iter().find(|o| o.id == e.cmd.id);
            let variant = own.is_some_and(|o| o.kind != e.kind);
            if e.id != e.cmd.id && !variant {
                faults.push(format!("{} is bound to {} but is no variant", e.id, e.cmd.id));
            }
            if e.id == e.cmd.id && e.name != e.cmd.name {
                faults.push(format!("{} renames its command", e.id));
            }
            let life = match e.aid() {
                Some(_) => Life::Aid,
                None if instant => Life::Instant,
                None => Life::Tool,
            };
            // A host's plug may also bring an operator, a tool that runs over the one in hand until it is done.
            let operator = e.cmd.life == Life::Operator && matches!(e.kind, Kind::Plug(_));
            if e.cmd.life != life && !operator {
                faults.push(format!("{} runs as {:?}, its command as {:?}", e.id, life, e.cmd.life));
            }
            // The page has one wheel for a size, and threw for a second one (V440).
            let sizes = e.kind.controls().iter().filter(|c| matches!(c, Control::Size | Control::Radius));
            let wheel = e.kind.sized(&Style::default()).map(|(c, _)| c);
            if !sizes.eq(&wheel) {
                faults.push(format!("{} shows a size that its wheel, {wheel:?}, does not set", e.id));
            }
        }
        faults
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pads_entries_keep_the_rules() {
        let pad = Catalogue::pad();
        assert_eq!(pad.faults(), Vec::<String>::new());
        assert!(pad.entries().iter().copied().eq(ENTRIES.iter()), "the pad's catalogue is its entries, in order");
        assert_eq!(Catalogue::with(&[]).entries(), pad.entries());
        assert_eq!(pad.find("pencil"), Some(pad.first()));
    }

    fn plugged() -> Box<dyn Tool> {
        Box::new(Hand::new())
    }

    static PLUG: Plug = Plug { id: "plugged", make: plugged, controls: &[Control::Size], makes: None, call: None };
    static HOST: [Entry; 3] = [
        Entry { kind: Kind::Plug(PLUG), ..tool(&s::LINE, Kind::Polyline) },
        Entry { id: "plugged_line", name: "Plugged line", kind: Kind::Plug(PLUG), ..tool(&p::FREE, Kind::Freehand) },
        Entry { kind: Kind::Plug(PLUG), ..tool(&s::HATCH, Kind::Hatch) },
    ];

    #[test]
    fn a_host_comes_first_and_the_mode_says_whose_entries_a_row_takes() {
        let host = Catalogue::with(&HOST);
        assert!(host.hosted() && !Catalogue::pad().hosted());
        let ids: Vec<&str> = host.entries().iter().take(4).map(|e| e.id).collect();
        assert_eq!(ids, ["line", "plugged_line", "hatch", "free"]);
        assert!(std::ptr::eq(host.find("line").unwrap(), &HOST[0]));
        assert_eq!(host.entries().len(), ENTRIES.len() + 1);
        assert_eq!(host.find("line").unwrap().kind.controls(), &[Control::Size]);
        assert_eq!(host.faults(), Vec::<String>::new());

        let hatches = |mode| host.of_row(mode, &s::HATCH).map(|e| e.id).collect::<Vec<_>>();
        assert_eq!(hatches(Mode::Sketch), ["hatch", "circle_hatch", "window_hatch"]);
        assert_eq!(hatches(Mode::Design), ["hatch"], "the host's hatch alone: its sweeps drop");
        assert!(std::ptr::eq(host.find_in(Mode::Sketch, "hatch").unwrap(), &ENTRIES[23]));
        assert!(std::ptr::eq(host.find_in(Mode::Design, "hatch").unwrap(), &HOST[2]));
        assert!(std::ptr::eq(host.find_in(Mode::Sketch, "plugged_line").unwrap(), &HOST[1]), "any mode's by id");
        let free: Vec<&str> = host.of_row(Mode::Design, &p::FREE).map(|e| e.id).collect();
        assert_eq!(free, ["plugged_line"]);
        assert!(host.of_row(Mode::Design, &p::PENCIL).next().is_some(), "a row the host lacks keeps the pad's");
    }
}
