//! The chrome: what the client's buttons and bars show, as one view of the pad written as JSON.

use super::agent::{AiView, Said};
use super::ask::AskView;
use super::assist::AssistView;
use super::choose::ChooseView;
use super::dropper::Of;
use super::fitting::FitsView;
use super::gather::Solid;
use super::line::LineView;
use super::made_by::MadeBy;
use super::materials::MaterialsView;
use super::mode::{ModeView, Offer, OwnView};
use super::paper::{cut_of, size_name};
use super::points::PointsView;
use super::reads::ReadView;
use super::sketch::{Behind, Under};
use super::zooming::WAYS;
use super::{LayersView, Pad, Prefs, PrintsView};
use crate::taps::LiftOn;
use crate::tool::catalogue::{Control, Entry};
use ludwig_book::collage::Craft;
use ludwig_book::dash;
use ludwig_book::facts::Question;
use ludwig_book::family::{Fit, Told};
use ludwig_book::ground;
use ludwig_book::hung::Hung;
use ludwig_book::json::{Out, ToJson};
use ludwig_book::light::Glow;
use ludwig_book::line_type::LineType;
use ludwig_book::list;
use ludwig_book::media;
use ludwig_book::model::{Anchor, Body, Book, Edge, ItemId, Sheet, SheetKind, Sticky, USUAL_SUN};
use ludwig_book::paint::{self, PALETTE, Part, Rgba};
use ludwig_book::paper::{FORMATS, Stock};
use ludwig_book::pen::{Colour, Size};
use ludwig_book::placed::{Seen, eye_under, is_block, is_figure, is_outlines, listed, seen_as};
use ludwig_book::recipe::{Input, Recipe, RecipeDef};
use ludwig_book::scale::{Bar, STOPS};
use ludwig_book::section::{self, Side};
use ludwig_book::title::{self, Title};
use ludwig_book::views::{VIEWS, View};
use ludwig_book::{Point2, Vec2};

use super::display::Stored;
use crate::tool::talk::Talk;
use crate::tool::{Seeks, Status, Style};
use ludwig_ops::modes::Mode;
use ludwig_ops::{CommandSpec, Display, Key, REST};

#[derive(Clone, Debug, PartialEq)]
pub struct EntryView {
    pub id: &'static str,
    pub name: &'static str,
    /// What starts it now: its key, or its short name while the command line is open. Empty where there is none.
    pub by: String,
    /// The first letter of that short name starts it alone while the line is closed.
    pub alone: bool,
}

