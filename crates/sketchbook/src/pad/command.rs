//! Commands: everything a client asks of the pad that is not pointer input.
//!
//! A command is data (`{"do": "pick", "tool": "eraser"}`), so the UI, keyboard shortcuts, tests and an agent all
//! drive the pad the same way. Its wire form is read by [`super::envelope`].

use super::agent::{Ask, Pace, Tab};
use super::assist::Reassist;
use super::dropper::Of;
use super::fitting::Clicked;
use super::folders::Together;
use super::gather::{By, Solid};
use super::lined::{Framed, Seen};
use super::mode::{ModeState, OwnMode};
use super::plan::Does;
use super::points::PointsTo;
use super::sight::Sighted;
use super::turn::Turned;
use super::zoom::Fitted;
use super::{Effects, Pad, Prefs, ProposalRefusal, Relayer, Restyle};
use crate::taps::{LiftOn, TAP_GAP_RANGE};
use crate::tool::{Act, Style};
use crate::{Point2, Vec2};
use ludwig_book::collage::Craft;
use ludwig_book::edit;
use ludwig_book::eye::HOME;
use ludwig_book::frame::Frame;
use ludwig_book::grid::GridId;
use ludwig_book::hatch::Pattern;
use ludwig_book::hung::Hung;
use ludwig_book::json::Value;
use ludwig_book::light::Glow;
use ludwig_book::model::{Book, Image, PartId, Place, SheetId, SheetKind, Sticky};
use ludwig_book::pen::{Change, Colour, Dash, Medium, Opacity, Outline, Size};
use ludwig_book::sift::Asked;
use ludwig_book::title::Title;
use ludwig_material::catalogue::Material;
use ludwig_ops::modes::Mode;

