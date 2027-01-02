//! Tools: one state machine per tool, behind one trait.
//!
//! A tool receives [`Event`]s in sheet units (the pad has converted them and run the aids) and answers each with an
//! [`Outcome`]: edits to commit, a new draft to show, a view shift. It reads the book and the derived cache through
//! [`Cx`] and never changes either: only the pad commits. Keys the client forwards (Tab, Delete) and typed text
//! arrive as an [`Act`]; what the chrome shows of a tool's state comes back as its [`Status`]. Adding a tool is one
//! file here, one entry in [`catalogue`] and its tests.

mod aim;
mod assist;
pub mod catalogue;
mod compass;
mod dimensioner;
mod eraser;
mod framer;
mod freehand;
mod hand;
mod hatcher;
mod look;
mod matcher;
pub(crate) mod picked;
mod points;
mod polyline;
mod region;
pub(crate) mod select;
mod space;
mod sweeper;
pub mod talk;
mod taper;
mod things;
pub(crate) mod writer;

pub(crate) use aim::along;
pub(crate) use aim::steady_step;
pub use aim::{Aim, Hold, Sight, polar, steady};
pub use assist::{Assist, SIGNS, STEPS, Sign, strokes};
pub use compass::Compass;
pub use dimensioner::Dimensioner;
pub use eraser::GUIDE;
pub(crate) use eraser::circle_guide;
pub use eraser::{CIRCLE_PX, Erase, Eraser};
pub use framer::Framer;
pub use freehand::Freehand;
pub use hand::Hand;
pub use hatcher::Hatcher;
pub use matcher::Matcher;
pub use points::{Points, PointsOn, Pull};
pub(crate) use points::{is_sketch, points_of};
pub use polyline::Polyline;
pub use region::{Region, sliver};
pub use select::Select;
pub use space::{Edge, InSpace};
pub use sweeper::{Sweep, Sweeper};
pub use taper::Taper;
pub use things::{Away, Spot, Things, by_sheet};
pub(crate) use things::{and, free};
pub use writer::{Writer, Writes};

use crate::gesture::Point;
use crate::instrument::{Scope, Shown};
use crate::taps::{NEAR_PX, Pairs, Pointer};
use crate::{Point2, Vec2};
use ludwig_book::cache::Cache;
use ludwig_book::collage::Craft;
use ludwig_book::edit::{Edit, Follower};
use ludwig_book::eye::EyeId;
use ludwig_book::grid::{Grid, GridId};
use ludwig_book::group;
use ludwig_book::hatch::Pattern;
use ludwig_book::json::{Error, Fields, FromJson, Out, ToJson, Value};
use ludwig_book::layer::{DrawnOn, Ink, LayerDef, LayerId};
use ludwig_book::level::LevelId;
use ludwig_book::light::Glow;
use ludwig_book::line_type::LineTypeId;
use ludwig_book::matter::MatterId;
use ludwig_book::model::{Anchor, Book, CAPITAL, Guide, ItemId, PartId, Sheet, SheetId, SheetKind, Sticky};
use ludwig_book::nib;
use ludwig_book::paint::Part;
use ludwig_book::paper;
use ludwig_book::pen::{Change, Outline, Pen, Size, em_px};
use ludwig_book::places::PlaceId;
use ludwig_book::prints::{Print, PrintId};
use ludwig_book::recipe::RecipeId;
use ludwig_book::section::Built;
use ludwig_book::tape::Tapes;
use ludwig_book::used::UseId;
use ludwig_book::view::CSS_PX_PER_MM;
use ludwig_material::catalogue::Material;
use std::borrow::Cow;

/// A contact as a tool sees it: the recognizer's gestures with points in sheet units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// A contact begins. `latched` when the press put the pen down (a double tap).
    Begin {
        p: Point,
        count: u32,
        latched: bool,
    },
    Move {
        p: Point,
    },
    /// The contact ends and is kept; `tap` is its series count when it never moved.
    End {
        p: Point,
        tap: Option<u32>,
    },
    /// The contact is void.
    Cancel,
    /// A tap series is over.
    Settled {
        count: u32,
        at: Point2,
    },
    Hover {
        p: Point,
    },
}

/// Why a line of one or two points does not close.
pub const FEW_TO_CLOSE: &str = "a line closes from three points on";

/// Which exact geometry a spatial tool asks the 3D view to return.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PlanePick {
    Face = 1,
    Edge = 2,
    Point = 3,
    FaceWithGuide = 4,
}

