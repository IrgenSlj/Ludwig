//! Read-only inspection shared by the saved-book CLI and live sessions.

use crate::Point2;
use crate::across;
use crate::eye::Eye;
use crate::facts::Question;
use crate::family::Told;
use crate::frame::Frame;
use crate::grid::{Grid, GridDef, GridId, GridLine};
use crate::json::{self, Obj, Out, Short, ToJson};
use crate::layer::Layer;
use crate::level::{Level, LevelDef};
use crate::model::{Anchor, Body, Book, Fill, Hatch, Item, Meta, Part, Place, PlaceId, Sheet, View};
use crate::placed;
use crate::prints::Print;
use crate::reach::as_many;
use crate::recipe::{Input, Recipe, RecipeDef};
use crate::sift::{self, Kept, Thing};
use crate::solids;
use crate::used::Use;
use ludwig_math::interval::Box2;
use ludwig_math::tol::Tol;
use ludwig_plane::place::Motion;
use std::collections::BTreeMap;

const PAGE_SIZE: usize = 200;
/// A page ends sooner than that where its rows are long: a reader has room for so many bytes, and is never refused a list.
const PAGE_BYTES: usize = 24 * 1024;
/// How many a list of what changed names.
const NAMED: usize = 64;
/// The most of a note's text a list tells.
const WORDS: usize = 60;

/// One page in book order, skipping tombstones. Offsets count live rows.
pub struct Page<T> {
    format: &'static str,
    pub rows: Vec<T>,
    pub next_offset: Option<usize>,
}

impl<T: ToJson> ToJson for Page<T> {
    fn write(&self, out: &mut Out) {
        out.obj().field("format", &self.format).field("rows", &self.rows).field("next_offset", &self.next_offset);
    }
}

fn page<T: ToJson>(format: &'static str, offset: usize, all: impl Iterator<Item = T>) -> Page<T> {
    let (mut rows, mut bytes) = (Vec::new(), 0);
    for row in all.skip(offset) {
        bytes += json::to_string(&row).len() + 1;
        if rows.len() == PAGE_SIZE || (bytes > PAGE_BYTES && !rows.is_empty()) {
            let next_offset = Some(offset + rows.len());
            return Page { format, rows, next_offset };
        }
        rows.push(row);
    }
    Page { format, rows, next_offset: None }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Missing {
    Sheet,
    Item,
}

pub fn sheet<'a>(book: &'a Book, id: &str) -> Option<SheetRow<'a>> {
    book.sheets.iter().find(|s| !s.head.meta.deleted && s.head.meta.id == id).map(|s| SheetRow::of(book, s))
}

pub fn sheets(book: &Book, offset: usize) -> Page<SheetRow<'_>> {
    let live = book.sheets.iter().filter(|s| !s.head.meta.deleted);
    page("ludwig.draft-sheets/1", offset, live.map(|s| SheetRow::of(book, s)))
}

/// The book's parts, or those that answer a question: what each is made from and where it stands. Its measures are the
/// engine's to give.
pub fn parts<'a>(book: &'a Book, asks: Option<&Question>, offset: usize) -> Page<PartRow<'a>> {
    const FORMAT: &str = "ludwig.draft-parts/1";
    let Some(asks) = asks else {
        let all = book.parts.iter().filter(|p| !p.meta.deleted);
        return page(FORMAT, offset, all.map(|part| PartRow { part, answers: None }));
    };
    let found = book.asked(asks).into_iter();
    page(FORMAT, offset, found.filter_map(|(id, at)| Some(PartRow { part: book.part(&id)?, answers: Some(at) })))
}

/// The parts that say what each step wants, each with those of its places that do.
pub fn parts_like<'a>(book: &'a Book, steps: &Kept, offset: usize) -> Page<PartRow<'a>> {
    let mut found: Vec<PartRow> = Vec::new();
    for thing in sift::left(book, sift::solids(book), steps) {
        let Thing::Solid(part, place) = thing else { continue };
        match found.last_mut() {
            Some(PartRow { part: last, answers: Some(at) }) if std::ptr::eq(*last, part) => at.push(place.id),
            _ => found.push(PartRow { part, answers: Some(vec![place.id]) }),
        }
    }
    page("ludwig.draft-parts/1", offset, found.into_iter())
}