/// One request to the pad.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// Run a command of the table by its id (`ludwig_ops`): a tool, an instrument, or one done at once. `key` is the
    /// chord that ran it, which an instant may read (a digit's opacity).
    Run {
        id: String,
        key: Option<String>,
    },
    /// Pick an entry by id (a command or a preset of one), or a group of the mode by id (its last used entry).
    Pick {
        tool: String,
    },
    /// The same, and it then has the one of the project's own things in hand that is called this: a recipe, a block.
    PickOf {
        tool: String,
        of: String,
    },
    /// Take a mode the program offers (`ludwig_ops::modes`): `"sketch"`, `"design"`.
    Mode {
        mode: String,
    },
    /// The view in hand is one of 3D, or a drawing. It changes no keys.
    InView {
        space: bool,
    },
    /// The modes the person made, all of them, where `modes` is there; `offer` has the chrome list the tools they can have.
    OwnModes {
        modes: Option<Vec<OwnMode>>,
        offer: Option<bool>,
    },
    /// Say which program the pad serves: `"pad"`, or `"ludwig"` for Ludwig 2D.
    Program {
        program: String,
    },
    Undo,
    Redo,
    /// Change what new marks are made with; absent fields stay as they are.
    Style {
        medium: Option<Medium>,
        size: Option<Size>,
        dash: Option<Dash>,
        colour: Option<Tint>,
        opacity: Option<Opacity>,
        outline: Option<Outline>,
        pattern: Option<Pattern>,
        /// The section hatch's material.
        material: Option<Material>,
        sticky: Option<Sticky>,
        /// The paper a collage's piece is cut from.
        craft: Option<Craft>,
        /// The colour of a light.
        glow: Option<Glow>,
        /// The circle eraser's size.
        radius: Option<Size>,
    },
    /// Turn the size of the tool in hand to a place on its wheel, in stops from the thin end, any part of one
    /// (`WheelView::at`); `fine` rests nowhere by itself.
    Turn {
        to: f64,
        fine: bool,
    },
    /// Tab: the next of the candidates under the pointer.
    Cycle,
    /// A part picked in 3D, at which of its places, for the tool in hand and for a program beside it; none: nothing is picked.
    Part {
        part: Option<String>,
        place: Option<u32>,
        by: By,
        seen: Option<Seen>,
    },
    /// Chooses the things that say what each step wants.
    Sift(Asked),
    /// Lights what a step would choose, for the pointer on it; without steps nothing.
    Preview(Option<Asked>),
    /// Lights what lies on these layers, for the pointer on their row.
    LightOn {
        layers: Vec<String>,
    },
    /// Lights the solids that are of this material, by its id or its kind's name; without one, none.
    LightOf {
        material: Option<String>,
    },
    /// The pointer is on the name of this line of a grid, as the page draws it; without one, on none. A press then takes that line.
    OnName(Option<(GridId, u32)>),
    /// An arrow key with lines of a grid chosen: one step right or up, or with less than none left or down.
    Arrow([f64; 2]),
    /// A click of the right button, or two fingers, in a 3D view, screen px, over this solid, or the wheel in any; with no place, the keys go.
    Aside {
        at: Option<Point2>,
        on: Option<Solid>,
        by: Clicked,
    },
    /// Puts a command in the window at the pointer, or takes it out; without one it has the usual ones again.
    OwnKey {
        id: Option<String>,
        on: bool,
    },
    /// One kind of snap for the next place alone, or `none`; without one, those of Assist hold again.
    Once {
        kind: Option<String>,
    },
    /// The last command, on what is chosen; with something in progress that goes on.
    Again,
    /// The solids that a window over a 3D view takes: in place of those that are picked, or beside them.
    Parts {
        parts: Vec<Solid>,
        by: By,
        framed: Option<Framed>,
    },
    /// The pointer over a 3D view, or a tap there, for the tool in hand.
    Sight(Sighted),
    /// A step of the drag over a 3D view that turns a number of the command in hand.
    TurnNumber(Turned),
    /// Delete what the tool has selected.
    Delete,
    /// The text of the open note as typed; `width` is its widest line in em, measured by the client.
    Text {
        text: String,
        width: Option<f64>,
    },
    /// Enter: keep what is in progress; else end the instrument's turn, or repeat the last instrument.
    Finish,
    /// Escape: drop what is in progress; else take away the instrument whose turn it is.
    Cancel,
    /// Holds Shift for a finger, or lets it go: only while the words of the tool in hand name it.
    Shift {
        on: bool,
    },
    /// What is worked on has this size in screen px, its top left this far into the canvas (`[0, 0]` when left out); the
    /// sheet point in its middle stays there.
    Resize {
        width: f64,
        height: f64,
        from: Option<Point2>,
    },
    /// Zoom about the canvas centre.
    Zoom {
        k: f64,
    },
    /// Drag the viewport by a screen offset.
    PanView {
        dx: f64,
        dy: f64,
    },
    /// Back to the sheet's home framing (or the origin at paper scale).
    Home,
    /// What lifts a latched pen.
    Lift {
        on: LiftOn,
    },
    /// The longest gap from a release to the next press of a double tap, ms, within [`TAP_GAP_RANGE`].
    TapGap {
        ms: f64,
    },
    InstrumentEdge {
        alignment: ludwig_book::model::EdgeAlignment,
    },
    /// What helps the hand to be exact.
    Assist(Reassist),
    /// Where what is picked shows its points.
    Points(PointsTo),
    Stabilization {
        percent: Option<u32>,
    },
    InstrumentSize {
        kind: crate::instrument::Kind,
        percent: f64,
    },
    /// How the chrome is drawn: the whole display record, every value within its range.
    Display {
        display: ludwig_ops::Display,
    },
    /// Replace the book with a `ludwig.sketch/1` document.
    Load {
        book: String,
    },
    /// Replace the book as `Load` does, and look at it: a person opened its file.
    Open {
        book: String,
    },
    /// Add a sheet on top and make it active.
    NewSheet {
        kind: SheetKind,
        name: String,
    },
    /// Add a figure on top, a sheet drawn in model mm, and make it active.
    NewFigure {
        name: String,
    },
    /// Lay a sketch over the model as the window shows it from `frame`, half its height being `half` units there; or take up the
    /// one from that place, unless another is wanted `anew`.
    SketchView {
        frame: Frame,
        half: f64,
        anew: bool,
    },
    /// Keep a picture as it shows: a new endless sheet at the bottom of the stack, holding the picture `w` × `h`
    /// pixels named by `hash`, laid where the screen shows its top left at `at` (screen px), `across` px wide.
    Keep {
        hash: String,
        w: u32,
        h: u32,
        at: Point2,
        across: f64,
        name: String,
    },
    /// Keep what showed behind a sketch as a picture on it, under its marks and in place of the one before: `w` × `h` pixels named
    /// by `hash`, at its place on the sheet.
    KeepBehind {
        sheet: String,
        hash: String,
        w: u32,
        h: u32,
        place: Place,
    },
    /// Make a sheet active.
    Select {
        sheet: String,
    },
    RenameSheet {
        sheet: String,
        name: String,
    },
    /// Show or hide a sheet, lock or unlock it, set how strong it shows, and of a sketch how strong what lies below does, 0 to 1 each;
    /// absent fields stay as they are.
    SheetState {
        sheet: String,
        hidden: Option<bool>,
        locked: Option<bool>,
        opacity: Option<f64>,
        below: Option<f64>,
        sun: Option<[f64; 2]>,
    },
    /// What is done to several sheets or kept views at once, as to a folder ([`Together`]).
    Together(Together),
    /// A sheet's paper: stock, size, edge, veil.
    Look {
        sheet: String,
        restyle: Restyle,
    },
    /// The words of a sheet's title block; `None` takes it off.
    Title {
        sheet: String,
        title: Option<Title>,
    },
    /// A page's scale, N in 1:N; `None` for not to scale.
    Scale {
        sheet: String,
        n: Option<f64>,
    },
    /// One standard scale (or zoom step) finer when `by` is positive, coarser when negative.
    Step {
        by: i32,
    },
    /// The screen's px per mm, measured against something of known size.
    Calibrate {
        px_per_mm: f64,
    },
    /// Settings kept from an earlier session.
    Prefs {
        prefs: Box<Prefs>,
    },
    /// Move a sheet `by` places up the stack, or down when negative.
    MoveSheet {
        sheet: String,
        by: i32,
    },
    /// A view of 3D came beside what is drawn in: an empty page gives way to a drawing of the model there.
    BesideSolids,
    DeleteSheet {
        sheet: String,
    },
    /// Hang a file or a link on a sketch. The page keeps a file's bytes under their hash, as it does a picture's.
    Hang {
        sheet: String,
        thing: Hung,
    },
    /// Take the thing at this place of the list off a sketch.
    Unhang {
        sheet: String,
        at: usize,
    },
    /// Lay a sketch once more over itself, with its layers and all that lies on it, and take the copy in hand.
    CopySketch {
        sheet: String,
    },
    /// Add a layer and pick it, in this system or that of the one picked before.
    NewLayer {
        name: String,
        system: Option<String>,
    },
    /// Give layers another name, kind or look; show, fade, hide, lock or unlock them, or put them in a system.
    SetLayer {
        layers: Vec<String>,
        change: Relayer,
    },
    /// All that lies on them goes too.
    DeleteLayer {
        layers: Vec<String>,
    },
    /// Open a solid: the outline it is made from is chosen, on the plane it lies on.
    Outline {
        part: String,
    },
    /// Choose all that lies on these layers, in what is worked on.
    ChooseOn {
        layers: Vec<String>,
    },
    /// Hide layers in the selected view alone, or without one in the drawing in hand, or show them there again.
    LeaveOut {
        layers: Vec<String>,
        out: bool,
    },
    /// Hide every other layer, or bring them back as they were where one is alone.
    LayerAlone {
        layer: String,
    },
    /// Run a row's call on a sheet, as one step: what the page's windows set is said as a program says it. A list of arguments
    /// is a call for each, all of them one step.
    Row {
        id: String,
        sheet: String,
        args: Value,
    },
    /// Enter at the command line, with the words typed in it (V150).
    Typed {
        text: String,
    },
    /// The letters typed so far at the command line: what they may become is offered.
    Typing {
        text: String,
    },
    /// Opens or closes the command line: Sketch keeps its own, the other modes one for all of them. `lent`: until the command in
    /// hand is left, for a number typed on the sheet.
    Line {
        open: bool,
        lent: bool,
    },
    /// Opens or shuts the AI window, or chooses its tab, model or pace, or has the window go along with the program; what is
    /// absent stays.
    Ai {
        open: Option<bool>,
        tab: Option<Tab>,
        model: Option<String>,
        ask: Option<Ask>,
        pace: Option<Pace>,
        follow: Option<bool>,
    },
    /// The person writes to the program that is connected.
    Tell {
        words: String,
    },
    /// The person moves a step of the program's plan, from 0, `to` another place, says who does it, or starts the plan.
    Plan {
        step: Option<u32>,
        to: Option<u32>,
        does: Option<Does>,
        start: bool,
    },
    /// The person's yes or no to a program's proposal; `words` go back to it with a no.
    Answer {
        proposal: String,
        yes: bool,
        words: String,
    },
    /// Of what is chosen, Properties shows and changes this kind alone; none for all.
    Kind {
        kind: Option<String>,
    },
    /// The next thing clicked gives its look to what is chosen, or to the kind that is shown; or, with `of`, to the pen
    /// ([`Pad::like`]); or that is let go.
    Like {
        on: bool,
        of: Option<Of>,
    },
    /// Ask how what lies at a point of the screen prints, and why.
    TouchPrint {
        x: f64,
        y: f64,
    },
    /// The layer what is drawn goes on, and what is selected with it; `None` for none.
    PickLayer {
        layer: Option<String>,
    },
}