/// A key or text a client passes to the active tool.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Plane(ludwig_book::frame::Frame),
    Edge([ludwig_book::Point3; 2]),
    Position(ludwig_book::Point3),
    /// Tab: the next of the overlapping candidates (items under the pointer, regions around it).
    Cycle,
    /// C: the line in progress runs back to its first point.
    Close,
    /// Undo with something in progress ([`Tool::backs`]): the last point goes, and what is left shows.
    Back,
    /// Delete or Backspace: remove what is selected.
    Delete,
    /// The text of the note being typed, as it stands; `width` is its widest line in em, as the client measured it.
    Text {
        text: String,
        width: Option<f64>,
    },
    /// A number typed for what the tool measures itself now ([`talk::Step::Own`]): the radius about a centre picked.
    Measure(f64),
    /// Several of them typed in one go, as they were typed ([`talk::Step::Each`]).
    Steps(String),
    /// R: the next place is one of what is there, and the one after it what that has to match.
    Reference,
    /// A value picked or a shortcut (a colour, an opacity, an outline, X, D): the selection takes it, as one edit.
    Restyle(Change),
    /// The pen as a key set it, for a tool that says its own look ([`Tool::look`]) and has made what has it: that takes it.
    Dress(Pen),
    /// A part picked where it is seen as a solid, at one of its places; without one, all of it.
    Part(PartId, Option<PlaceId>),
    /// The parts that were picked before the command: they come beside the items it was handed.
    Parts(Vec<Spot>),
    /// The same of lines that lie on other drawings than the one in hand.
    Away(Vec<Away>),
    /// Another drawing is in hand now, in place of this one.
    Turned(SheetId),
    /// Things picked where they are seen in the model: in place of what is selected, or beside it, and once more they are let go.
    Things(Things, bool),
    /// The grid that was chosen before the command, and the keys of its lines where only some of them were.
    Grid(GridId, Vec<u32>),
    /// The pointer is on the name of this line of a grid, which the page draws; on none.
    Name(Option<(GridId, u32)>),
    /// An arrow key: what is chosen of a grid goes one round step right or up, or with less than none left or down.
    Arrow([f64; 2]),
    /// Of what is chosen only these stay lit, until something else is chosen.
    Light(Vec<ItemId>),
    /// The next thing clicked gives its look to what is chosen; or that is let go.
    Like(bool),
    /// A point of the line that is picked was taken hold of, and only part of the line goes with it: Stretch pulls it.
    Pull(Pull),
}

/// A note open for typing, for the client's text field.
#[derive(Clone, Debug, PartialEq)]
pub struct Editing {
    /// The first line's top left, sheet units.
    pub at: Point2,
    /// Font size, sheet units.
    pub em: f64,
    pub text: String,
    /// The paper as `"#rrggbb"`, for a sticky note.
    pub paper: Option<String>,
    /// One line, which Enter keeps (a dimension's number).
    pub line: bool,
    /// A typewriter's cell in em: the page shows each letter struck, and the field only its cursor.
    pub cell: Option<f64>,
    /// The widest a line may be typed, in em: the field breaks a longer one between two words.
    pub wrap: Option<f64>,
}

/// What the chrome shows of the active tool's state.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Status {
    /// Lines selected, on whichever drawing they lie.
    pub selected: usize,
    /// Which of several overlapping candidates is shown, and how many there are (Tab steps through them).
    pub choice: Option<[usize; 2]>,
    pub editing: Option<Editing>,
    /// A preview length reduced to fit its geometry, in sheet units.
    pub limited_length: Option<f64>,
    /// A grid of the building is chosen (G7), or lines of it.
    pub grid: Option<GridId>,
    /// The keys of those lines (DS6); none where all of it is chosen.
    pub grid_lines: Vec<u32>,
    /// The next thing clicked gives its look to those selected.
    pub likens: bool,
}

/// How far lines of a grid are from where they were, for the words beside them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shift {
    /// To the right or up, or less than none, in mm.
    pub by: f64,
    /// The line before and the one after, by their keys, and how far they are then.
    pub beside: [Option<(u32, f64)>; 2],
    /// How many posts, walls and other things go along.
    pub along: [u32; 3],
    /// Those things, each the part, its place and how far it goes in the building, for who shows them in 3D.
    pub went: Vec<(PartId, PlaceId, [f64; 3])>,
}

struct Goes<'a> {
    part: &'a PartId,
    place: PlaceId,
    by: &'a [f64; 3],
}

