//! Edits: the only way to change a book.
//!
//! [`commit`] turns a batch of [`Edit`]s into one undo step, all or nothing. Every change writes a whole sheet head
//! or item with its version bumped and a fresh nonce from the caller's [`Stamp`]. Undo and redo write the earlier
//! state back as a new version, so a peer sees them as ordinary changes; an undo also overrides whatever a peer did
//! to the same item since. [`merge`] joins a copy from a peer and never touches local history.

mod across;
mod change;
mod checks;
mod follow;
mod heads;
mod index;
mod items;
mod named;
mod outlines;
mod own;
mod recut;
mod writer;

use crate::Vec2;
use crate::eye::{Eye, EyeDef, EyeId};
use crate::family::{Family, Fit};
use crate::grid::{Grid, GridDef, GridId};
use crate::hung::Hung;
use crate::json::{self, ToJson};
use crate::layer::{Layer, LayerDef, LayerId, Own};
use crate::level::{Level, LevelDef, LevelId};
use crate::line_type::{LineType, LineTypeDef, LineTypeId};
use crate::matter::{Matter, MatterDef, MatterId};
use crate::model::{
    Anchor, Body, Book, Edge, Fill, GroupId, Hatch, Hid, Item, ItemId, Meta, Place, Rect, Sheet, SheetHead, SheetId,
    SheetKind,
};
use crate::off::{Mark, Marked};
use crate::order::OrderKey;
use crate::paper::Stock;
use crate::part::{Definition, Part, PartId};
use crate::pen::Pen;
use crate::places::PlaceId;
use crate::prints::{Print, PrintDef, PrintId};
use crate::recipe::{Recipe, RecipeDef, RecipeId};
use crate::refs::CurveRef;
pub use crate::refused::EditError;
use crate::title::Title;
use crate::types::{PartType, TypeDef, TypeId};
use crate::used::{Use, UseDef, UseId};
use crate::view::Home;
pub(crate) use across::all as bring_lines;

use change::change_for;
use index::Index;
pub(crate) use own::recall;
pub(crate) use recut::Looks;
pub use recut::{Followed, Follower, Views, follower, recut, stale};

/// Steps kept for undo.
const HISTORY_LIMIT: usize = 200;

/// The most text a note holds, in bytes.
pub(crate) const MAX_NOTE: usize = 4000;

/// Supplied by the caller for each commit, undo or redo: a random nonce and the clock.
#[derive(Clone, Copy, Debug)]
pub struct Stamp {
    pub nonce: u32,
    pub at_ms: u64,
}