impl Command {
    /// Whether the person's hand is on the drawing with it. The others are the page's own, its settings and its AI window; and a
    /// mode, 3D too, is a way to look: a view turned by hand keeps no agent's views waiting.
    fn is_hand(&self) -> bool {
        !matches!(
            self,
            Self::Resize { .. }
                | Self::Program { .. }
                | Self::Mode { .. }
                | Self::InView { .. }
                | Self::Prefs { .. }
                | Self::OwnModes { .. }
                | Self::Display { .. }
                | Self::Calibrate { .. }
                | Self::Load { .. }
                | Self::Line { .. }
                | Self::Ai { .. }
                | Self::Tell { .. }
                | Self::Plan { .. }
                | Self::Answer { .. }
                | Self::TouchPrint { .. }
                | Self::Kind { .. }
                | Self::Like { .. }
        )
    }
}

/// A pen colour as a command gives it: `"medium"` for the medium's own, `"#rrggbb"`, or `"none"` for a hatch without a fill.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tint {
    None,
    Medium,
    Colour(Colour),
}

impl Tint {
    /// What it changes of a pen.
    pub fn change(self) -> Change {
        if self == Tint::None { Change::Bare } else { Change::Colour(self.colour()) }
    }

    pub(super) fn colour(self) -> Option<Colour> {
        match self {
            Tint::None | Tint::Medium => None,
            Tint::Colour(c) => Some(c),
        }
    }
}