impl ToJson for Goes<'_> {
    fn write(&self, out: &mut Out) {
        out.obj().field("part", &self.part.0).field("place", &self.place).field("by", self.by);
    }
}

impl ToJson for Shift {
    fn write(&self, out: &mut Out) {
        let beside: Vec<_> = self.beside.iter().map(|b| b.map(|(key, far)| [f64::from(key), far])).collect();
        let went: Vec<_> = self.went.iter().map(|(part, place, by)| Goes { part, place: *place, by }).collect();
        out.obj().field("by", &self.by).field("beside", &beside).field("along", &self.along).field("went", &went);
    }
}

/// What new marks are made with: the pen, the pattern a hatch lays, the material a section hatch lays, the paper a
/// sticky note takes; and the size of the circle eraser.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Style {
    pub pen: Pen,
    pub pattern: Pattern,
    pub material: Material,
    pub sticky: Sticky,
    /// The paper a collage's piece is cut from.
    pub craft: Craft,
    /// The colour of a light.
    pub glow: Glow,
    /// The circle eraser's size, on [`CIRCLE_PX`].
    pub radius: Size,
}

impl Default for Style {
    fn default() -> Self {
        // A new hatch has an outline in its medium's colour (H10); every other mark drops it.
        let pen = Pen { outline: Outline::Ink(None), ..Pen::default() };
        let material = Material::Concrete;
        Self {
            pen,
            pattern: Pattern::Lines45,
            material,
            sticky: Sticky::default(),
            craft: Craft::default(),
            glow: Glow::default(),
            radius: Size::default(),
        }
    }
}

impl Style {
    /// The size that control sets: the circle eraser's and a tape's, or the pen's.
    pub(crate) fn size(&mut self, control: catalogue::Control) -> &mut Size {
        if control == catalogue::Control::Radius { &mut self.radius } else { &mut self.pen.size }
    }
}

/// New item ids: a per-pad prefix and a counter, skipping ids the sheet already has.
#[derive(Clone, Debug)]
pub struct Ids {
    prefix: String,
    next: u64,
}

impl Ids {
    pub fn new(prefix: impl Into<String>) -> Self {
        Self { prefix: prefix.into(), next: 1 }
    }

    /// A fresh id on `sheet`. Deleted items keep their ids, so those count as taken.
    pub fn item(&mut self, sheet: Option<&Sheet>) -> ItemId {
        ItemId(self.free(|id| sheet.is_none_or(|s| s.item(&ItemId(id.into())).is_none())))
    }

    /// A fresh id for a part of `book`.
    pub fn part(&mut self, book: &Book) -> PartId {
        PartId(self.free(|id| book.part(&PartId(id.into())).is_none()))
    }

    /// A fresh id for a building type.
    pub fn part_type(&mut self, book: &Book) -> ludwig_book::types::TypeId {
        use ludwig_book::types::TypeId;
        TypeId(self.free(|id| book.part_type(&TypeId(id.into())).is_none()))
    }

    /// A fresh id for a layer of `book`.
    pub fn layer(&mut self, book: &Book) -> LayerId {
        LayerId(self.free(|id| book.layer(&LayerId(id.into())).is_none()))
    }

    /// A fresh id for a print look of `book`.
    pub fn print(&mut self, book: &Book) -> PrintId {
        PrintId(self.free(|id| book.print(&PrintId(id.into())).is_none()))
    }

    /// A fresh id for a kept view of `book`.
    pub fn eye(&mut self, book: &Book) -> EyeId {
        EyeId(self.free(|id| book.eye(&EyeId(id.into())).is_none()))
    }

    /// A fresh id for the grid of `book`.
    pub fn grid(&mut self, book: &Book) -> GridId {
        GridId(self.free(|id| book.grid(&GridId(id.into())).is_none()))
    }

    /// A fresh id for a recipe of `book`.
    pub fn recipe(&mut self, book: &Book) -> RecipeId {
        RecipeId(self.free(|id| book.recipe(&RecipeId(id.into())).is_none()))
    }

    /// A fresh id for a run of a recipe of `book`.
    pub fn used(&mut self, book: &Book) -> UseId {
        UseId(self.free(|id| book.used(&UseId(id.into())).is_none()))
    }

    /// A fresh id for a material of `book`.
    pub fn material(&mut self, book: &Book) -> MatterId {
        MatterId(self.free(|id| book.matter(&MatterId(id.into())).is_none()))
    }