/// A key that runs a command: its chord (`ludwig_ops::Key::chord`), whether it acts only over the canvas.
#[derive(Clone, Debug, PartialEq)]
pub struct KeyView {
    pub chord: String,
    pub id: &'static str,
    pub canvas: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GroupView {
    /// The group's id in the mode (`ludwig_ops::modes`), which also names its wash.
    pub id: &'static str,
    pub name: &'static str,
    /// The entry the group button shows and picks.
    pub last: &'static str,
    /// Whether the group's key shows pressed: what has the turn is one of its entries. Resting in select, the key
    /// that shows another of its tools is not pressed.
    pub on: bool,
    /// Whether one of its entries has been picked: until then the key shows the group's own icon, where it has one.
    pub used: bool,
    pub entries: Vec<EntryView>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SheetView {
    pub id: String,
    pub name: String,
    pub kind: SheetKind,
    pub paper: Stock,
    pub veil: f64,
    pub edge: Edge,
    /// A paper size's name, `"endless"` or `"custom"`.
    pub format: &'static str,
    pub landscape: bool,
    /// Whether the sheet is a page, with a scale of its own; the scale, N in 1:N, if it is to scale.
    pub page: bool,
    pub scale: Option<f64>,
    /// Whether a view can show the sheet: a drawing on a plane, in model mm.
    pub figure: bool,
    /// Where such a drawing has the cross at 0,0,0, and its two axes: which of x, y and the upright, and which way ([`ludwig_book::frame::Frame::zero`]).
    pub zero: Option<(Point2, [(usize, Vec2); 2])>,
    /// What it is a view of the building as; none for a block or a trace.
    pub seen: Option<Seen>,
    /// What of the solids it shows, when an engine draws it from them.
    pub shows: Option<Switches>,
    /// The side it is seen from, if it is one of the views that every project has.
    pub stands: Option<Side>,
    /// Whether that drawing is a block, made to be placed as copies.
    pub block: bool,
    /// Whether it is no drawing, but holds the outlines of solids.
    pub outlines: bool,
    /// The view of the model it lies over, for the page to paint under it.
    pub under: Option<Under>,
    /// The layer of the picture kept behind it, if it is a sketch that has one.
    pub behind: Option<Behind>,
    /// The folder it lies in.
    pub folder: Option<String>,
    pub hidden: bool,
    pub locked: bool,
    /// How opaque the sheet's ground shows ([`ludwig_book::model::MIN_OPACITY`] to 1).
    pub opacity: f64,
    /// How strong what lies below it shows, if it is a sketch, 0 to 1.
    pub below: f64,
    /// Where its light comes from: [turn, height] in degrees.
    pub sun: [f64; 2],
    /// What was typed for its title block, and that with what it takes from another sheet; none without one.
    pub title: Option<[Title; 2]>,
    /// The id of the look it prints in; none as drawn.
    pub print: Option<String>,
    /// Whether it has a legend.
    pub legend: bool,
    /// The kinds of part a page can list, and whether it does; none without a part.
    pub lists: Vec<Listed>,
    /// The files and links that hang on it.
    pub hung: Vec<Hung>,
    /// A block's named values and types.
    pub family: Option<Told>,
}

/// A kind of part a page can list, or all of them.
#[derive(Clone, Debug, PartialEq)]
pub struct Listed {
    pub of: Question,
    pub name: String,
    pub on: bool,
}

impl ToJson for Listed {
    fn write(&self, out: &mut Out) {
        let mut o = out.obj();
        o.field("role", &self.of.role()).field_if(!self.of.plain(), "asks", &self.of);
        o.field("name", &self.name).field("on", &self.on);
    }
}

/// The copies that are selected, all of one block that has named values: the page gives them another type, or values.
#[derive(Clone, Debug, PartialEq)]
pub struct CopiesView {
    pub items: Vec<ItemId>,
    pub of: String,
    /// What the first of them has.
    pub fit: Fit,
}

impl SheetView {
    /// `kinds` is what a page can list of this book ([`list::kinds`]), the same for all of them.
    fn of(book: &Book, sheet: &Sheet, kinds: &[Question]) -> Self {
        let h = &sheet.head;
        let (page, scale) = match h.anchor {
            Anchor::Page { scale } => (true, scale),
            _ => (false, h.anchor.world_per_unit().filter(|_| eye_under(sheet).is_none())),
        };
        Self {
            id: h.meta.id.clone(),
            name: h.name.clone(),
            kind: h.kind,
            paper: h.stock(),
            veil: h.veil,
            edge: h.edge,
            format: size_name(h),
            landscape: cut_of(h).1,
            page,
            scale,
            figure: is_figure(sheet),
            zero: match &h.anchor {
                Anchor::View { frame, .. } if is_figure(sheet) => frame.zero(),
                _ => None,
            },
            seen: seen_as(sheet),
            shows: h.shows.map(|shows| Switches { beyond: section::cuts(h).map(|s| s.beyond), hidden: shows.hidden }),
            stands: h.stands,
            block: is_block(sheet),
            outlines: is_outlines(sheet),
            under: Under::of(sheet),
            behind: Behind::of(book, sheet),
            folder: h.folder.clone(),
            hidden: h.hidden,
            locked: h.locked,
            opacity: h.opacity,
            below: h.below,
            sun: h.sun,
            title: h.title.clone().zip(title::shown(book, sheet)).map(<[Title; 2]>::from),
            print: book.print_on(&sheet.id()).map(|p| p.id().0),
            legend: h.legend,
            lists: if page && h.rect.is_some() {
                let mut all = kinds.to_vec();
                all.extend(h.lists.iter().map(|l| l.of.clone()).filter(|of| !all.contains(of)).collect::<Vec<_>>());
                let on = |of: &Question| h.lists.iter().any(|l| l.of == *of);
                all.into_iter().map(|of| Listed { on: on(&of), name: list::heading(book, &of), of }).collect()
            } else {
                Vec::new()
            },
            hung: h.hung.clone(),
            family: Told::of(sheet),
        }
    }
}

/// A size wheel: the control it sets, the stops on it and where between them it stands (`Size::place`), the size a double tap
/// brings it back to, and what the size drawn now comes to, on the screen (px) and as it lands on the paper (mm; screen mm where
/// the sheet is no paper).
#[derive(Clone, Debug, PartialEq)]
pub struct WheelView {
    pub control: Control,
    pub stops: &'static [Size],
    pub at: f64,
    pub default: Size,
    pub px: f64,
    pub mm: f64,
    /// What each stop draws, screen px: the drum shows them as a wedge.
    pub widths: Vec<f64>,
    /// The size draws a line: its pattern in line widths (`dash::sample`), empty for solid. `None`: letters or a
    /// circle, shown as a spot.
    pub line: Option<Vec<f64>>,
}

/// A paper stock on offer.
#[derive(Clone, Debug, PartialEq)]
pub struct StockView {
    pub id: Stock,
    pub name: &'static str,
    pub tone: String,
    pub trace: bool,
    pub dark: bool,
}

/// Everything the client's chrome shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Chrome {
    pub tool: &'static str,
    /// The group of the mode that lists the tool in hand, if one does.
    pub group: Option<&'static str>,
    pub groups: Vec<GroupView>,
    /// The mode switch beside the mark: the program's modes that do something, none under two.
    pub modes: Vec<ModeView>,
    /// The modes a person made, after them on the switch.
    pub own_modes: Vec<OwnView>,
    /// The tools such a mode can have, while one is being made.
    pub offer: Vec<Offer>,
    pub style: Style,
    /// The style controls the active tool reads.
    pub controls: &'static [Control],
    /// The colour new marks take, as `"#rrggbb"`: the pen's own colour or its medium's.
    pub ink: String,
    /// That colour as it shows on the active sheet's paper (light on dark paper).
    pub ink_shown: String,
    /// The medium's own colour, as `"#rrggbb"`, whatever colour the pen has been given.
    pub own: String,
    /// Named colours for the pen, as `"#rrggbb"`.
    pub palette: Vec<Swatch>,
    /// Sticky-note papers, by name.
    pub papers: Vec<Paper<Sticky>>,
    /// The papers of a collage, by name.
    pub crafts: Vec<Paper<Craft>>,
    /// The colours of a light, by name.
    pub glows: Vec<Paper<Glow>>,
    /// What the active tool shows of its state: the selection, the candidate Tab is on, the note being typed.
    pub status: Status,
    /// What it wants next, and what can be set of it: the hint beside its key and the command line say it.
    pub talk: Talk,
    pub latched: bool,
    pub lift: LiftOn,
    /// The double tap's gap, ms.
    pub tap_gap_ms: f64,
    /// How the chrome is drawn: the keys' look and size, when they rest and wake, motion, contrast.
    pub display: Display,
    /// Full screen: the client takes the whole screen, its keys as they are.
    pub full: bool,
    /// Presenting: the client shows the sheet alone on the whole screen.
    pub presenting: bool,
    /// Zoom waits for a letter, or for a window drawn over a view: the page takes one over the solids.
    pub zooming: bool,
    /// What the next thing clicked sets of the pen.
    pub likes: Option<Of>,
    /// Whether 3D is the view in hand.
    pub in_space: bool,
    /// Whether a click in a 3D view is a place for the command in hand; else it picks a solid.
    pub aims: bool,
    /// What the next step looks for there.
    pub seeks: Seeks,
    /// Which geometric reference the next place needs.
    pub reference: Option<u32>,
    /// The command in hand has something begun, as a line its first point or Move what was selected: a touch of 3D leaves it in hand.
    pub begun: bool,
    /// Whether a click on the drawing selects, for the hand or for the command that waits: the page's pointer is an arrow.
    pub picks: bool,
    /// The solids picked in 3D, or those the command in hand works on: one that is done lets them go.
    pub solids: Vec<Solid>,
    /// The one that Tab took lies behind a face: it shows through what covers it.
    pub covered: bool,
    /// Whether two clicks beside the solids draw a window that picks: nothing is in hand, or what is asks for its solids.
    pub windows: bool,
    /// The entry whose key shows pressed: the tool in hand's, or the instrument's whose turn it is.
    pub current: &'static str,
    /// The entries whose instruments are out on the desk.
    pub desk: Vec<&'static str>,
    /// The keys of the commands the pad hosts. Enter and Escape are always finish and cancel.
    pub keys: Vec<KeyView>,
    pub can_undo: bool,
    pub can_redo: bool,
    pub sheet: String,
    pub sheets: Vec<SheetView>,
    /// The project's layers; none in Sketch.
    pub layers: Option<LayersView>,
    /// What the window lists in Ludwig's Sketch: the layers of the sketch in hand, or the project's where none is.
    pub in_sketch: Option<LayersView>,
    /// The project's own line types, in the order they were kept.
    pub line_types: Vec<LineTypeView>,
    /// The project's recipes, in the order they were kept.
    pub recipes: Vec<RecipeView>,
    /// How its pages print; none in Sketch.
    pub prints: Option<PrintsView>,
    /// The copies picked, where their block has named values.
    pub copies: Option<CopiesView>,
    pub made_by: Option<MadeBy>,
    /// The kept pictures the book names, by hash: the page saves their bytes with the book.
    pub pictures: Vec<String>,
    /// Screen zoom: px per sheet unit.
    pub px_per_unit: f64,
    /// Paper shown at this fraction of its size; 1 is actual size on a calibrated screen.
    pub zoom: f64,
    /// N in the 1:N shown, where the sheet is to scale.
    pub scale: Option<f64>,
    /// A round real length to draw as a scale bar, where the sheet is to scale.
    pub bar: Option<Bar>,
    /// The screen's px per mm (nominal until calibrated).
    pub px_per_mm: f64,
    /// The size wheel of the tool in hand, if it reads a size.
    pub wheel: Option<WheelView>,
    /// The values of a stroke that it reads, as they are now.
    pub values: Vec<ReadView>,
    /// Where the value keys were brought, screen px `[x, y]`: a secondary click or a two-finger tap (C7).
    pub values_at: Option<[f64; 2]>,
    /// Paper stocks, sizes and the standard scales on offer.
    pub stocks: Vec<StockView>,
    /// The views that nobody has to make.
    pub views: &'static [View],
    pub formats: Vec<&'static str>,
    pub stops: &'static [f64],
    /// What to keep for the next session.
    pub prefs: Prefs,
    /// Why the last change was refused. Its number grows with each refusal, so a client shows each one once.
    pub notice: Option<Notice>,
    /// The command line.
    pub line: LineView,
    /// What a program beside the hand proposed, the oldest first; none without one.
    pub agent: Vec<Said>,
    /// The window for it.
    pub ai: AiView,
    /// Whether the properties window is open.
    pub properties: bool,
    /// The window that chooses by what things are; `None` while it is shut.
    pub choose: Option<ChooseView>,
    /// The scenes, in order, for their window; `None` while it is shut.
    pub scenes: Option<super::scenes::ScenesView>,
    /// The window of the materials; `None` while it is shut.
    pub materials: Option<MaterialsView>,
    /// What helps the hand to be exact, and its window.
    pub assist: AssistView,
    /// Whether the view in hand, and the one thing that is picked, show points.
    pub points: PointsView,
    /// The solids that light up as the pointer is on what names them, in 3D.
    pub looked: Vec<Solid>,
    /// The keys that fit what is chosen, while they are out.
    pub fits: Option<FitsView>,
    /// The two keys by a press held on the centre mark, while they are out.
    pub ask: Option<AskView>,
}

/// A line type of the project: its name, and its pieces as a style takes them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineTypeView {
    pub name: String,
    pub dash: String,
}