/// Why a command was refused. A refused command changes nothing.
#[derive(Clone, Debug, PartialEq)]
pub enum PadError {
    UnknownTool(String),
    NoSheet(String),
    NoLayer(String),
    Format(String),
    Edit(String),
    Invalid(&'static str),
    Proposal(ProposalRefusal),
    /// A row's call made nothing, and why.
    Call(String),
    /// The same for one step of several, by its number.
    Step(usize, String),
    /// A setting that is not set, and why.
    Setting(String),
    /// A program's question does not read.
    Question(String),
    /// The person said no to the program's proposal, with these words.
    Declined(String),
}

impl std::fmt::Display for PadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PadError::UnknownTool(t) => write!(f, "no tool `{t}`"),
            PadError::NoSheet(s) => write!(f, "no sheet `{s}`"),
            PadError::NoLayer(l) => write!(f, "no layer `{l}`"),
            PadError::Format(e) => write!(f, "not a sketchbook: {e}"),
            PadError::Edit(e) => write!(f, "refused: {e}"),
            PadError::Invalid(why) => f.write_str(why),
            PadError::Proposal(why) => std::fmt::Display::fmt(why, f),
            PadError::Setting(why) => f.write_str(why),
            PadError::Call(why) | PadError::Step(_, why) => write!(f, "the call makes nothing: {why}"),
            PadError::Question(why) => f.write_str(why),
            PadError::Declined(words) if words.is_empty() => {
                f.write_str("the person declined this proposal: ask what to change")
            }
            PadError::Declined(words) => write!(f, "the person declined this proposal and said: {words}"),
        }
    }
}

impl std::error::Error for PadError {}

impl PadError {
    /// The refusal's stable name for a machine caller.
    pub const fn code(&self) -> &'static str {
        match self {
            Self::UnknownTool(_) => "unknown_row",
            Self::NoSheet(_) => "no_sheet",
            Self::NoLayer(_) => "no_layer",
            Self::Format(_) | Self::Question(_) => "bad_request",
            Self::Edit(_) => "refused_by_book",
            Self::Invalid(_) => "invalid",
            Self::Proposal(why) => why.code(),
            Self::Call(_) | Self::Step(..) | Self::Setting(_) => "refused",
            Self::Declined(_) => "declined",
        }
    }

    /// Which step of several was refused.
    pub const fn step(&self) -> Option<usize> {
        if let Self::Step(n, _) = self { Some(*n) } else { None }
    }
}