/// The project's levels, from the lowest.
pub fn levels(book: &Book, offset: usize) -> Page<LevelRow<'_>> {
    let mut levels: Vec<&Level> = book.live_levels().collect();
    ludwig_math::sorted::sort_by(&mut levels, |a, b| a.def.height.total_cmp(&b.def.height));
    page("ludwig.draft-levels/1", offset, levels.into_iter().map(LevelRow))
}

pub struct LevelRow<'a>(pub &'a Level);

impl ToJson for LevelRow<'_> {
    fn write(&self, out: &mut Out) {
        let LevelDef { name, height } = &self.0.def;
        out.obj().field("id", &self.0.meta.id).field("name", name).field("height", height);
    }
}

/// The building's grid as a program reads it: its lines as names with their places from the corner, in mm.
pub struct GridShown<'a>(pub &'a GridDef);

/// The building's grids, each by its name where there are several.
pub struct GridsShown<'a>(pub &'a Book);

impl ToJson for GridShown<'_> {
    fn write(&self, out: &mut Out) {
        let d = self.0;
        let mut o = out.obj();
        o.field("corner", &d.corner).field_if(d.turned != 0.0, "turned", &d.turned);
        o.field("across", &LineRows(&d.across)).field("up", &LineRows(&d.up));
        d.look.fields(&mut o);
    }
}

impl ToJson for GridsShown<'_> {
    fn write(&self, out: &mut Out) {
        struct Named<'a>(&'a GridDef);
        impl ToJson for Named<'_> {
            fn write(&self, out: &mut Out) {
                out.obj().field("grid", &self.0.name).field("is", &GridShown(self.0));
            }
        }
        self.0.live_grids().map(|g| Named(&g.def)).collect::<Vec<_>>().write(out);
    }
}

/// Recipes of a project, each with what it is run with: its name, what it makes, its values with their ranges, and the first of its runs
/// that are there, for who gives one of them other values.
pub struct RecipesShown<'a>(pub &'a Book, pub Vec<&'a Recipe>);

/// So many runs of a recipe are named; of more, how many there are.
const RUNS: usize = 8;

impl ToJson for RecipesShown<'_> {
    fn write(&self, out: &mut Out) {
        struct Shown<'a>(&'a RecipeDef, Vec<&'a Use>);
        impl ToJson for Shown<'_> {
            fn write(&self, out: &mut Out) {
                let RecipeDef { name, text, varies, .. } = self.0;
                let values: Vec<_> = varies.iter().map(Range).collect();
                let (runs, all) = (self.1.iter().take(RUNS).map(|used| Run(used)).collect::<Vec<_>>(), self.1.len());
                out.obj()
                    .field("name", name)
                    .field_if(!text.is_empty(), "text", text)
                    .field_if(!values.is_empty(), "values", &values)
                    .field_if(all > 0, "runs", &runs)
                    .field_if(all > RUNS, "runs_left_out", &(all.saturating_sub(RUNS)));
            }
        }
        struct Run<'a>(&'a Use);
        impl ToJson for Run<'_> {
            fn write(&self, out: &mut Out) {
                let (id, def) = (&self.0.meta.id, &self.0.def);
                out.obj().field("use", id).field_if(!def.values.0.is_empty(), "values", &def.values);
            }
        }
        struct Range<'a>(&'a Input);
        impl ToJson for Range<'_> {
            fn write(&self, out: &mut Out) {
                let Input { name, drawn, least, most, .. } = self.0;
                out.obj().field("name", name).field("drawn", drawn).field_if(least.is_some(), "least", least).field_if(
                    most.is_some(),
                    "most",
                    most,
                );
            }
        }
        let runs =
            |r: &Recipe| self.0.live_uses().filter(|(_, of)| of.meta.id == r.meta.id).map(|(used, _)| used).collect();
        self.1.iter().map(|r| Shown(&r.def, runs(r))).collect::<Vec<_>>().write(out);
    }
}

struct LineRows<'a>(&'a [GridLine]);

impl ToJson for LineRows<'_> {
    fn write(&self, out: &mut Out) {
        self.0.iter().map(LineRow).collect::<Vec<_>>().write(out);
    }
}

struct LineRow<'a>(&'a GridLine);