    /// A fresh id for a level of `book`.
    pub fn level(&mut self, book: &Book) -> LevelId {
        LevelId(self.free(|id| book.level(&LevelId(id.into())).is_none()))
    }

    /// A fresh id for a line type of `book`.
    pub fn line_type(&mut self, book: &Book) -> LineTypeId {
        LineTypeId(self.free(|id| book.line_type(&LineTypeId(id.into())).is_none()))
    }

    fn free(&mut self, free: impl Fn(&str) -> bool) -> String {
        loop {
            let id = format!("{}-{}", self.prefix, self.next);
            self.next += 1;
            if free(&id) {
                return id;
            }
        }
    }
}

/// Sheet units to a px of a pen's width on `sheet`, seen at `zoom` to a screen px: by the paper in Ludwig, as it is seen in
/// the pad's Sketch.
pub(crate) fn nib_on(book: &Book, sheet: &SheetId, layered: bool, zoom: f64) -> f64 {
    book.sheet(sheet).filter(|_| layered).map_or(zoom, |s| nib::nib(book, s, zoom))
}

/// What a tool may read while it handles an event.
pub struct Cx<'a> {
    pub book: &'a Book,
    pub cache: &'a mut Cache,
    /// The active sheet; it exists in `book`.
    pub sheet: &'a SheetId,
    pub style: Style,
    /// The layer new marks go on.
    pub layer: Option<LayerId>,
    /// Whether what is drawn lies on the project's layers, at the drawing's scale: in Sketch it does not ([`Cx::sketch`]).
    pub layered: bool,
    /// Sheet units per screen px at the current zoom.
    pub units_per_px: f64,
    /// What the hand points with, which sets how far it reaches.
    pub pointer: Pointer,
    pub ids: &'a mut Ids,
    /// What holds the current contact's points: an instrument's edge, the quick rule, or the hand.
    pub guide: Guide,
    pub edge_ink: Option<ludwig_book::model::EdgeInk>,
    pub stabilization: Option<u32>,
    /// The hand is in a 3D view.
    pub in_space: bool,
    /// When the hand's time 0 was, in ms since 1970.
    pub epoch_ms: f64,
    /// How high over the figure's plane the place is, where it is taken in a 3D view; a drawing says nothing of it.
    pub high: Option<f64>,
    /// What the next place is held to: the lock, a typed angle or a typed first side.
    pub held: Option<Hold>,
    /// What helps the hand to be exact, Shift reckoned with.
    pub assist: Assist,
    /// Where what is picked shows its points.
    pub points: &'a Points,
    /// What a call has to say beside its edits, for whoever approves them.
    pub notes: Vec<String>,
    pub aim: Aim,
    /// What goes along with items that are moved, where a host says it.
    pub follow: Option<catalogue::Follow>,
    /// Who builds the solids, where the host has an engine.
    pub engine: Option<&'a mut Follower>,
}