impl LineTypeView {
    fn of(line_type: &LineType) -> Self {
        Self { name: line_type.def.name.clone(), dash: line_type.def.dash.said() }
    }
}

/// A recipe of the project: its sentence, and what each of its values is drawn at, with its least and its most.
#[derive(Clone, Debug, PartialEq)]
pub struct RecipeView {
    pub name: String,
    pub text: String,
    pub values: Vec<ValueView>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ValueView {
    pub name: String,
    pub drawn: f64,
    pub least: Option<f64>,
    pub most: Option<f64>,
}

impl RecipeView {
    fn of(recipe: &Recipe) -> Self {
        let value = |i: &Input| ValueView { name: i.name.clone(), drawn: i.drawn, least: i.least, most: i.most };
        let RecipeDef { name, text, varies, .. } = &recipe.def;
        Self { name: name.clone(), text: text.clone(), values: varies.iter().map(value).collect() }
    }
}

impl ToJson for RecipeView {
    fn write(&self, out: &mut Out) {
        out.obj().field("name", &self.name).field("text", &self.text).field("values", &self.values);
    }
}

impl ToJson for ValueView {
    fn write(&self, out: &mut Out) {
        let mut o = out.obj();
        o.field("name", &self.name).field("drawn", &self.drawn);
        o.field("least", &self.least).field("most", &self.most);
    }
}

impl ToJson for LineTypeView {
    fn write(&self, out: &mut Out) {
        out.obj().field("name", &self.name).field("dash", &self.dash);
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Paper<T> {
    pub id: T,
    pub colour: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Swatch {
    pub name: &'static str,
    pub colour: String,
}

/// A refused change, or what one did, numbered so that re-reading the chrome does not repeat it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub seq: u32,
    pub text: String,
    /// Nothing was done, and this is why.
    pub refused: bool,
}

impl ToJson for EntryView {
    fn write(&self, out: &mut Out) {
        out.obj()
            .field("id", &self.id)
            .field("name", &self.name)
            .field("by", &self.by)
            .field_if(self.alone, "alone", &true);
    }
}

impl ToJson for GroupView {
    fn write(&self, out: &mut Out) {
        out.obj()
            .field("id", &self.id)
            .field("name", &self.name)
            .field("last", &self.last)
            .field("on", &self.on)
            .field("used", &self.used)
            .field("entries", &self.entries);
    }
}

impl ToJson for SheetView {
    fn write(&self, out: &mut Out) {
        out.obj()
            .field("id", &self.id)
            .field("name", &self.name)
            .field("kind", &self.kind)
            .field("paper", &self.paper)
            .field("veil", &self.veil)
            .field("edge", &self.edge)
            .field("format", &self.format)
            .field("landscape", &self.landscape)
            .field("page", &self.page)
            .field("scale", &self.scale)
            .field("figure", &self.figure)
            .field("hidden", &self.hidden)
            .field("locked", &self.locked)
            .field("opacity", &self.opacity)
            .field_if(self.folder.is_some(), "folder", &self.folder)
            .field_if(self.below != 1.0, "below", &self.below)
            .field_if(self.sun != USUAL_SUN, "sun", &self.sun)
            .field("title", &self.title)
            .field("print", &self.print)
            .field_if(self.zero.is_some(), "zero", &self.zero.map(Zero))
            .field_if(self.legend, "legend", &self.legend)
            .field_if(!self.lists.is_empty(), "lists", &self.lists)
            .field_if(!self.hung.is_empty(), "hung", &self.hung)
            .field_if(self.seen.is_some(), "seen", &self.seen)
            .field_if(self.shows.is_some(), "shows", &self.shows)
            .field_if(self.stands.is_some(), "stands", &self.stands)
            .field_if(self.block, "block", &self.block)
            .field_if(self.outlines, "outlines", &self.outlines)
            .field_if(self.under.is_some(), "under", &self.under)
            .field_if(self.behind.is_some(), "behind", &self.behind)
            .field_if(self.family.is_some(), "family", &self.family);
    }
}

/// The cross at 0,0,0 of a drawing, for the page to paint.
struct Zero((Point2, [(usize, Vec2); 2]));

impl ToJson for Zero {
    fn write(&self, out: &mut Out) {
        let (at, axes) = &self.0;
        out.obj().field("at", at).field("axes", &axes.map(|(i, way)| Axis { name: ["X", "Y", "Z"][i], way }));
    }
}

struct Axis {
    name: &'static str,
    way: Vec2,
}

impl ToJson for Axis {
    fn write(&self, out: &mut Out) {
        out.obj().field("name", &self.name).field("way", &self.way);
    }
}

/// What can be switched in a view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Switches {
    /// Whether it shows what lies beyond its cut; none where it cuts nothing.
    pub beyond: Option<bool>,
    /// Whether it shows the lines hidden there.
    pub hidden: bool,
}

impl ToJson for Switches {
    fn write(&self, out: &mut Out) {
        out.obj().field_if(self.beyond.is_some(), "beyond", &self.beyond).field("hidden", &self.hidden);
    }
}

impl ToJson for CopiesView {
    fn write(&self, out: &mut Out) {
        let items: Vec<&String> = self.items.iter().map(|i| &i.0).collect();
        out.obj()
            .field("items", &items)
            .field("of", &self.of)
            .field("type", &self.fit.kind)
            .field("values", &self.fit.values);
    }
}

impl ToJson for StockView {
    fn write(&self, out: &mut Out) {
        out.obj()
            .field("id", &self.id)
            .field("name", &self.name)
            .field("tone", &self.tone)
            .field("trace", &self.trace)
            .field("dark", &self.dark);
    }
}

impl ToJson for Chrome {
    fn write(&self, out: &mut Out) {
        out.obj()
            .field("tool", &self.tool)
            .field("group", &self.group)
            .field("groups", &self.groups)
            .field("modes", &self.modes)
            .field_if(!self.own_modes.is_empty(), "own_modes", &self.own_modes)
            .field_if(!self.offer.is_empty(), "offer", &self.offer)
            .field("style", &self.style)
            .field("controls", &self.controls)
            .field("ink", &self.ink)
            .field("ink_shown", &self.ink_shown)
            .field("own", &self.own)
            .field("palette", &self.palette)
            .field("papers", &self.papers)
            .field("crafts", &self.crafts)
            .field("glows", &self.glows)
            .field("status", &self.status)
            .field("talk", &self.talk)
            .field("latched", &self.latched)
            .field("lift", &self.lift)
            .field("tap_gap_ms", &self.tap_gap_ms)
            .field("display", &Stored(self.display))
            .field("full", &self.full)
            .field("presenting", &self.presenting)
            .field_if(self.zooming, "zooming", &true)
            .field_if(self.likes.is_some(), "likes", &self.likes)
            .field_if(self.in_space, "in_space", &true)
            .field_if(self.aims, "aims", &true)
            .field_if(self.seeks != Seeks::Place, "seeks", &if self.seeks == Seeks::Line { "line" } else { "side" })
            .field_if(self.reference.is_some(), "reference", &self.reference)
            .field_if(self.begun, "begun", &true)
            .field_if(self.picks, "picks", &true)
            .field_if(!self.solids.is_empty(), "solids", &self.solids)
            .field_if(self.covered, "covered", &true)
            .field_if(self.windows, "windows", &true)
            .field("current", &self.current)
            .field("desk", &self.desk)
            .field("keys", &self.keys)
            .field("can_undo", &self.can_undo)
            .field("can_redo", &self.can_redo)
            .field("sheet", &self.sheet)
            .field("sheets", &self.sheets)
            .field_if(self.layers.is_some(), "layers", &self.layers)
            .field_if(self.in_sketch.is_some(), "in_sketch", &self.in_sketch)
            .field_if(!self.line_types.is_empty(), "line_types", &self.line_types)
            .field_if(!self.recipes.is_empty(), "recipes", &self.recipes)
            .field_if(self.prints.is_some(), "prints", &self.prints)
            .field_if(self.copies.is_some(), "copies", &self.copies)
            .field_if(self.made_by.is_some(), "made_by", &self.made_by)
            .field("pictures", &self.pictures)
            .field("px_per_unit", &self.px_per_unit)
            .field("zoom", &self.zoom)
            .field("scale", &self.scale)
            .field("bar", &self.bar)
            .field("px_per_mm", &self.px_per_mm)
            .field("wheel", &self.wheel)
            .field("values", &self.values)
            .field("values_at", &self.values_at)
            .field("stocks", &self.stocks)
            .field("views", &self.views)
            .field("formats", &self.formats)
            .field("stops", &self.stops)
            .field("prefs", &self.prefs)
            .field("notice", &self.notice)
            .field("line", &self.line)
            .field_if(!self.agent.is_empty(), "agent", &self.agent)
            .field("ai", &self.ai)
            .field("properties", &self.properties)
            .field_if(self.choose.is_some(), "choose", &self.choose)
            .field_if(self.scenes.is_some(), "scenes", &self.scenes)
            .field_if(self.materials.is_some(), "materials", &self.materials)
            .field("assist", &self.assist)
            .field("points", &self.points)
            .field_if(!self.looked.is_empty(), "looked", &self.looked)
            .field_if(self.fits.is_some(), "fits", &self.fits)
            .field_if(self.ask.is_some(), "ask", &self.ask);
    }
}

impl Pad {
    /// The copies picked, when they are all of one block that has named values.
    fn copies_view(&self) -> Option<CopiesView> {
        let (sheet, items) = (self.book.sheet(&self.sheet)?, self.laid());
        let mut views = items.iter().map(|id| match &sheet.item(id)?.body {
            Body::View(view) if view.copy => Some(view),
            _ => None,
        });
        let first = views.next()??;
        let block = self.book.sheet(&first.of).filter(|b| b.head.family.is_some())?;
        let same = views.all(|v| v.is_some_and(|v| v.of == first.of));
        same.then(|| CopiesView { of: block.head.meta.id.clone(), fit: first.fit.clone(), items: items.clone() })
    }