impl ToJson for LineRow<'_> {
    fn write(&self, out: &mut Out) {
        let GridLine { name, place, held, .. } = self.0;
        out.obj().field("grid_line", name).field("stands", place).field_if(*held, "held", held);
    }
}

/// The project's layers, in the order they were made, then those of its sketches, each with the id of its `sketch`.
pub fn layers(book: &Book, offset: usize) -> Page<LayerRow<'_>> {
    let own = book.layers.iter().filter(|l| !l.meta.deleted && l.def.of.is_some());
    page("ludwig.draft-layers/1", offset, book.live_layers().chain(own).map(LayerRow))
}

pub struct LayerRow<'a>(pub &'a Layer);

impl ToJson for LayerRow<'_> {
    fn write(&self, out: &mut Out) {
        let Layer { meta, def } = self.0;
        let mut o = out.obj();
        // In words: an answer about one sheet leaves out what is `of` it, and this would then pass for a layer of the project.
        o.field("id", &meta.id);
        let Some(sketch) = &def.of else { return def.fields(&mut o) };
        // It has no look to give, so none is told.
        o.field("name", &def.name).field("sketch", &sketch.0);
        o.field_if(def.hidden, "hidden", &true)
            .field_if(def.faded, "faded", &true)
            .field_if(def.locked, "locked", &true);
    }
}

pub struct PartRow<'a> {
    pub part: &'a Part,
    /// Its places that answer the question, where one was asked.
    pub answers: Option<Vec<PlaceId>>,
}

impl ToJson for PartRow<'_> {
    fn write(&self, out: &mut Out) {
        let mut o = out.obj();
        self.part.def.told(o.field("id", &self.part.meta.id));
        o.field_if(self.answers.is_some(), "answers", &self.answers);
    }
}

/// A sheet, and the names of the layers that it alone hides.
pub struct SheetRow<'a>(pub &'a Sheet, Vec<&'a str>);

impl<'a> SheetRow<'a> {
    fn of(book: &'a Book, sheet: &'a Sheet) -> Self {
        Self(sheet, book.live_layers().filter(|l| l.is_in(&sheet.head.without)).map(|l| l.def.name.as_str()).collect())
    }
}

impl SheetRow<'_> {
    /// Units of coordinates and measurements on this sheet.
    pub fn units(&self) -> &'static str {
        match self.0.head.anchor {
            Anchor::Page { .. } | Anchor::DrawingSheet { .. } => "paper_mm",
            Anchor::View { frame: Frame::Plane { .. }, .. } => "model_mm",
            Anchor::View { frame: Frame::Camera { .. }, .. } => "image_plane",
            Anchor::Table { .. } => "table_layout",
        }
    }

    /// The items, each with the name of the layer of `book` it lies on.
    pub fn items<'a>(&'a self, book: &'a Book, offset: usize) -> Page<Laid<'a>> {
        page("ludwig.draft-items/1", offset, self.0.live().map(|i| Laid::of(book, i)))
    }

    /// Those of them that show and say what each of `steps` wants.
    pub fn like<'a>(&'a self, book: &'a Book, steps: &Kept, offset: usize) -> Page<Laid<'a>> {
        let left = sift::left(book, sift::on(book, self.0), steps);
        let laid = left.into_iter().filter_map(|t| match t {
            Thing::Item(item) => Some(Laid::of(book, item)),
            Thing::Solid(..) => None,
        });
        page("ludwig.draft-items/1", offset, laid)
    }

    /// Those that a step can choose from.
    pub fn things<'a>(&'a self, book: &'a Book) -> Vec<Thing<'a>> {
        sift::on(book, self.0)
    }
}

impl ToJson for SheetRow<'_> {
    fn write(&self, out: &mut Out) {
        let s = &self.0.head;
        // Where a page lies: one made on the pad or before G1 lies wherever it was made, so a view is placed by the
        // corners (V114e).
        let paper = s.rect.filter(|_| s.anchor.paper_per_unit().is_some());
        out.obj()
            .field("id", &s.meta.id)
            .field("name", &s.name)
            .field("anchor", &s.anchor)
            .field_if(placed::is_outlines(self.0), "outlines", &true)
            .field_if(paper.is_some(), "paper", &paper)
            .field("hidden", &s.hidden)
            .field("locked", &s.locked)
            .field_if(s.folder.is_some(), "folder", &s.folder)
            .field_if(!self.1.is_empty(), "hides", &self.1)
            .field_if(s.title.is_some(), "title", &s.title)
            .field_if(s.family.is_some(), "family", &Told::of(self.0));
    }
}