/// One change a person (or the agent, through the same path) makes.
#[derive(Clone, Debug, PartialEq)]
pub enum Edit {
    AddSheet {
        id: SheetId,
        name: String,
        kind: SheetKind,
        anchor: Anchor,
    },
    /// A sheet that an engine fills from the solids, cut along a plane and looked at there.
    AddView {
        id: SheetId,
        name: String,
        frame: crate::frame::Frame,
        shows: crate::section::Shows,
    },
    /// The view is one that every project has: it goes with the solids, seen from that side ([`crate::section::standing`]).
    StandView {
        sheet: SheetId,
        side: crate::section::Side,
    },
    /// What a view of the solids draws beside its cut: what lies beyond it, and the lines hidden there.
    SetShows {
        sheet: SheetId,
        beyond: bool,
        hidden: bool,
    },
    /// The layers that are hidden in this drawing alone.
    HideLayers {
        sheet: SheetId,
        without: Vec<LayerId>,
    },
    /// The same where layers are set alone or come back, with what it hid before ([`crate::off`]).
    SetAside {
        sheet: SheetId,
        without: Vec<LayerId>,
        was: Vec<Hid>,
    },
    /// The solids that a drawing of one's own hides or locks for itself, all of them.
    MarkSolids {
        sheet: SheetId,
        marks: Vec<Marked>,
    },
    RenameSheet {
        sheet: SheetId,
        name: String,
    },
    /// The folder of the lists that a sheet lies in, or none.
    FileSheet {
        sheet: SheetId,
        folder: Option<String>,
    },
    /// Keep (or clear) how the sheet is framed on screen.
    SetHome {
        sheet: SheetId,
        home: Option<Home>,
    },
    DeleteSheet {
        sheet: SheetId,
    },
    /// The sheet is a drawing no more: it holds what solids are made from, on its plane ([`crate::gone::drawing`]).
    KeepOutlines {
        sheet: SheetId,
    },
    /// The drawing stands on another plane of the model; what is on it stays as it is.
    PlaceSheet {
        sheet: SheetId,
        frame: crate::frame::Frame,
    },
    /// Show or hide a sheet; lock or unlock its items; how opaque it shows.
    SheetState {
        sheet: SheetId,
        hidden: bool,
        locked: bool,
        opacity: f64,
    },
    /// Put a sheet directly above `above` in the stack, or at the bottom.
    MoveSheet {
        sheet: SheetId,
        above: Option<SheetId>,
    },
    /// Make the sheet paper or a trace, of that kind's default stock; all else of it stays.
    TurnSheet {
        sheet: SheetId,
        kind: SheetKind,
    },
    /// The sheet's paper (`None`: its kind's default), a trace sheet's opacity, the edge and the extent.
    StyleSheet {
        sheet: SheetId,
        paper: Option<Stock>,
        veil: f64,
        edge: Edge,
        rect: Option<Rect>,
    },
    /// A page's scale, N in 1:N, or `None` for not to scale. Only a page has a scale of its own.
    ScaleSheet {
        sheet: SheetId,
        scale: Option<f64>,
    },
    /// The words of a sheet's title block, or `None` for a sheet without one.
    TitleSheet {
        sheet: SheetId,
        title: Option<Title>,
    },
    /// A block's named values and types, or `None` for a plain block. Each type and each end of a range is drawn first, and
    /// a copy's type is not taken away.
    SetFamily {
        sheet: SheetId,
        family: Option<Family>,
    },
    /// The type a copy is of its block, and the values it has of its own.
    FitView {
        sheet: SheetId,
        id: ItemId,
        fit: Fit,
    },
    /// A new stroke, line, fill or note, painted above everything on the sheet. On a layer, it keeps as its own what
    /// its pen has other than the layer's look.
    Add {
        sheet: SheetId,
        id: ItemId,
        pen: Pen,
        layer: Option<LayerId>,
        body: Body,
    },
    Delete {
        sheet: SheetId,
        id: ItemId,
    },
    /// Set the item's placement (a lasso move or scale composes onto the current one with [`Place::after`]).
    Place {
        sheet: SheetId,
        id: ItemId,
        place: Place,
    },
    /// Lay a drafted path on other exact coordinates, which now hold where it is: its place goes back to identity
    /// (decision D6). The caller keeps span order when the span count stays the same; else every span is new.
    Reshape {
        sheet: SheetId,
        id: ItemId,
        path: ludwig_plane::path::Path,
    },
    /// Replace a path after a topology edit. Spans are given by their index in the old path and keep their orientation.
    RebuildPath {
        sheet: SheetId,
        id: ItemId,
        path: ludwig_plane::path::Path,
        /// The old span each new one continues, and with it its name; `None` for a new one.
        kept: Vec<Option<usize>>,
        /// Where stretches of the old spans went on: in other paths of the sheet, such as one this batch adds for a split, or
        /// in new spans of this one.
        moved: Vec<Went>,
    },
    /// Draw the item with another pen.
    Restyle {
        sheet: SheetId,
        id: ItemId,
        pen: Pen,
    },
    /// Paint above everything else on the sheet.
    Raise {
        sheet: SheetId,
        id: ItemId,
    },
    /// Paint below everything else on the sheet.
    Lower {
        sheet: SheetId,
        id: ItemId,
    },
    /// Fill a hatch with another pattern or section.
    Refill {
        sheet: SheetId,
        id: ItemId,
        fill: Fill,
    },
    /// Another outline and fill for a hatch: a paper after a cut.
    Recut {
        sheet: SheetId,
        id: ItemId,
        hatch: Hatch,
    },
    /// Paint right above another item of the sheet.
    Above {
        sheet: SheetId,
        id: ItemId,
        of: ItemId,
    },
    /// Change a note's text and the box it takes, or a dimension's number (`extent` is a note's alone).
    Retext {
        sheet: SheetId,
        id: ItemId,
        text: String,
        extent: Vec2,
    },
    /// Hide or lock a thing by itself, or show and free it ([`crate::off`]).
    MarkItem {
        sheet: SheetId,
        id: ItemId,
        mark: Mark,
    },
    /// The same of a part at some of its places.
    MarkPart {
        id: PartId,
        marks: Vec<(PlaceId, Mark)>,
    },
    /// A new part, made from closed paths of a figure.
    AddPart {
        id: PartId,
        def: Definition,
    },
    /// Make the part of something else, or stand it elsewhere.
    SetPart {
        id: PartId,
        def: Definition,
    },
    DeletePart {
        id: PartId,
    },
    AddLayer {
        id: LayerId,
        def: LayerDef,
    },
    /// Give a layer another name, kind or look; show or hide it; lock or unlock its items.
    SetLayer {
        id: LayerId,
        def: LayerDef,
    },
    /// Its items stay as they look and lie on none.
    DeleteLayer {
        id: LayerId,
    },
    AddPrint {
        id: PrintId,
        def: PrintDef,
    },
    /// Give a print look another name or base, or other lines.
    SetPrint {
        id: PrintId,
        def: PrintDef,
    },
    /// Refused while a page prints in it.
    DeletePrint {
        id: PrintId,
    },
    /// Keep a view of the solids, by a name no other has.
    AddEye {
        id: EyeId,
        def: EyeDef,
    },
    /// Give a kept view another name, or look from elsewhere.
    SetEye {
        id: EyeId,
        def: EyeDef,
    },
    DeleteEye {
        id: EyeId,
    },
    /// Put a kept view right after another in their list, or first.
    MoveEye {
        id: EyeId,
        after: Option<EyeId>,
    },
    /// Keep a type for the next solid made with it.
    AddType {
        id: TypeId,
        def: TypeDef,
    },
    SetType {
        id: TypeId,
        def: TypeDef,
    },
    /// Name a material for parts to be made of, by a name no other has.
    AddMaterial {
        id: MatterId,
        def: MatterDef,
    },
    /// Changes every part that is made of it.
    SetMaterial {
        id: MatterId,
        def: MatterDef,
    },
    /// Refused while a part is made of it.
    DeleteMaterial {
        id: MatterId,
    },
    /// Name a height, by a name no other has.
    AddLevel {
        id: LevelId,
        def: LevelDef,
    },
    SetLevel {
        id: LevelId,
        def: LevelDef,
    },
    /// Parts it was said of stand on what their foot tells again.
    DeleteLevel {
        id: LevelId,
    },
    /// Keep a line type, by a name and of pieces that no other has.
    AddLineType {
        id: LineTypeId,
        def: LineTypeDef,
    },
    /// The lines that are drawn with it stay as they are.
    SetLineType {
        id: LineTypeId,
        def: LineTypeDef,
    },
    DeleteLineType {
        id: LineTypeId,
    },
    /// Lay a grid of the building, by a name no other has.
    AddGrid {
        id: GridId,
        def: GridDef,
    },
    SetGrid {
        id: GridId,
        def: GridDef,
    },
    DeleteGrid {
        id: GridId,
    },
    /// Keep steps to run again, by a name no other recipe has.
    AddRecipe {
        id: RecipeId,
        def: RecipeDef,
    },
    SetRecipe {
        id: RecipeId,
        def: RecipeDef,
    },
    DeleteRecipe {
        id: RecipeId,
    },
    /// Remember what a run of a recipe made.
    AddUse {
        id: UseId,
        def: UseDef,
    },
    /// It was run anew, at other values.
    SetUse {
        id: UseId,
        def: UseDef,
    },
    /// What it made stays, and is a recipe's no more.
    DeleteUse {
        id: UseId,
    },
    /// The look a sheet of paper prints in; `None` is as drawn.
    PrintIn {
        sheet: SheetId,
        print: Option<PrintId>,
    },
    /// How strong what lies below a sketch shows where the sketch lies, 0 to 1.
    Below {
        sheet: SheetId,
        below: f64,
    },
    /// Where the light on a sheet comes from: [turn, height] in degrees.
    Sun {
        sheet: SheetId,
        sun: [f64; 2],
    },
    /// The files and links that hang on a sketch, all of them.
    Hang {
        sheet: SheetId,
        hung: Vec<Hung>,
    },
    /// Whether a sheet of paper has a legend of what its look prints otherwise.
    LegendSheet {
        sheet: SheetId,
        legend: bool,
    },
    /// List the parts a question finds on a sheet of paper, with the list's top left corner at a point; `None` takes that
    /// list off. A sheet lists the same parts once, so the same again moves it.
    ListParts {
        sheet: SheetId,
        of: crate::facts::Question,
        at: Option<crate::Point2>,
    },
    /// Put an item on a layer, or on none, where it keeps the look it had. `own` is what it does not take from the layer.
    Lay {
        sheet: SheetId,
        id: ItemId,
        layer: Option<LayerId>,
        own: Own,
    },
    /// Put an item in a group, or in none.
    Tie {
        sheet: SheetId,
        id: ItemId,
        group: Option<GroupId>,
    },
    /// Lay an item so high over the zero of its drawing, mm, towards who looks at it; or on the drawing's own plane.
    Lift {
        sheet: SheetId,
        id: ItemId,
        high: Option<f64>,
    },
    /// The layers a placed view leaves out.
    LeaveOut {
        sheet: SheetId,
        id: ItemId,
        without: Vec<LayerId>,
    },
    /// The part of its figure a placed view shows, in model mm; `None` shows all of it. What it shows stays where it lies.
    ShowWithin {
        sheet: SheetId,
        id: ItemId,
        within: Option<Rect>,
    },
    /// Whether a placed view writes its name and its scale under what it shows.
    TitleView {
        sheet: SheetId,
        id: ItemId,
        titled: bool,
    },
    /// Turn what a hand drew over, as a mirror does, and lay it at `place` ([`Body::turned_over`]).
    TurnOver {
        sheet: SheetId,
        id: ItemId,
        place: Place,
    },
    /// How large a placed view or a copy shows its figure, whether a copy is mirrored, and where it lies then.
    Resize {
        sheet: SheetId,
        id: ItemId,
        scale: f64,
        mirrored: bool,
        place: Place,
    },
}