impl Pad {
    /// A pen value set, by a key or a shortcut: what is picked takes it, as one edit, and the pen stays as it was; with nothing
    /// picked new marks take it.
    pub(super) fn change(&mut self, change: Change) {
        if self.tool.held(&self.sheet).is_some() {
            self.act(&Act::Restyle(change));
        } else {
            let style = self.style();
            self.wear(Style { pen: change.apply(style.pen), ..style });
        }
        self.changed.chrome = true;
    }

    /// Carries out one command.
    pub fn command(&mut self, cmd: Command) -> Result<Effects, PadError> {
        let hand = cmd.is_hand();
        let whole = matches!(cmd, Command::Run { .. } | Command::Typed { .. });
        self.exec(cmd)?;
        self.note_view(whole);
        if hand {
            self.hand_on();
        }
        Ok(self.finish_call())
    }

    /// One command, without collecting its effects.
    pub(super) fn exec(&mut self, cmd: Command) -> Result<(), PadError> {
        match cmd {
            Command::Run { id, key } => self.run_id(&id, key.as_deref().unwrap_or_default())?,
            picks @ (Command::Pick { .. } | Command::PickOf { .. }) => self.exec_pick(picks)?,
            Command::Mode { mode } => self.set_mode(&mode)?,
            Command::InView { space } => {
                self.changed.chrome |= self.in_space != space;
                self.in_space = space;
                self.under_sketch = false; // a view taken in hand is the one that stays when the sketch is left
            }
            Command::OwnModes { modes, offer } => {
                self.offering = offer.unwrap_or(self.offering);
                self.changed.chrome = true;
                modes.into_iter().for_each(|own| self.set_own_modes(own));
            }
            Command::Program { program } => self.set_program(&program)?,
            Command::Undo => self.undo(true),
            Command::Redo => self.undo(false),
            style @ Command::Style { .. } => self.exec_style(style),
            Command::Turn { to, fine } => {
                let style = self.wheeled(self.style(), to, fine);
                self.wear(style);
            }
            Command::Cycle => self.cycle(),
            chosen @ (Command::Part { .. }
            | Command::Parts { .. }
            | Command::Again
            | Command::Aside { .. }
            | Command::Sift(_)
            | Command::Preview(_)
            | Command::LightOn { .. }
            | Command::LightOf { .. }
            | Command::OnName(_)
            | Command::Arrow(_)
            | Command::Kind { .. }
            | Command::Like { .. }
            | Command::TurnNumber(_)
            | Command::Sight(_)) => self.exec_chosen(chosen)?,
            Command::Delete => self.act(&Act::Delete),
            Command::Text { text, width } => self.act(&Act::Text { text, width }),
            Command::Finish => self.enter(),
            Command::Typed { text } => self.typed(&text)?,
            Command::Typing { text } => self.typing(&text),
            Command::Line { open, lent } => self.set_line(open, lent),
            Command::Cancel => self.esc(),
            view @ (Command::Resize { .. } | Command::Zoom { .. } | Command::PanView { .. }) => self.exec_view(view)?,
            Command::Home => self.go_home(),
            setting @ (Command::Shift { .. }
            | Command::Assist(_)
            | Command::Points(_)
            | Command::OwnKey { .. }
            | Command::Once { .. }
            | Command::Lift { .. }
            | Command::TapGap { .. }
            | Command::InstrumentEdge { .. }
            | Command::Stabilization { .. }
            | Command::Display { .. }) => self.exec_setting(setting)?,
            Command::InstrumentSize { kind, percent } => self.instrument_size(kind, percent)?,
            Command::Load { book } => self.load(&book)?,
            Command::Open { book } => self.open(&book)?,
            Command::NewSheet { kind, name } => self.new_sheet(kind, name)?,
            Command::SketchView { frame, half, anew } => self.sketch_view(frame, half, anew)?,
            Command::KeepBehind { sheet, hash, w, h, place } => {
                self.keep_behind(&sheet, Image { hash, w, h }, place)?
            }
            Command::Keep { hash, w, h, at, across, name } => self.keep(Image { hash, w, h }, at, across, name)?,
            Command::Select { sheet } => self.open_sheet(SheetId(sheet))?,
            Command::RenameSheet { sheet, name } => self.rename_sheet(&sheet, name)?,
            Command::SheetState { sheet, hidden, locked, opacity, below, sun } => {
                self.sheet_state(&sheet, [hidden, locked], opacity, below, sun)?
            }
            Command::Together(all) => self.together(all)?,
            Command::Look { sheet, restyle } => self.restyle(&sheet, restyle)?,
            Command::Scale { sheet, n } => self.rescale(&sheet, n)?,
            Command::Step { by } => self.step(by > 0),
            Command::Calibrate { px_per_mm } => self.calibrate(px_per_mm)?,
            Command::Prefs { prefs } => self.take_prefs(*prefs),
            Command::MoveSheet { sheet, by } => self.move_sheet(&sheet, by)?,
            Command::DeleteSheet { sheet } => self.delete_sheet(&sheet)?,
            Command::Hang { sheet, thing } => self.hang(&sheet, thing)?,
            Command::Unhang { sheet, at } => self.unhang(&sheet, at)?,
            Command::CopySketch { sheet } => self.copy_sketch(&sheet)?,
            Command::BesideSolids => self.beside_solids(),
            drawing @ (Command::NewFigure { .. }
            | Command::Title { .. }
            | Command::NewLayer { .. }
            | Command::SetLayer { .. }
            | Command::DeleteLayer { .. }
            | Command::Outline { .. }
            | Command::ChooseOn { .. }
            | Command::LeaveOut { .. }
            | Command::LayerAlone { .. }
            | Command::PickLayer { .. }
            | Command::Row { .. }
            | Command::Ai { .. }
            | Command::Tell { .. }
            | Command::Plan { .. }
            | Command::Answer { .. }
            | Command::TouchPrint { .. }) => self.exec_drawing(drawing)?,
        }
        Ok(())
    }