pub struct ItemRow<'a>(pub &'a Item);

/// An item of a sheet's list, the name of its layer, and that of the solid it is an outline or a hole of.
pub struct Laid<'a> {
    pub item: ItemRow<'a>,
    pub layer: Option<&'a str>,
    makes: Option<&'a str>,
}

impl<'a> Laid<'a> {
    pub fn of(book: &'a Book, item: &'a Item) -> Self {
        let of = |p: &&Part| {
            !p.meta.deleted && (p.def.outline.0 == item.meta.id || p.def.holes.iter().any(|h| h.0 == item.meta.id))
        };
        let makes = book.parts.iter().find(of).map(|p| solids::stem(&p.def.name));
        Self { item: ItemRow(item), layer: book.layer_of(item).map(|l| l.def.name.as_str()), makes }
    }
}

impl ToJson for Laid<'_> {
    fn write(&self, out: &mut Out) {
        let mut o = out.obj();
        o.field("id", &self.item.0.meta.id).field("kind", &self.item.kind());
        self.item.shape().told(&mut o, false);
        o.field_if(self.makes.is_some(), "makes", &self.makes);
        o.field_if(self.layer.is_some(), "layer", &self.layer);
        let group = self.item.0.tied.as_ref().map(|group| &group.0);
        o.field_if(group.is_some(), "group", &group);
        if let Body::View(view) = &self.item.0.body {
            o.field("of", &view.of.0).field_if(view.fit.kind.is_some(), "type", &view.fit.kind);
            o.field_if(!view.fit.values.0.is_empty(), "values", &view.fit.values);
        }
    }
}

/// A body where it is placed: what a look, a proposal and a measure read of an item.
pub struct Shape<'a> {
    pub body: &'a Body,
    pub place: &'a Place,
}

impl Shape<'_> {
    /// What it is, for who has only this list: a line by its ends, a circle by its middle, another path by its corners and
    /// the box round it, a note by its words. `exact`: each length to the bit, a circle's too, as a check reads it.
    pub fn told(&self, o: &mut Obj, exact: bool) {
        let Self { body, place } = self;
        let at = |p: Point2| {
            let p = place.apply(p);
            [Short(p.x), Short(p.y)]
        };
        match body {
            Body::Path(path) => {
                let Ok(Measurement { length, bounds }) = self.measure() else { return };
                let long = |o: &mut Obj| {
                    if exact {
                        o.field("length", &length)
                    } else {
                        o.field("length", &Short(length))
                    };
                };
                if let Some([from, to]) = path.straight() {
                    o.field("shape", &"line").field("from", &at(from)).field("to", &at(to));
                    long(o);
                } else if let Some(circle) = path.path.circle() {
                    let radius = (bounds[2] - bounds[0]) / 2.0;
                    o.field("shape", &"circle").field("centre", &at(circle.center())).field("radius", &Short(radius));
                    if exact {
                        long(o);
                    }
                } else {
                    let closed = path.path.closed();
                    o.field("shape", &(if closed { "closed" } else { "open" }))
                        .field("corners", &(path.count() + usize::from(!closed)))
                        .field("box", &bounds.map(Short));
                    long(o);
                }
            }
            Body::Note(note) => {
                let text: String = note.text.chars().take(WORDS).collect();
                o.field_if(!text.is_empty(), "text", &text);
            }
            Body::Dimension(d) => {
                o.field("text", &d.text);
            }
            Body::Hatch(Hatch { fill: Fill::Section(s), .. }) => {
                o.field("material", &s.material);
            }
            _ => {}
        }
    }
}

impl ItemRow<'_> {
    fn shape(&self) -> Shape<'_> {
        Shape { body: &self.0.body, place: &self.0.place }
    }

    /// Exact straight and circular geometry in sheet coordinates, using the kernel's curve bounds.
    pub fn measure(&self) -> Result<Measurement, MeasureError> {
        self.shape().measure()
    }

    fn kind(&self) -> &'static str {
        match self.0.body {
            Body::Stroke(_) => "stroke",
            Body::Line(_) => "line",
            Body::Construction(_) => "construction",
            Body::Path(_) => "path",
            Body::Hatch(_) => "hatch",
            Body::Note(_) => "note",
            Body::Dimension(_) => "dimension",
            Body::Image(_) => "image",
            Body::View(View { copy: true, .. }) => "copy",
            Body::View(_) => "view",
        }
    }
}