    /// The keys that act now, each once: what works on the line in hand first. Letters go to the command line while it is
    /// open. A mode of one's own may hold two commands of one letter; the first has it.
    pub(super) fn keys(&self) -> Vec<KeyView> {
        let (typing, lends) = (self.line_open(), self.line_lends());
        let mut keys: Vec<KeyView> = Vec::new();
        if self.zoom_waiting() && !typing {
            let letter = |name: &str| name.chars().take(1).collect();
            keys.extend(WAYS.iter().map(|(name, (c, _))| KeyView { chord: letter(name), id: c.id, canvas: true }));
        }
        for in_hand in [true, false] {
            for c in super::life::hosted(&self.catalogue).filter(|c| self.runs(c) && self.seen(c)) {
                let acts = |k: &&Key| {
                    k.in_hand == in_hand
                        && (!in_hand || self.owns(c))
                        && k.acts_in(self.mode)
                        && (!typing || k.primary || k.key.len() > 1)
                        && !(lends && !k.primary && Self::is_place(k.key))
                };
                for k in c.keys.iter().filter(acts) {
                    let chord = k.chord();
                    if keys.iter().all(|other| other.chord != chord) {
                        keys.push(KeyView { chord, id: c.id, canvas: k.canvas });
                    }
                }
            }
        }
        keys
    }