    fn exec_pick(&mut self, cmd: Command) -> Result<(), PadError> {
        match cmd {
            Command::Pick { tool } => self.pick(&tool),
            Command::PickOf { tool, of } => self.pick_of(&tool, &of),
            _ => unreachable!("`exec` carries out every other command"),
        }
    }

    /// Opens a sheet there is.
    fn open_sheet(&mut self, id: SheetId) -> Result<(), PadError> {
        if self.book.sheet(&id).is_none_or(|s| s.head.meta.deleted) {
            return Err(PadError::NoSheet(id.0));
        }
        self.leaves_drawing();
        self.drops_the_sketch(Some(&id));
        self.turn_to(id);
        // Over the model one only sketches: a tool of 2D would find no drawing there.
        if self.over_the_model() && self.mode != Mode::Sketch {
            self.set_mode(Mode::Sketch.id())?;
        }
        Ok(())
    }

    /// What the pen and the materials are from now on; a colour, a density and an outline what is picked takes too.
    fn exec_style(&mut self, cmd: Command) {
        let Command::Style {
            medium,
            size,
            dash,
            colour,
            opacity,
            outline,
            pattern,
            material,
            sticky,
            craft,
            glow,
            radius,
        } = cmd
        else {
            unreachable!("`exec` sends it elsewhere")
        };
        self.style.pen.medium = medium.unwrap_or(self.style.pen.medium);
        let mut style = self.style();
        style.pen.size = size.unwrap_or(style.pen.size);
        style.pen.dash = dash.unwrap_or(style.pen.dash);
        self.wear(style);
        let colour = colour.map(Tint::change);
        for change in [colour, opacity.map(Change::Opacity), outline.map(Change::Outline)].into_iter().flatten() {
            self.change(change);
        }
        self.style.pattern = pattern.unwrap_or(self.style.pattern);
        self.style.material = material.unwrap_or(self.style.material);
        self.style.sticky = sticky.unwrap_or(self.style.sticky);
        self.style.craft = craft.unwrap_or(self.style.craft);
        self.style.glow = glow.unwrap_or(self.style.glow);
        self.style.radius = radius.unwrap_or(self.style.radius);
        self.changed.chrome = true;
    }