impl Cx<'_> {
    /// What the engine says of the solids as they stand; `None` while it cannot answer.
    pub fn built(&mut self) -> Option<Built> {
        self.engine.as_mut()?.built(self.book, &[])
    }

    pub fn active(&self) -> Option<&Sheet> {
        self.book.sheet(self.sheet)
    }

    /// How many sheet units a px is, where these show their points on the sheet in hand.
    pub(crate) fn points_of(&self, picked: &Things) -> Option<f64> {
        let sketch = points::is_sketch(self.active()?.head.kind, self.layered);
        let shown = self.points.show(self.sheet, picked, (Some(self.sheet), self.assist.points, sketch));
        shown.then_some(self.units_per_px)
    }

    /// The sketch in hand, which has layers of its own (2.7); `None` where a layer's name means one of the project.
    pub fn sketch(&self) -> Option<&SheetId> {
        self.active().filter(|s| !self.layered && s.head.kind == SheetKind::Trace).map(|_| self.sheet)
    }

    /// Leaves in `ids` the items that may change, and says why the others are out. With none of them free all stay in: the book
    /// refuses the change, and says why.
    pub fn free(&self, ids: &mut Vec<ItemId>) -> Option<String> {
        things::free(self.book, self.sheet, ids)
    }

    /// What `does` makes with another sheet in hand, for what is picked there.
    pub fn on<T>(&mut self, sheet: &SheetId, does: impl FnOnce(&mut Cx) -> T) -> T {
        let mut there = Cx {
            cache: &mut *self.cache,
            sheet,
            layer: self.layer.clone(),
            ids: &mut *self.ids,
            held: None,
            notes: std::mem::take(&mut self.notes),
            aim: Aim::default(),
            engine: self.engine.as_deref_mut(),
            ..*self
        };
        let made = does(&mut there);
        self.notes = there.notes;
        made
    }

    /// What goes along when `items` move by `by`, but for those that may not change: more items of the sheet, and the edits for
    /// what is elsewhere.
    pub fn along(&self, items: &[ItemId], by: Vec2) -> (Vec<ItemId>, Vec<Edit>) {
        let mut free = items.to_vec();
        // With none of them free nothing moves, so nothing goes along.
        if let Some(sheet) = self.active() {
            group::free(self.book, sheet, &mut free);
        }
        self.follow.map_or_else(Default::default, |follow| follow(self, &free, by))
    }

    /// The place taken for `at`, which is what is near the pointer at `hand`, from the one before it: where the lock or
    /// what was typed holds it, else under ortho level or upright. A 3D view has held it already.
    pub fn hold(&self, from: Option<Point2>, hand: Point2, at: Point2) -> Point2 {
        match (from, self.held) {
            (_, Some(held)) => held.of(from, at),
            (Some(from), None) if self.assist.ortho && !self.aim.exact && self.high.is_none() => {
                Assist::square(from, hand, at)
            }
            _ => at,
        }
    }

    /// How far past its ink a whole thing is still picked, sheet units.
    pub fn reach(&self) -> f64 {
        self.pointer.reach_px() * self.units_per_px
    }

    /// How far from the pointer an exact target or a curve may lie, sheet units.
    pub fn aperture(&self) -> f64 {
        self.pointer.aperture_px() * self.units_per_px
    }

    /// Sheet units to a px of an exact line's width, and so how large what goes with it is: lettering, a hatch's pitch.
    pub fn nib(&self) -> f64 {
        nib_on(self.book, self.sheet, self.layered, self.units_per_px)
    }

    /// The same for what is made of the sheet's own stuff, as a piece of paper or a print: as fine as the paper it lies on; a
    /// sheet that is not paper is as large as it is seen.
    pub fn fine(&self) -> f64 {
        let paper = self.active().and_then(|s| s.head.anchor.paper_per_unit());
        paper.map_or(self.units_per_px, |k| 1.0 / (CSS_PX_PER_MM * k))
    }

    /// The look the active sheet prints in, and is shown in.
    pub fn print(&self) -> Option<&Print> {
        self.book.print_on(self.sheet)
    }

    /// How things are drawn on the active sheet.
    pub fn drawn_on(&self) -> DrawnOn<'_> {
        self.book.drawn_on(self.sheet)
    }

    /// The em of new lettering: as high on the screen as the pen's size says, but in Ludwig the nearest height on paper that
    /// drawings are lettered in (V103).
    pub fn em(&self) -> f64 {
        let em = em_px(self.style.pen.size) * self.nib();
        let paper = self.paper().filter(|_| self.layered);
        paper.map_or(em, |k| paper::lettering(em * CAPITAL * k) / (CAPITAL * k))
    }

    /// Paper mm per unit of the sheet worked on: of a model as on paper of the size it is seen at; a table has none.
    pub fn paper(&self) -> Option<f64> {
        let anchor = &self.active()?.head.anchor;
        let seen = || 1.0 / (CSS_PX_PER_MM * self.nib());
        (!matches!(anchor, Anchor::Table { .. })).then(|| anchor.paper_per_unit().unwrap_or_else(seen))
    }

    /// What a new mark is drawn with, and the layer it goes on.
    pub fn ink(&self) -> Ink {
        Ink { pen: self.style.pen, layer: self.layer.clone() }
    }
}

/// What is shown while a tool works and is not yet in the book.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Draft {
    /// Drawn above the active sheet's items, in sheet units.
    pub parts: Vec<Part>,
    /// Items of the active sheet not drawn while the draft stands (what the eraser has touched).
    pub hidden: Vec<ItemId>,
}

impl Draft {
    pub fn is_empty(&self) -> bool {
        self.parts.is_empty() && self.hidden.is_empty()
    }
}