    /// What starts a command now, as the screen says it beside the name.
    pub(super) fn reach(&self, cmd: &CommandSpec, keys: &[KeyView]) -> (String, bool) {
        if self.line_open() {
            let first = |k: &Key| {
                let bare = !(k.shift || k.primary || k.in_hand) && k.acts_in(self.mode);
                bare && k.key.len() == 1
                    && cmd.alias.len() > 1
                    && cmd.alias.as_bytes()[0].eq_ignore_ascii_case(&k.key.as_bytes()[0])
            };
            return (cmd.alias.into(), cmd.keys.iter().any(first));
        }
        let acts = |k: &&Key| keys.iter().any(|v| v.id == cmd.id && v.chord == k.chord());
        (cmd.keys.iter().find(acts).map(Key::label).unwrap_or_default(), false)
    }
}

impl ToJson for WheelView {
    fn write(&self, out: &mut Out) {
        out.obj()
            .field("control", &self.control)
            .field("stops", &self.stops)
            .field("at", &self.at)
            .field("default", &self.default)
            .field("px", &self.px)
            .field("mm", &self.mm)
            .field("widths", &self.widths)
            .field("line", &self.line);
    }
}

impl Pad {
    fn wheel_view(&self) -> Option<WheelView> {
        let mut now = self.style();
        let (control, px) = self.entry.kind.sized(&now)?;
        let mm = self.on_paper(px);
        let at = now.size(control).place();
        let widths = self.widths(control, now);
        let line = self.entry.kind.sample_line();
        let line = line.map(|dashed| if dashed { dash::sample(now.pen.dash) } else { Vec::new() });
        Some(WheelView { control, stops: &Size::LADDER, at, default: Size::default(), px, mm, widths, line })
    }
}

impl ToJson for KeyView {
    fn write(&self, out: &mut Out) {
        out.obj().field("chord", &self.chord).field("id", &self.id).field("canvas", &self.canvas);
    }
}

impl<T: ToJson> ToJson for Paper<T> {
    fn write(&self, out: &mut Out) {
        out.obj().field("id", &self.id).field("colour", &self.colour);
    }
}

impl ToJson for Swatch {
    fn write(&self, out: &mut Out) {
        out.obj().field("name", &self.name).field("colour", &self.colour);
    }
}

impl ToJson for Notice {
    fn write(&self, out: &mut Out) {
        out.obj().field("seq", &self.seq).field("text", &self.text);
    }
}

impl Pad {
    /// The style controls the tool in hand reads; a selection brings opacity and colour, which restyle it, and a
    /// hatch its outline.
    pub(super) fn controls(&self) -> &'static [Control] {
        match self.entry.kind.controls() {
            [] if let Some((on, first)) = self.tool.held(&self.sheet) => {
                let item = self.book.sheet(&on).and_then(|s| s.item(&first));
                let hatch = item.is_some_and(|i| matches!(i.body, Body::Hatch(_)));
                if hatch {
                    &[Control::Opacity, Control::Colour, Control::Outline]
                } else {
                    &[Control::Opacity, Control::Colour]
                }
            }
            controls => controls,
        }
    }