/// A whole versioned thing: a sheet head, an item on a sheet, a part, a layer, a print look or a kept view.
#[derive(Clone, Debug, PartialEq)]
enum State {
    Head(SheetHead),
    Item(SheetId, Item),
    Part(Part),
    Layer(Layer),
    Print(Print),
    Eye(Eye),
    Type(PartType),
    Matter(Matter),
    Level(Level),
    LineType(LineType),
    Grid(Grid),
    Recipe(Recipe),
    Use(Use),
}

/// The longest name, in characters: one of thousands of letters fills every list it stands in (2.66).
pub const LONGEST: usize = 200;

impl Change {
    /// A new name is no longer than that. One that was there before stays, so an older file with one opens and can be worked on.
    fn named(self) -> Result<Self, EditError> {
        let long = self.after.name().is_some_and(|name| name.chars().nth(LONGEST).is_some());
        if long && self.before.as_ref().and_then(State::name) != self.after.name() {
            return Err(EditError::Invalid("a name has at most 200 characters"));
        }
        Ok(self)
    }
}

impl State {
    fn name(&self) -> Option<&str> {
        Some(match self {
            State::Head(h) => &h.name,
            State::Part(p) => &p.def.name,
            State::Layer(l) => &l.def.name,
            State::Print(p) => &p.def.name,
            State::Eye(e) => &e.def.name,
            State::Type(t) => &t.def.name,
            State::Matter(m) => &m.def.name,
            State::Level(l) => &l.def.name,
            State::LineType(l) => &l.def.name,
            State::Grid(g) => &g.def.name,
            State::Recipe(r) => &r.def.name,
            State::Item(..) | State::Use(_) => return None,
        })
    }