/// A tool's answer to one event.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Outcome {
    /// Committed by the pad as one undo step.
    pub edits: Vec<Edit>,
    /// The command of the tool in hand as a program would call it, with these arguments: what that makes is committed the same way.
    pub runs: Option<Value>,
    /// The same, run for nothing where nothing is drawn or built yet: the tool sees what comes of it ([`Tool::tried`]).
    pub tries: Option<Value>,
    /// They finish what the tool made last, as the words of a leader do: one undo takes back both.
    pub ends: bool,
    /// The new draft; `None` leaves the shown draft as it is.
    pub draft: Option<Draft>,
    /// What the draft shows in the model, for the 3D views.
    pub space: Option<Box<InSpace>>,
    /// The draft's parts on sheets other than the active one.
    pub aside: Vec<(SheetId, Vec<Part>)>,
    /// Move the view so the sheet shifts by this, in sheet units.
    pub shift: Option<Vec2>,
    /// The operator in hand has completed by itself: the tool beneath comes back.
    pub done: bool,
    /// A refused action to report in the chrome.
    pub refusal: Option<Cow<'static, str>>,
    /// What the edits did, where the drawing in hand does not show it.
    pub said: Option<String>,
    /// That was read off the drawing, so it stays in the command line as well.
    pub read: bool,
    /// The item whose look and layer the pen takes from now on.
    pub wears: Option<ItemId>,
    /// The sheet that the edits made and that the hand goes on with.
    pub opens: Option<SheetId>,
}

impl Outcome {
    pub fn draft(draft: Draft) -> Self {
        Self { draft: Some(draft), ..Self::default() }
    }

    /// A draft of ink on several sheets, `active` the one in hand.
    pub fn laid(active: &SheetId, ink: impl Iterator<Item = (SheetId, Vec<Part>)>) -> Self {
        let (mut parts, mut aside) = (Vec::new(), Vec::new());
        for (sheet, more) in ink {
            if sheet == *active { parts.extend(more) } else { aside.push((sheet, more)) }
        }
        Self { aside, ..Self::draft(Draft { parts, hidden: Vec::new() }) }
    }

    /// Commit `edits` and clear the draft.
    pub fn commit(edits: Vec<Edit>) -> Self {
        Self { edits, draft: Some(Draft::default()), ..Self::default() }
    }

    /// Commit `edits`, clear the draft and end the operator in hand.
    pub fn done(edits: Vec<Edit>) -> Self {
        Self { done: true, ..Self::commit(edits) }
    }

    /// The same, with what the edits did in words, once they are in the book.
    pub fn saying(self, words: impl Into<String>) -> Self {
        Self { said: Some(words.into()), ..self }
    }

    pub fn refusal(message: impl Into<Cow<'static, str>>) -> Self {
        Self { refusal: Some(message.into()), ..Self::clear() }
    }

    /// The same, with what the draft shows in the model.
    pub fn in_space(self, space: InSpace) -> Self {
        Self { space: Some(Box::new(space)), ..self }
    }

    /// Clear the draft.
    pub fn clear() -> Self {
        Self::draft(Draft::default())
    }
}

/// What the next step of a tool looks for under the pointer in a view of the model.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Seeks {
    /// A place, drawn to the corners and the edges of solids too.
    #[default]
    Place,
    /// A line that shows there.
    Line,
    /// A side: it is drawn to nothing.
    Side,
    /// The area round the pointer, on the height where one shows: drawn to nothing as well.
    Area,
}

/// One tool.
pub trait Tool {
    fn on(&mut self, ev: &Event, cx: &mut Cx) -> Outcome;

    /// What its command would make ([`Outcome::tries`]), and nothing else, is the project of `cx`.
    fn tried(&mut self, _cx: &mut Cx) -> Outcome {
        Outcome::default()
    }

    /// The tool is put down (another is picked): keep what is pending, such as a tap waiting to settle. The pad
    /// has already ended any contact.
    fn finish(&mut self, _cx: &mut Cx) -> Outcome {
        Outcome::default()
    }

    /// The tool drops what it has not committed (Escape).
    fn abort(&mut self) -> Outcome {
        Outcome::clear()
    }

    /// Whether the tool has something in progress that Enter keeps and Escape drops: a stroke, one open point, a
    /// selection, a note being typed. Escape drops it before it takes away an instrument.
    fn busy(&self) -> bool {
        false
    }

    /// Whether what is in progress is a whole thing as it stands, as a line of two points: Escape then ends the command and keeps it.
    fn keeps(&self) -> bool {
        false
    }

    /// Whether it goes on where it is after an undo of what it made.
    fn stays(&self) -> bool {
        self.closes()
    }

    /// Whether all it made is one undo step once it is put away; until then each one can be undone alone.
    fn one_step(&self) -> bool {
        false
    }