    /// The style the value keys show: with something picked its own look, else what new marks are made with.
    pub(super) fn shown(&self) -> Style {
        let style = self.style();
        let item = self.tool.held(&self.sheet).and_then(|(on, id)| self.book.sheet(&on)?.item(&id));
        item.map_or(style, |item| Style { pen: self.book.pen(item), ..style })
    }

    /// The keys of the rail, each with its tools and the last one used.
    fn groups_view(&self, current: &Entry, keys: &[KeyView]) -> Vec<GroupView> {
        let of = self.group_of(self.current());
        let view = |e: &'static Entry| {
            let (by, alone) = if e.id == e.cmd.id { self.reach(e.cmd, keys) } else { Default::default() };
            EntryView { id: e.id, name: e.name, by, alone }
        };
        let group = |g| {
            let last = self.last_in(g)?;
            let on = of.is_some_and(|c| std::ptr::eq(c, g)) && (current.cmd != REST || std::ptr::eq(last, current));
            let used = self.last.contains_key(g.id);
            Some(GroupView {
                id: g.id,
                name: g.name,
                last: last.id,
                on,
                used,
                entries: self.entries_of(g).filter(|e| e.id == last.id || self.has_use(e.cmd)).map(view).collect(),
            })
        };
        self.rail().filter_map(group).collect()
    }