    fn meta(&self) -> &Meta {
        match self {
            State::Head(h) => &h.meta,
            State::Item(_, i) => &i.meta,
            State::Part(p) => &p.meta,
            State::Layer(l) => &l.meta,
            State::Print(p) => &p.meta,
            State::Eye(e) => &e.meta,
            State::Type(t) => &t.meta,
            State::Matter(m) => &m.meta,
            State::Level(l) => &l.meta,
            State::LineType(l) => &l.meta,
            State::Grid(g) => &g.meta,
            State::Recipe(r) => &r.meta,
            State::Use(u) => &u.meta,
        }
    }
    fn meta_mut(&mut self) -> &mut Meta {
        match self {
            State::Head(h) => &mut h.meta,
            State::Item(_, i) => &mut i.meta,
            State::Part(p) => &mut p.meta,
            State::Layer(l) => &mut l.meta,
            State::Print(p) => &mut p.meta,
            State::Eye(e) => &mut e.meta,
            State::Type(t) => &mut t.meta,
            State::Matter(m) => &mut m.meta,
            State::Level(l) => &mut l.meta,
            State::LineType(l) => &mut l.meta,
            State::Grid(g) => &mut g.meta,
            State::Recipe(r) => &mut r.meta,
            State::Use(u) => &mut u.meta,
        }
    }
}