    /// Whether [`Act::Close`] is its own now: a line in progress runs back to its first point, a turn makes a copy.
    fn closes(&self) -> bool {
        false
    }

    /// Whether undo is the tool's now: [`Act::Back`] lets the last point of what is in progress go. Else the book is undone, and
    /// a line whose pieces are in the book already looks there for its end ([`Tool::follow`]).
    fn backs(&self) -> bool {
        false
    }

    /// Whether a double tap latches the pen for this tool. Tools that read double taps themselves say no.
    fn latching(&self) -> bool {
        true
    }

    /// Whether its mark goes on while the hand rests: the contact then moves with time alone.
    fn goes_on(&self) -> bool {
        false
    }

    /// When a second quick press is a double tap to it, and no place of its own.
    fn pairs(&self) -> Pairs {
        Pairs::Near
    }

    /// Whether aids constrain this tool's points.
    fn aided(&self) -> bool {
        true
    }

    /// Whether laid instruments and the quick rule hold this tool's strokes.
    fn guided(&self) -> bool {
        false
    }

    /// An instrument the tool holds while it works (the compass), drawn on the desk.
    fn figure(&self, _scope: &Scope) -> Option<Shown> {
        None
    }

    /// The solids in hand, each whole or one of its places; none where it takes no solids.
    fn solids(&self) -> Option<Vec<Spot>> {
        None
    }

    /// The lines in hand that lie on other drawings; none where it works on one drawing alone.
    fn away(&self) -> Option<Vec<Away>> {
        None
    }

    /// Whether each pick is a solid that is there, so that a place typed for it says which.
    fn picks_solids(&self) -> bool {
        false
    }

    /// Whether what is dragged is a command's to move, and from where: the chosen line of the grid, or a solid by its line in a
    /// section. That command takes over.
    fn drags(&self) -> Option<Point2> {
        None
    }

    /// The point of the picked line that is dragged, where it is that: Stretch takes over, or Move where the whole line goes.
    fn pulls(&self) -> Option<&Pull> {
        None
    }

    /// The grid as it would be now, while its lines are on their way to another place, and how far they are.
    fn grid_now(&self) -> Option<(&Grid, &Shift)> {
        None
    }

    /// Whether its places can be held to one way from the place before.
    fn locks(&self) -> bool {
        false
    }

    /// Whether it can be given a reference now ([`Act::Reference`]).
    fn refers(&self) -> bool {
        false
    }

    /// Whether a click in a 3D view is for its next step as one on the drawing is; else the click picks the solid that lies there, and
    /// where none lies it goes to the step.
    fn aims(&self) -> bool {
        false
    }

    /// What that step looks for.
    fn seeks(&mut self, _cx: &Cx) -> Seeks {
        Seeks::Place
    }

    /// Whether the step would take what goes all round this place, of lines as high as [`Cx::high`].
    fn encloses(&mut self, _at: Point2, _cx: &Cx) -> bool {
        false
    }

    /// Where its next step asks how high something goes: a place of the figure, and how high over it that begins. A 3D view then
    /// takes the pointer along the upright there.
    fn upright(&self) -> Option<(Point2, f64)> {
        None
    }

    /// The reference needed to construct a drawing plane, if any.
    fn plane_pick(&self) -> Option<PlanePick> {
        None
    }

    /// Where the aids measure from, if not from where the contact began (the last vertex of a polyline).
    fn anchor(&self) -> Option<Point2> {
        None
    }

    /// A line is under way that is cut at the papers' edges ([`ludwig_book::route`]): it may go on over another paper.
    fn crosses_papers(&self) -> bool {
        false
    }

    /// The tool takes a press before the instruments on the desk do: edit paper's handles may lie under a rule.
    fn before_desk(&self) -> bool {
        false
    }

    /// What the tool shows with nothing in progress, asked at the end of every call to the pad: `Some` only when it
    /// changed since the tool last said (put in hand, the book undone, another sheet, the view zoomed).
    fn refresh(&mut self, _cx: &mut Cx) -> Option<Draft> {
        None
    }

    /// What the tool shows of something in progress, asked after a change of the book that may not be its own: a row
    /// of a window, or an agent, may have changed what is selected.
    fn follow(&mut self, _cx: &mut Cx) -> Option<Draft> {
        None
    }

    /// A sheet's paper as the tool drags it, shown in its place until the drag is kept (edit paper).
    fn framing(&self) -> Option<crate::scene::Framing> {
        None
    }