    /// The colour of the pen, and the one it shows in on the sheet in hand, which may be dark.
    fn inks(&self, style: &Style) -> (Rgba, Rgba) {
        let ink = paint::colour(style.pen);
        if !self.book.sheet(&self.sheet).is_some_and(|s| s.head.stock().look().dark) {
            return (ink, ink);
        }
        let mark = Part { geom: paint::Geom::Ink(Vec::new()), colour: Rgba(ink.0 | 0xff) };
        (ink, ground::on_dark(&[mark])[0].colour)
    }

    pub fn chrome(&self) -> Chrome {
        let current = self.current();
        let keys = self.keys();
        // A sheet of outlines is none of the drawings; one that is open is told, so that it is known what is worked on.
        let told = |s: &&Sheet| listed(s) || !s.head.meta.deleted && s.id() == self.sheet;
        let sheets = self.sheet_rows.of((self.revision, self.sheet.clone()), || {
            let kinds = list::kinds(&self.book);
            self.book.sheets.iter().filter(told).map(|s| SheetView::of(&self.book, s, &kinds)).collect()
        });
        let style = self.shown();
        let (ink, ink_shown) = self.inks(&style);
        let list = self.layers_view();
        let (in_sketch, layers) = if self.mode == Mode::Sketch { (list, None) } else { (None, list) };
        Chrome {
            tool: self.entry.id,
            group: self.group_of(self.entry).map(|g| g.id),
            groups: self.groups_view(current, &keys),
            modes: self.modes(),
            own_modes: self.own_views(),
            offer: self.offer(),
            style,
            controls: self.controls(),
            ink: Colour(ink.0 >> 8).to_string(),
            ink_shown: Colour(ink_shown.0 >> 8).to_string(),
            own: media::of(style.pen.medium).ink.to_string(),
            palette: PALETTE.iter().map(|&(name, c)| Swatch { name, colour: c.to_string() }).collect(),
            papers: Sticky::ALL.iter().map(|&id| Paper { id, colour: paint::sticky(id).to_string() }).collect(),
            crafts: Craft::ALL.iter().map(|&id| Paper { id, colour: Colour(id.look().0).to_string() }).collect(),
            glows: Glow::ALL.iter().map(|&id| Paper { id, colour: id.colour().to_string() }).collect(),
            status: Status { grid: self.on_grid(), ..self.status.clone() },
            talk: self.talk(),
            latched: self.recognizer.latched(),
            lift: self.lift,
            tap_gap_ms: self.recognizer.gap_ms,
            display: self.display,
            full: self.full,
            presenting: self.presenting,
            zooming: self.zoom_waiting(),
            likes: self.look_waits(),
            in_space: self.in_space,
            aims: self.aims(),
            seeks: if self.life.current() != REST { self.seeks } else { Seeks::Place },
            reference: self.tool.plane_pick().filter(|_| self.aims()).map(|pick| pick as u32),
            begun: self.begun(),
            picks: self.picks(),
            solids: self.lit_now(),
            covered: self.covered(),
            windows: self.windows(),
            current: current.id,
            desk: self
                .catalogue
                .entries()
                .iter()
                .filter(|e| e.aid().is_some_and(|a| self.instruments.desk.has(a)))
                .map(|e| e.id)
                .collect(),
            keys,
            can_undo: self.history.can_undo() || self.tool.backs() || self.tool.busy() && self.holds_none(),
            can_redo: self.history.can_redo(),
            sheet: self.sheet.0.clone(),
            sheets,
            layers,
            in_sketch,
            line_types: self.book.live_line_types().map(LineTypeView::of).collect(),
            recipes: self.book.live_recipes().map(RecipeView::of).collect(),
            prints: self.prints_view(),
            copies: self.copies_view(),
            made_by: self.made_by(),
            pictures: self.book.media().into_iter().map(str::to_owned).collect(),
            px_per_unit: self.view.px_per_unit,
            zoom: self.zoom(),
            scale: self.shown_scale(),
            bar: self.bar(),
            px_per_mm: self.px_per_mm,
            wheel: self.wheel_view(),
            values: self.values_view(),
            values_at: self.values_at.map(|p| [p.x, p.y]),
            stocks: stocks(),
            views: VIEWS,
            formats: FORMATS.iter().map(|f| f.name).collect(),
            stops: &STOPS,
            prefs: self.prefs(),
            notice: self.notice.clone(),
            line: self.line_view(),
            agent: self.said(),
            ai: self.ai_view(),
            properties: self.properties,
            choose: self.choose_view(),
            scenes: self.scenes_view(),
            materials: self.materials_view(),
            assist: self.assist_view(),
            points: self.points_view(),
            looked: self.looked(),
            fits: self.fits_view(),
            ask: self.ask_view(),
        }
    }
}