    /// What is chosen, in 3D and by what it is.
    fn exec_chosen(&mut self, cmd: Command) -> Result<(), PadError> {
        match cmd {
            Command::Part { part, place, by, seen } => {
                let solid = part.map(|part| Solid { part: PartId(part), place });
                match seen {
                    Some(seen) => self.pick_there(solid, by, &seen),
                    None => self.pick_solid(solid, by),
                }
            }
            Command::Parts { parts, by, framed } => match framed {
                Some(framed) => self.pick_window(parts, by, &framed),
                None => self.pick_solids(parts, by),
            },
            Command::Again => self.last_again(),
            Command::Aside { at, on, by } => self.aside_at(at, on, by)?,
            Command::Sift(steps) => self.sift(&steps)?,
            Command::Preview(steps) => self.preview(steps),
            Command::LightOn { layers } => self.light_on(&layers),
            Command::LightOf { material } => self.light_of(material.as_deref()),
            Command::OnName(line) => {
                self.tell(&Act::Name(line));
            }
            Command::Kind { kind } => self.show_kind(kind),
            Command::Like { on, of } => self.like(on, of),
            Command::Arrow(way) => {
                if self.moves_lines() && self.life.current() != ludwig_ops::REST {
                    self.act(&Act::Arrow(way));
                }
            }
            Command::Sight(sight) => self.sighted(&sight),
            Command::TurnNumber(to) => self.turn_in_space(&to),
            _ => unreachable!("`exec` sends it elsewhere"),
        }
        Ok(())
    }

    /// Where the view looks and how large it is.
    fn exec_view(&mut self, cmd: Command) -> Result<(), PadError> {
        match cmd {
            Command::Resize { width, height, from } => {
                let from = from.unwrap_or_default();
                if !(width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0 && from.is_finite()) {
                    return Err(PadError::Invalid("a canvas needs a positive size"));
                }
                self.room = Vec2::new(width, height);
                self.view.at = from + self.room * 0.5;
                self.changed.view = true;
                if let Some(b) = Fitted::again(self.fitted, &self.view) {
                    self.fit(b);
                }
                self.stands_anew();
            }
            Command::Zoom { k } => {
                if !(k.is_finite() && k > 0.0) {
                    return Err(PadError::Invalid("a zoom needs a positive factor"));
                }
                self.move_view(crate::gesture::ViewMove::Zoom { about: self.view.at, k });
            }
            Command::PanView { dx, dy } => {
                let delta = crate::Vec2::new(dx, dy);
                if !delta.is_finite() || !self.view.pan(delta).centre.is_finite() {
                    return Err(PadError::Invalid("a pan needs a finite offset"));
                }
                self.move_view(crate::gesture::ViewMove::Pan(delta));
            }
            _ => unreachable!("`exec` sends it elsewhere"),
        }
        Ok(())
    }

    /// How the program answers the hand, and what is shown.
    fn exec_setting(&mut self, cmd: Command) -> Result<(), PadError> {
        match cmd {
            Command::Shift { on } => self.shift = on,
            Command::Assist(by) => self.set_assist(by)?,
            Command::Points(to) => self.set_points(to)?,
            Command::OwnKey { id, on } => self.own_key(id.as_deref(), on)?,
            Command::Once { kind } => self.snap_once(kind.as_deref())?,
            Command::Lift { on } => {
                self.lift = on;
                self.recognizer.set_lift(on);
            }
            Command::TapGap { ms } => {
                if !(TAP_GAP_RANGE.0..=TAP_GAP_RANGE.1).contains(&ms) {
                    return Err(PadError::Invalid("a tap gap is 250 to 1200 ms"));
                }
                self.recognizer.gap_ms = ms;
            }
            Command::InstrumentEdge { alignment } => {
                self.instruments.alignment = alignment;
            }
            Command::Stabilization { percent } => {
                if percent.is_some_and(|n| n > 100) {
                    return Err(PadError::Invalid("stabilization is 0 to 100 percent"));
                }
                self.stabilization = percent;
            }
            Command::Display { display } => {
                if display.valid() != display {
                    return Err(PadError::Invalid("a display setting is out of its range"));
                }
                self.display = display;
            }
            _ => unreachable!("`exec` sends it elsewhere"),
        }
        self.changed.chrome = true;
        Ok(())
    }