pub struct Detail<'a> {
    pub sheet: SheetRow<'a>,
    pub item: ItemRow<'a>,
}

pub fn item<'a>(book: &'a Book, sheet_id: &str, item_id: &str) -> Result<Detail<'a>, Missing> {
    let sheet = sheet(book, sheet_id).ok_or(Missing::Sheet)?;
    let item = sheet.0.live().find(|i| i.meta.id == item_id).ok_or(Missing::Item)?;
    Ok(Detail { sheet, item: ItemRow(item) })
}

impl ToJson for Detail<'_> {
    fn write(&self, out: &mut Out) {
        out.obj().field("format", &"ludwig.draft-item/1").field("sheet", &self.sheet).field("item", self.item.0);
    }
}

/// What differs on a sheet from one state of a book to a later one, by item id: in book order, the removed ones by
/// id. And which other sheets differ at all, and which layers, by name.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Changes {
    pub drawn: Vec<String>,
    pub changed: Vec<String>,
    pub removed: Vec<String>,
    pub sheets: Vec<String>,
    pub layers: Vec<String>,
    /// Kept views of the solids, by name.
    pub views: Vec<String>,
    /// Levels, by name.
    pub levels: Vec<String>,
    /// The grid's lines that are new, renamed, stand elsewhere or look different, by name.
    pub grid: Vec<String>,
    /// The print looks new or changed, by name.
    pub prints: Vec<String>,
    /// The recipes new or changed, by name.
    pub recipes: Vec<String>,
}