    /// A key or text the client passes on.
    fn act(&mut self, _act: &Act, _cx: &mut Cx) -> Outcome {
        Outcome::default()
    }

    fn status(&self) -> Status {
        Status::default()
    }

    /// How what it makes is drawn, for a tool that says so itself, and the grid it is of where that is made: a key then changes it ([`Act::Dress`]).
    fn look(&self, _book: &Book) -> Option<(LayerDef, Option<GridId>)> {
        None
    }

    /// What it wants next and what can be set of it, in the words a person reads ([`talk`]).
    fn talk(&self, _at: &talk::Where) -> talk::Talk {
        talk::Talk::default()
    }

    /// The items the tool has selected, handed to the tool that takes its place.
    fn selection(&self) -> Vec<ItemId> {
        Vec::new()
    }

    /// The first of the things picked at rest, one of the sheet `_on` in hand before any other: the value keys show its look, and change it
    /// and nothing else.
    fn held(&self, _on: &SheetId) -> Option<Away> {
        None
    }

    /// Takes the selection of the tool it replaces and shows it; a tool that keeps none lets it go.
    fn hand(&mut self, _items: Vec<ItemId>, _cx: &mut Cx) -> Outcome {
        Outcome::default()
    }
}

/// The live items of the active sheet in reach of `p`, but for strokes of a rubber and tapes taken off, which nobody sees: those right under it topmost first, then the others, nearest first.
pub fn under(cx: &mut Cx, p: Point2) -> Vec<ItemId> {
    within(cx, p, cx.reach())
}

/// The same, no farther than `reach`.
pub(crate) fn within(cx: &mut Cx, p: Point2, reach: f64) -> Vec<ItemId> {
    let near = NEAR_PX * cx.units_per_px;
    let Some(sheet) = cx.book.sheet(cx.sheet) else { return Vec::new() };
    let probe = ludwig_book::hit::Bounds { min: p, max: p };
    let mut met = Vec::new();
    let all: Vec<_> = sheet.live().collect();
    let tapes = Tapes::among(all.iter().copied());
    for (nth, item) in
        all.into_iter().enumerate().rev().filter(|(_, i)| !i.rubs && !cx.book.passes(sheet.head.left_out(), i))
    {
        if tapes.gone(nth, item) {
            continue;
        }
        let d = cx.cache.get(cx.book, cx.sheet, item);
        if !d.bounds.is_some_and(|b| b.grow(reach).contains(&probe)) || !d.shape.touches(p, reach) {
            continue;
        }
        let far = (0..).find(|i| {
            let r = near * (1.0 + 0.5 * f64::from(*i));
            r >= reach || d.shape.touches(p, r)
        });
        met.push((far.unwrap_or(0), ItemId(item.meta.id.clone())));
    }
    ludwig_math::sorted::sort_by(&mut met, |a, b| a.0.cmp(&b.0));
    met.into_iter().map(|(_, id)| id).collect()
}

impl ToJson for Style {
    fn write(&self, out: &mut Out) {
        out.obj()
            .field("pen", &self.pen)
            .field("pattern", &self.pattern)
            .field("material", &self.material)
            .field("sticky", &self.sticky)
            .field("craft", &self.craft)
            .field("glow", &self.glow)
            .field("radius", &self.radius);
    }
}

impl FromJson for Style {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Self {
            pen: f.req("pen")?,
            pattern: f.req("pattern")?,
            material: f.or("material", Material::Concrete)?,
            sticky: f.or("sticky", Sticky::default())?,
            craft: f.or("craft", Craft::default())?,
            glow: f.or("glow", Glow::default())?,
            radius: f.or("radius", Size::default())?,
        })
    }
}

impl ToJson for Editing {
    fn write(&self, out: &mut Out) {
        out.obj()
            .field("at", &self.at)
            .field("em", &self.em)
            .field("text", &self.text)
            .field("paper", &self.paper)
            .field("line", &self.line)
            .field("cell", &self.cell)
            .field_if(self.wrap.is_some(), "wrap", &self.wrap);
    }
}

impl ToJson for Status {
    fn write(&self, out: &mut Out) {
        let mut fields = out.obj();
        fields.field("selected", &self.selected).field("choice", &self.choice).field("editing", &self.editing);
        if let Some(length) = self.limited_length {
            fields.field("limited_length", &length);
        }
        if let Some(grid) = &self.grid {
            fields.field("grid", &grid.0).field("grid_lines", &self.grid_lines);
        }
        fields.field_if(self.likens, "likens", &true);
    }
}