    /// The commands on figures, layers and rows.
    fn exec_drawing(&mut self, cmd: Command) -> Result<(), PadError> {
        match cmd {
            Command::NewFigure { name } => self.new_figure(name)?,
            Command::Title { sheet, title } => {
                self.title_sheet(&sheet, title)?;
            }
            Command::NewLayer { name, system } => self.new_layer(name, system)?,
            Command::SetLayer { layers, change } => self.set_layers(&layers, &change)?,
            Command::DeleteLayer { layers } => self.delete_layers(&layers)?,
            Command::Outline { part } => self.open_outline(part)?,
            Command::ChooseOn { layers } => self.choose_on(&layers)?,
            Command::LeaveOut { layers, out } => self.leave_out(&layers, out)?,
            Command::LayerAlone { layer } => self.layer_alone(&layer)?,
            Command::PickLayer { layer } => self.pick_layer(layer)?,
            Command::Row { id, sheet, args } => self.run_row(&id, &sheet, &args)?,
            Command::Ai { open, tab, model, ask, pace, follow } => self.set_ai(open, tab, model, ask, pace, follow)?,
            Command::Tell { words } => self.write_to_program(&words),
            Command::Plan { step, to, does, start } => self.change_plan(step, to, does, start)?,
            Command::Answer { proposal, yes, words } => self.answer_proposal(&proposal, yes, &words)?,
            Command::TouchPrint { x, y } => self.touch_print(Point2::new(x, y)),
            _ => unreachable!("`exec` carries out every other command"),
        }
        Ok(())
    }

    /// Undo, or redo. Undo takes the last point of what is in progress back; with none, and for redo, what the tool has in
    /// progress is kept first. Not inlined: the command table runs it too.
    #[inline(never)]
    pub(super) fn undo(&mut self, back: bool) {
        self.release();
        if back && self.tool.backs() {
            let out = self.tell(&Act::Back);
            self.changed.chrome = true;
            return self.apply(out);
        }
        // At rest what is picked stays so, less what the step takes away.
        let picked = (self.entry.cmd == ludwig_ops::REST).then(|| self.held_things());
        if !(back && self.tool.stays()) {
            self.put_down();
        }
        let (stamp, drawing, before) = (self.stamp(), self.on_a_drawing(), self.revision);
        let from = self.sheet.clone();
        let done = if back {
            edit::undo(&mut self.book, &mut self.history, stamp)
        } else {
            edit::redo(&mut self.book, &mut self.history, stamp)
        };
        if done {
            self.cut_again(stamp);
            self.book_changed();
            self.run_made.went(back, before, self.revision);
            self.scene.sync(&self.book, &self.sheet, &mut self.cache);
            self.stay(drawing);
        }
        if let Some(things) = picked {
            let mut things = things.on(&self.book, &from, &self.sheet);
            things.prune(&self.book, &self.sheet);
            if !things.is_empty() {
                self.hold(things);
            }
        }
        self.changed.chrome = true;
    }

    /// Loads a book and shows its work: the framing its sheet keeps, or else all that is on it; in 3D, where the program
    /// has it, when the book keeps a view of its solids called Home.
    fn open(&mut self, text: &str) -> Result<(), PadError> {
        self.load(text)?;
        self.open_view();
        if self.book.eye_named(HOME, None).is_some()
            && self.program.modes.contains(&Mode::Solid)
            && self.state(Mode::Solid) == ModeState::Ready
        {
            self.in_space = true;
            self.set_mode(Mode::Solid.id())?;
        }
        Ok(())
    }

    fn load(&mut self, text: &str) -> Result<(), PadError> {
        let book = Book::from_json(text).map_err(|e| PadError::Format(e.to_string()))?;
        self.put_down();
        self.book = book;
        self.book_changed();
        self.opened += 1;
        self.history = Default::default();
        self.run_made = Default::default();
        self.marks.clear();
        self.cache = Default::default();
        self.scene.reset();
        self.away.clear();
        self.along = Default::default();
        self.places.forget();
        self.cuts_afresh();
        match self.top() {
            Some(top) => self.sheet = top,
            None => self.first_sheet(),
        }
        let stamp = self.stamp();
        self.cut_again(stamp);
        self.scene.sync(&self.book, &self.sheet, &mut self.cache);
        self.changed.chrome = true;
        self.changed.view = true;
        Ok(())
    }
}