impl Changes {
    pub fn between(before: &Book, after: &Book, sheet: &str) -> Self {
        let items = |book: &Book| -> BTreeMap<String, Meta> {
            let live = book.sheets.iter().find(|s| s.head.meta.id == sheet).into_iter().flat_map(Sheet::own);
            live.map(|i| (i.meta.id.clone(), i.meta.clone())).collect()
        };
        let mut old = items(before);
        let mut out = Self::default();
        for item in after.sheets.iter().find(|s| s.head.meta.id == sheet).into_iter().flat_map(Sheet::own) {
            match old.remove(&item.meta.id) {
                None => out.drawn.push(item.meta.id.clone()),
                Some(was) if !was.same(&item.meta) => out.changed.push(item.meta.id.clone()),
                Some(_) => {}
            }
        }
        out.removed = old.into_keys().collect();
        let alike = |a: &Sheet, b: &Sheet| {
            a.head.meta.same(&b.head.meta)
                && as_many(a, b)
                && across::saved(a).zip(across::saved(b)).all(|(a, b)| a.meta.id == b.meta.id && a.meta.same(&b.meta))
        };
        let others = after.sheets.iter().filter(|s| s.head.meta.id != sheet);
        let differ = others.filter(|s| !before.sheets.iter().any(|b| b.head.meta.id == s.head.meta.id && alike(b, s)));
        out.sheets = differ.map(|s| s.head.meta.id.clone()).collect();
        let kept = |l: &&Layer| !before.layers.iter().any(|b| b.meta.id == l.meta.id && b.meta.same(&l.meta));
        out.layers = after.layers.iter().filter(kept).map(|l| l.def.name.clone()).collect();
        let kept = |e: &&Eye| !before.eyes.iter().any(|b| b.meta.id == e.meta.id && b.meta.same(&e.meta));
        out.views = after.eyes.iter().filter(kept).map(|e| e.def.name.clone()).collect();
        let kept = |l: &&Level| !before.levels.iter().any(|b| b.meta.id == l.meta.id && b.meta.same(&l.meta));
        out.levels = after.levels.iter().filter(kept).map(|l| l.def.name.clone()).collect();
        let several = after.live_grids().nth(1).is_some();
        for Grid { meta, def: now } in after.live_grids() {
            let was = before.grid(&GridId(meta.id.clone())).filter(|g| !g.meta.deleted).map(|g| &g.def);
            let there = |l: &&GridLine| was.is_some_and(|d| d.across.iter().chain(&d.up).any(|w| w == *l));
            // Moved, turned or drawn otherwise as a whole, it is every line that changes.
            let same = |was: &GridDef| was.corner == now.corner && was.turned == now.turned && was.look == now.look;
            let whole = !was.is_some_and(same);
            let lines = now.across.iter().chain(&now.up).filter(|l| whole || !there(l));
            let called = |l: &GridLine| if several { format!("{} {}", now.name, l.name) } else { l.name.clone() };
            out.grid.extend(lines.map(called));
        }
        let kept = |p: &&Print| !before.prints.iter().any(|b| b.meta.id == p.meta.id && b.meta.same(&p.meta));
        out.prints = after.prints.iter().filter(kept).map(|p| p.def.name.clone()).collect();
        let kept = |r: &&Recipe| !before.recipe(&r.id()).is_some_and(|b| b.meta.same(&r.meta));
        out.recipes = after.live_recipes().filter(kept).map(|r| r.def.name.clone()).collect();
        out
    }

    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// Each list that is not empty, cut short; `more` says that one was.
impl ToJson for Changes {
    fn write(&self, out: &mut Out) {
        let mut o = out.obj();
        let lists = [
            ("drawn", &self.drawn),
            ("changed", &self.changed),
            ("removed", &self.removed),
            ("sheets", &self.sheets),
            ("layers", &self.layers),
            ("prints", &self.prints),
            ("views", &self.views),
            ("levels", &self.levels),
            ("grid", &self.grid),
            ("recipes", &self.recipes),
        ];
        for (name, ids) in lists {
            o.field_if(!ids.is_empty(), name, &&ids[..ids.len().min(NAMED)]);
        }
        o.field_if(lists.iter().any(|(_, ids)| ids.len() > NAMED), "more", &true);
    }
}

/// Centreline measurements on the sheet after item placement. Bounds are `[min_x, min_y, max_x, max_y]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measurement {
    pub length: f64,
    pub bounds: [f64; 4],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MeasureError {
    UnsupportedBody,
    InvalidGeometry,
}

impl Shape<'_> {
    /// Exact straight and circular geometry in sheet coordinates, using the kernel's curve bounds.
    pub fn measure(&self) -> Result<Measurement, MeasureError> {
        let Self { body, place } = self;
        let (length, bbox) = match body {
            Body::Line(line) => {
                let mut pts = line.vertices.iter().map(|&p| place.apply(p));
                let first = pts.next().ok_or(MeasureError::InvalidGeometry)?;
                let mut bounds = Box2 { min: first, max: first };
                let mut length = 0.0;
                let mut last = first;
                for p in pts {
                    if !p.is_finite() {
                        return Err(MeasureError::InvalidGeometry);
                    }
                    length += p.distance(last);
                    bounds = bounds.with(p);
                    last = p;
                }
                if line.closed {
                    length += last.distance(first);
                }
                (length, bounds)
            }
            Body::Path(path) => {
                let motion = Motion::similar(place.a, place.b, place.t).map_err(|_| MeasureError::InvalidGeometry)?;
                let path = &path.path;
                let tol = Tol::RESOLUTION;
                if let Some(circle) = path.circle() {
                    use ludwig_plane::curve::Curve;
                    let circle =
                        motion.curve(&Curve::Circle(circle), tol).map_err(|_| MeasureError::InvalidGeometry)?;
                    (circle.length(), circle.bbox())
                } else {
                    let mut bounds: Option<Box2> = None;
                    let mut length = 0.0;
                    for curve in path.curves() {
                        let curve = motion.curve(curve, tol).map_err(|_| MeasureError::InvalidGeometry)?;
                        let b = curve.bbox();
                        bounds = Some(bounds.map_or(b, |old| old.with(b.min).with(b.max)));
                        length += curve.length();
                    }
                    (length, bounds.ok_or(MeasureError::InvalidGeometry)?)
                }
            }
            _ => return Err(MeasureError::UnsupportedBody),
        };
        let bounds = [bbox.min.x, bbox.min.y, bbox.max.x, bbox.max.y];
        if !length.is_finite() || !bounds.iter().all(|n| n.is_finite()) {
            return Err(MeasureError::InvalidGeometry);
        }
        Ok(Measurement { length, bounds })
    }
}