#[derive(Clone, Debug)]
struct Change {
    before: Option<State>,
    after: State,
}

/// Local undo and redo stacks, one step per commit.
#[derive(Clone, Debug, Default)]
pub struct History {
    undo: Vec<Vec<Change>>,
    redo: Vec<Vec<Change>>,
}

impl History {
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    /// How many steps can be undone.
    pub fn depth(&self) -> usize {
        self.undo.len()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    /// Makes the last two steps one, for a value that is turned: one undo takes it back to where it began.
    pub fn join(&mut self) {
        if self.undo.len() > 1
            && let Some(last) = self.undo.pop()
            && let Some(step) = self.undo.last_mut()
        {
            step.extend(last);
        }
    }
    /// The items the last step changed after its `edits`, which [`commit`] records one change each: what followed
    /// them, such as a dimension kept on a curve that moved.
    pub fn followed(&self, edits: usize) -> impl Iterator<Item = (&SheetId, &Item)> {
        let after = self.undo.last().map_or(&[][..], |step| step.get(edits..).unwrap_or_default());
        after.iter().filter_map(|c| match &c.after {
            State::Item(sheet, item) => Some((sheet, item)),
            _ => None,
        })
    }
}

fn find(book: &Book, index: &mut Index, like: &State) -> Option<State> {
    match like {
        State::Head(h) => book.sheet(&SheetId(h.meta.id.clone())).map(|s| State::Head(s.head.clone())),
        State::Item(sheet, i) => {
            let s = book.sheet(sheet)?;
            index.find(s, &i.meta.id).map(|at| State::Item(sheet.clone(), s.items[at].clone()))
        }
        State::Part(p) => book.part(&p.id()).map(|p| State::Part(p.clone())),
        State::Layer(l) => book.layer(&l.id()).map(|l| State::Layer(l.clone())),
        State::Print(p) => book.print(&p.id()).map(|p| State::Print(p.clone())),
        State::Eye(e) => book.eye(&e.id()).map(|e| State::Eye(e.clone())),
        State::Type(t) => book.part_type(&t.id()).cloned().map(State::Type),
        State::Matter(m) => book.matter(&m.id()).cloned().map(State::Matter),
        State::Level(l) => book.level(&l.id()).map(|l| State::Level(l.clone())),
        State::LineType(l) => book.line_type(&l.id()).map(|l| State::LineType(l.clone())),
        State::Grid(g) => book.grid(&g.id()).map(|g| State::Grid(g.clone())),
        State::Recipe(r) => book.recipe(&r.id()).cloned().map(State::Recipe),
        State::Use(u) => book.used(&u.id()).cloned().map(State::Use),
    }
}

/// Puts a thing in its place in the book, which stays in paint order: sorted again only when the thing's order changed.
/// A new item's order is the top one, so it goes last; the hatch of a cut alone goes under the rest.
fn put(book: &mut Book, index: &mut Index, state: State) {
    match state {
        State::Head(head) => {
            match book.sheet_mut(&SheetId(head.meta.id.clone())) {
                Some(s) if s.head.meta.order == head.meta.order => return s.head = head,
                Some(s) => s.head = head,
                None => book.sheets.push(Sheet { head, items: Vec::new() }),
            }
            book.sort();
        }
        State::Item(sheet, item) => {
            let s = book.sheet_mut(&sheet).expect("items are put only on existing sheets");
            let Some(at) = index.find(s, &item.meta.id) else {
                let top = s.items.last().is_none_or(|top| top.meta.order < item.meta.order);
                s.items.push(item);
                if !top {
                    s.sort();
                    index.forget();
                }
                return;
            };
            let same = s.items[at].meta.order == item.meta.order;
            s.items[at] = item;
            if !same {
                s.sort();
                index.forget();
            }
        }
        State::Part(part) => {
            match book.parts.iter_mut().find(|p| p.meta.id == part.meta.id) {
                Some(p) if p.meta.order == part.meta.order => return *p = part,
                Some(p) => *p = part,
                None => book.parts.push(part),
            }
            book.sort();
        }
        // A layer keeps its order, and a new one goes last.
        State::Layer(layer) => match book.layers.iter_mut().find(|l| l.meta.id == layer.meta.id) {
            Some(l) => *l = layer,
            None => book.layers.push(layer),
        },
        State::Print(print) => match book.prints.iter_mut().find(|p| p.meta.id == print.meta.id) {
            Some(p) => *p = print,
            None => book.prints.push(print),
        },
        State::Eye(eye) => {
            match book.eyes.iter_mut().find(|e| e.meta.id == eye.meta.id) {
                Some(e) if e.meta.order == eye.meta.order => return *e = eye,
                Some(e) => *e = eye,
                None => book.eyes.push(eye),
            }
            book.sort();
        }
        State::Type(new) => match book.part_types.iter_mut().find(|t| t.meta.id == new.meta.id) {
            Some(t) => *t = new,
            None => book.part_types.push(new),
        },
        State::Matter(matter) => match book.materials.iter_mut().find(|m| m.meta.id == matter.meta.id) {
            Some(m) => *m = matter,
            None => book.materials.push(matter),
        },
        State::Level(level) => match book.levels.iter_mut().find(|l| l.meta.id == level.meta.id) {
            Some(l) => *l = level,
            None => book.levels.push(level),
        },
        State::LineType(new) => match book.line_types.iter_mut().find(|l| l.meta.id == new.meta.id) {
            Some(l) => *l = new,
            None => book.line_types.push(new),
        },
        State::Grid(grid) => match book.grids.iter_mut().find(|g| g.meta.id == grid.meta.id) {
            Some(g) => *g = grid,
            None => book.grids.push(grid),
        },
        State::Recipe(recipe) => match book.recipes.iter_mut().find(|r| r.meta.id == recipe.meta.id) {
            Some(r) => *r = recipe,
            None => book.recipes.push(recipe),
        },
        State::Use(used) => match book.uses.iter_mut().find(|u| u.meta.id == used.meta.id) {
            Some(u) => *u = used,
            None => book.uses.push(used),
        },
    }
}

/// Takes a thing out again; only for rolling back a refused batch.
fn remove(book: &mut Book, state: &State) {
    match state {
        State::Head(h) => book.sheets.retain(|s| s.head.meta.id != h.meta.id),
        State::Item(sheet, item) => {
            if let Some(s) = book.sheet_mut(sheet) {
                let top = s.items.pop();
                debug_assert!(top.is_some_and(|top| top.meta.id == item.meta.id));
            }
        }
        State::Part(part) => book.parts.retain(|p| p.meta.id != part.meta.id),
        State::Layer(layer) => book.layers.retain(|l| l.meta.id != layer.meta.id),
        State::Print(print) => book.prints.retain(|p| p.meta.id != print.meta.id),
        State::Eye(eye) => book.eyes.retain(|e| e.meta.id != eye.meta.id),
        State::Type(old) => book.part_types.retain(|t| t.meta.id != old.meta.id),
        State::Matter(matter) => book.materials.retain(|m| m.meta.id != matter.meta.id),
        State::Level(level) => book.levels.retain(|l| l.meta.id != level.meta.id),
        State::LineType(old) => book.line_types.retain(|l| l.meta.id != old.meta.id),
        State::Grid(grid) => book.grids.retain(|g| g.meta.id != grid.meta.id),
        State::Recipe(recipe) => book.recipes.retain(|r| r.meta.id != recipe.meta.id),
        State::Use(used) => book.uses.retain(|u| u.meta.id != used.meta.id),
    }
}

fn fresh(id: &str, order: OrderKey, stamp: Stamp) -> Meta {
    Meta { id: id.to_owned(), version: 1, nonce: stamp.nonce, deleted: false, order, at_ms: stamp.at_ms }
}

fn bump(meta: &mut Meta, stamp: Stamp) {
    meta.version += 1;
    meta.nonce = stamp.nonce;
    meta.at_ms = stamp.at_ms;
}

/// A stretch of an old span that is now a curve of its own, so what was kept on the span is found there.
#[derive(Clone, Debug, PartialEq)]
pub struct Went {
    /// The old span, by its index.
    pub span: usize,
    pub to: CurveRef,
    /// The old span's parameters where the new curve starts and ends: the other way round when it runs back, and beyond 0
    /// or 1 when the new curve reaches further.
    pub from: f64,
    pub till: f64,
}

impl Went {
    /// The whole span, run as before.
    pub fn whole(span: usize, to: CurveRef) -> Self {
        Self { span, to, from: 0.0, till: 1.0 }
    }