/// Every paper a sheet can lie on.
fn stocks() -> Vec<StockView> {
    let view = |&id: &Stock| {
        let l = id.look();
        StockView { id, name: l.name, tone: l.tone.to_string(), trace: l.trace, dark: l.dark }
    };
    Stock::ALL.iter().map(view).collect()
}

#[cfg(test)]
mod tests {
    use super::super::{Config, Pad};
    use ludwig_book::edit::Edit;
    use ludwig_book::model::{Anchor, SheetId, SheetKind};

    fn refuse(pad: &mut Pad) {
        let again = Edit::AddSheet {
            id: SheetId("sheet-1".into()),
            name: "Again".into(),
            kind: SheetKind::Paper,
            anchor: Anchor::PAGE,
        };
        assert!(!pad.commit(vec![again]));
    }

    #[test]
    fn each_refusal_is_numbered_once_and_rereading_does_not_repeat_it() {
        let mut pad = Pad::new(Config {
            project: "p".into(),
            seed: 3,
            epoch_ms: 0.0,
            catalogue: crate::tool::catalogue::Catalogue::pad(),
        });
        assert_eq!(pad.chrome().notice, None);
        refuse(&mut pad);
        let first = pad.chrome().notice.expect("refused");
        assert_eq!(pad.chrome().notice.as_ref(), Some(&first), "reading twice gives the same notice");
        refuse(&mut pad);
        assert_eq!(pad.chrome().notice.map(|n| n.seq), Some(first.seq + 1));
    }
}