    /// The new curve's parameter where the old one had `t`; `None` when that lies in no part of it.
    fn at(&self, t: f64) -> Option<f64> {
        const NEAR: f64 = 1e-12;
        let u = (t - self.from) / (self.till - self.from);
        match u {
            _ if u.abs() <= NEAR => Some(0.0),
            _ if (u - 1.0).abs() <= NEAR => Some(1.0),
            _ => (u > 0.0 && u < 1.0).then_some(u),
        }
    }
}

/// Applies a batch as one undo step; on any refusal nothing changes.
pub fn commit(book: &mut Book, history: &mut History, edits: Vec<Edit>, stamp: Stamp) -> Result<(), EditError> {
    let mut done: Vec<Change> = Vec::new();
    let mut handed = Vec::new();
    let mut index = Index::default();
    for mut edit in edits {
        let apart = heads::set_apart_by(book, &edit, stamp);
        apart.iter().for_each(|c| put(book, &mut index, c.after.clone()));
        done.extend(apart);
        if let Edit::RebuildPath { moved, .. } = &mut edit {
            handed.push((done.len(), std::mem::take(moved)));
        }
        match change_for(book, &mut index, edit, stamp).and_then(Change::named).and_then(|c| recut::hold(book, c)) {
            Ok(c) => {
                put(book, &mut index, c.after.clone());
                done.push(c);
            }
            Err(e) => {
                // What it changed goes back first, so what it made lies on top again, the last one highest.
                for before in done.iter().rev().filter_map(|c| c.before.as_ref()) {
                    put(book, &mut index, before.clone());
                }
                for made in done.iter().rev().filter(|c| c.before.is_none()) {
                    remove(book, &made.after);
                }
                return Err(e);
            }
        }
    }
    follow_up(book, &mut done, &handed, stamp);
    if !done.is_empty() {
        history.undo.push(done);
        if history.undo.len() > HISTORY_LIMIT {
            history.undo.remove(0);
        }
        history.redo.clear();
    }
    Ok(())
}

/// Brings up what follows from `done`: the lines that stand for it in other views, which no step keeps, then the dimensions on all of these.
fn follow_up(book: &mut Book, done: &mut Vec<Change>, handed: &[(usize, Vec<Went>)], stamp: Stamp) {
    let own = done.len();
    done.extend(across::follow(book, done));
    let after = follow::follow(book, done, handed, stamp);
    done.truncate(own);
    let mut index = Index::default();
    for c in after {
        put(book, &mut index, c.after.clone());
        done.push(c);
    }
}

/// Writes each change's earlier state back as a new version; returns the step for the opposite stack.
fn rewind(book: &mut Book, step: Vec<Change>, stamp: Stamp) -> Vec<Change> {
    let (mut back, mut index) = (Vec::new(), Index::default());
    for c in step.into_iter().rev() {
        let Some(current) = find(book, &mut index, &c.after) else { continue };
        let mut target = match c.before {
            Some(b) => b,
            None => {
                let mut gone = c.after;
                gone.meta_mut().deleted = true;
                gone
            }
        };
        let version = current.meta().version;
        let m = target.meta_mut();
        m.version = version;
        bump(m, stamp);
        put(book, &mut index, target.clone());
        back.push(Change { before: Some(current), after: target });
    }
    across::follow(book, &back);
    back
}

/// Undoes the last local step. Returns false when there is nothing to undo.
pub fn undo(book: &mut Book, history: &mut History, stamp: Stamp) -> bool {
    let Some(step) = history.undo.pop() else { return false };
    let back = rewind(book, step, stamp);
    history.redo.push(back);
    true
}

/// Takes back the last local step as if it had never been: there is nothing to redo. Returns false when there is none.
pub fn unmake(book: &mut Book, history: &mut History, stamp: Stamp) -> bool {
    let undone = undo(book, history, stamp);
    if undone {
        history.redo.pop();
    }
    undone
}

/// Redoes the last undone step. Returns false when there is nothing to redo.
pub fn redo(book: &mut Book, history: &mut History, stamp: Stamp) -> bool {
    let Some(step) = history.redo.pop() else { return false };
    let back = rewind(book, step, stamp);
    history.undo.push(back);
    true
}

/// Takes back every step from the one at `depth` on, as one step more: undone, they are all there again.
pub fn back(book: &mut Book, history: &mut History, depth: usize, stamp: Stamp) {
    let steps = history.undo.get(depth..).unwrap_or_default().to_vec();
    let back: Vec<Change> = steps.into_iter().rev().flat_map(|step| rewind(book, step, stamp)).collect();
    if !back.is_empty() {
        history.undo.push(back);
        history.redo.clear();
    }
}

/// Which of two states of the same thing a merge keeps: by [`Meta::wins_over`], then (equal version and nonce,
/// different content) the smaller JSON, so every peer chooses the same.
fn remote_wins<T: ToJson + PartialEq>(local: &T, lm: &Meta, remote: &T, rm: &Meta) -> bool {
    match rm.wins_over(lm) {
        Some(w) => w,
        None if local == remote => false,
        None => json::to_string(remote) < json::to_string(local),
    }
}

/// Joins one list of a peer's into ours; how many of its things were taken.
fn join<'a, T: ToJson + PartialEq + Clone + 'a>(
    local: &mut Vec<T>,
    remote: impl IntoIterator<Item = &'a T>,
    meta: fn(&T) -> &Meta,
) -> usize {
    let mut taken = 0;
    for theirs in remote {
        match local.iter_mut().find(|t| meta(t).id == meta(theirs).id) {
            Some(ours) if !remote_wins(ours, meta(ours), theirs, meta(theirs)) => continue,
            Some(ours) => *ours = theirs.clone(),
            None => local.push(theirs.clone()),
        }
        taken += 1;
    }
    taken
}

/// Joins a peer's copy into `local`, thing by thing. Commutative, associative and idempotent over the book's
/// contents. Returns how many sheet heads, items, parts, layers, print looks and kept views were taken from `remote`.
pub fn merge(local: &mut Book, remote: &Book) -> usize {
    let mut taken = 0;
    for rs in &remote.sheets {
        let Some(ls) = local.sheet_mut(&rs.id()) else {
            let items: Vec<Item> = crate::across::saved(rs).cloned().collect();
            taken += 1 + items.len();
            local.sheets.push(Sheet { head: rs.head.clone(), items });
            continue;
        };
        if remote_wins(&ls.head, &ls.head.meta, &rs.head, &rs.head.meta) {
            ls.head = rs.head.clone();
            taken += 1;
        }
        taken += join(&mut ls.items, crate::across::saved(rs), |i| &i.meta);
    }
    taken += join(&mut local.parts, &remote.parts, |p| &p.meta);
    taken += join(&mut local.layers, &remote.layers, |l| &l.meta);
    taken += join(&mut local.prints, &remote.prints, |p| &p.meta);
    taken += join(&mut local.eyes, &remote.eyes, |e| &e.meta);
    taken += join(&mut local.part_types, &remote.part_types, |t| &t.meta);
    taken += join(&mut local.materials, &remote.materials, |m| &m.meta);
    taken += join(&mut local.levels, &remote.levels, |l| &l.meta);
    taken += join(&mut local.line_types, &remote.line_types, |l| &l.meta);
    taken += join(&mut local.grids, &remote.grids, |g| &g.meta);
    taken += join(&mut local.recipes, &remote.recipes, |r| &r.meta);
    taken += join(&mut local.uses, &remote.uses, |u| &u.meta);
    local.sort();
    across::all(local);
    taken
}
