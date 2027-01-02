//! The records of a book. A choice is one object with its tag beside its fields (`{"kind": "line", "vertices":
//! […]}`); a field at its default is left out when written and taken as the default when absent.

use super::fill::{read_way, write_way};
use super::samples;
use crate::across;
use crate::collage::Cutout;
use crate::family::{Fit, Values};
use crate::frame::Frame;
use crate::json::{Error, Fields, FromJson, Obj, Out, ToJson, Value, names};
use crate::layer::{LayerId, Layered, Own};
use crate::model::{
    Anchor, Body, Book, Construction, DEFAULT_VEIL, Dash, Dimension, DimensionKind, Edge, EdgeInk, Fill, GroupId,
    Guide, GuideTurn, Hatch, Hid, Image, Item, ItemId, Line, MEASURES, Meta, Note, Number, Path, Place, Rect, Sample,
    Sheet, SheetHead, SheetId, Size, Stroke, Strokes, USUAL_SUN, View,
};
use crate::off::Mark;
use crate::pen::{Opacity, Outline, StoredMedium};
use crate::refs::{CurveRef, Ref};
use crate::screen::Pulled;
use crate::section;
use crate::spans::SpanNames;
use crate::tape::Tape;
use crate::title::{FIELDS, Title};
use crate::view::Home;
use crate::{Point2, Vec2};
use ludwig_math::tol::Tol;
use ludwig_plane::curve::{Circle, Refusal};
use ludwig_plane::path::{self, Span};
use ludwig_plane::snap::On;

impl ToJson for Book {
    fn write(&self, out: &mut Out) {
        self.write_with(&self.sheets, out);
    }
}

impl Book {
    /// The same with these in the place of its sheets.
    pub(super) fn write_with(&self, sheets: &[impl ToJson], out: &mut Out) {
        out.in_steps = self.strokes == Strokes::Steps;
        out.obj()
            .field("format", &self.format)
            .field("project", &self.project)
            .field_if(self.strokes == Strokes::Steps, "strokes", &self.strokes)
            .field("sheets", &sheets)
            .field_if(!self.part_types.is_empty(), "part_types", &self.part_types)
            .field_if(!self.materials.is_empty(), "materials", &self.materials)
            .field_if(!self.parts.is_empty(), "parts", &self.parts)
            .field_if(!self.layers.is_empty(), "layers", &self.layers)
            .field_if(!self.prints.is_empty(), "prints", &self.prints)
            .field_if(!self.eyes.is_empty(), "eyes", &self.eyes)
            .field_if(!self.levels.is_empty(), "levels", &self.levels)
            .field_if(!self.line_types.is_empty(), "line_types", &self.line_types)
            .field_if(!self.grids.is_empty(), "grids", &self.grids)
            .field_if(!self.recipes.is_empty(), "recipes", &self.recipes)
            .field_if(!self.uses.is_empty(), "uses", &self.uses);
        out.in_steps = false;
    }
}

impl FromJson for Book {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Self {
            format: f.req("format")?,
            project: f.req("project")?,
            strokes: f.or("strokes", Strokes::Listed)?,
            sheets: f.req("sheets")?,
            part_types: f.or("part_types", Vec::new())?,
            materials: f.or("materials", Vec::new())?,
            parts: f.or("parts", Vec::new())?,
            layers: f.or("layers", Vec::new())?,
            prints: f.or("prints", Vec::new())?,
            eyes: f.or("eyes", Vec::new())?,
            levels: f.or("levels", Vec::new())?,
            line_types: f.or("line_types", Vec::new())?,
            grids: f.or("grids", Vec::new())?,
            recipes: f.or("recipes", Vec::new())?,
            uses: f.or("uses", Vec::new())?,
        })
    }
}

impl ToJson for Sheet {
    fn write(&self, out: &mut Out) {
        // What stands for a line of another drawing is made again as the book is read.
        Less { sheet: self, items: across::saved(self).collect() }.write(out);
    }
}

/// A sheet with some of its items.
pub(super) struct Less<'a> {
    pub sheet: &'a Sheet,
    pub items: Vec<&'a Item>,
}

impl ToJson for Less<'_> {
    fn write(&self, out: &mut Out) {
        out.obj().field("head", &self.sheet.head).field("items", &self.items);
    }
}

impl FromJson for Sheet {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Self { head: f.req("head")?, items: f.req("items")? })
    }
}

impl ToJson for Meta {
    fn write(&self, out: &mut Out) {
        out.obj()
            .field("id", &self.id)
            .field("version", &self.version)
            .field("nonce", &self.nonce)
            .field_if(self.deleted, "deleted", &self.deleted)
            .field("order", &self.order)
            .field("at_ms", &self.at_ms);
    }
}

impl FromJson for Meta {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Self {
            id: f.req("id")?,
            version: f.req("version")?,
            nonce: f.req("nonce")?,
            deleted: f.or("deleted", false)?,
            order: f.req("order")?,
            at_ms: f.req("at_ms")?,
        })
    }
}

impl ToJson for SheetHead {
    fn write(&self, out: &mut Out) {
        out.obj()
            .field("meta", &self.meta)
            .field("name", &self.name)
            .field("kind", &self.kind)
            .field("anchor", &self.anchor)
            .field_if(self.paper.is_some(), "paper", &self.paper)
            .field_if(self.veil != DEFAULT_VEIL, "veil", &self.veil)
            .field_if(self.edge != Edge::Cut, "edge", &self.edge)
            .field_if(self.rect.is_some(), "rect", &self.rect)
            .field_if(self.home.is_some(), "home", &self.home)
            .field_if(self.hidden, "hidden", &self.hidden)
            .field_if(!self.without.is_empty(), "without", &self.without.iter().map(|l| &l.0).collect::<Vec<_>>())
            .field_if(!self.was.is_empty(), "was", &self.was)
            .field_if(!self.solids.is_empty(), "solids", &self.solids)
            .field_if(self.apart, "apart", &self.apart)
            .field_if(self.locked, "locked", &self.locked)
            .field_if(self.opacity != 1.0, "opacity", &self.opacity)
            .field_if(self.below != 1.0, "below", &self.below)
            .field_if(self.folder.is_some(), "folder", &self.folder)
            .field_if(self.sun != USUAL_SUN, "sun", &self.sun)
            .field_if(self.title.is_some(), "title", &self.title)
            .field_if(self.print.is_some(), "print", &self.print)
            .field_if(self.legend, "legend", &self.legend)
            .field_if(!self.lists.is_empty(), "lists", &self.lists)
            .field_if(!self.hung.is_empty(), "hung", &self.hung)
            .field_if(self.family.is_some(), "family", &self.family)
            .field_if(self.shows.is_some(), "shows", &self.shows)
            .field_if(self.stands.is_some(), "stands", &self.stands);
    }
}

impl ToJson for Hid {
    fn write(&self, out: &mut Out) {
        let without: Vec<&String> = self.without.iter().map(|l| &l.0).collect();
        out.obj().field("at", &self.at).field("without", &without);
    }
}

impl FromJson for Hid {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Self { at: f.req("at")?, without: f.req::<Vec<String>>("without")?.into_iter().map(LayerId).collect() })
    }
}

impl FromJson for SheetHead {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let meta: Meta = f.req("meta")?;
        let (anchor, old) = section::of_old(f.req("anchor")?, &meta.id);
        Ok(Self {
            meta,
            name: f.req("name")?,
            kind: f.req("kind")?,
            anchor,
            shows: f.opt("shows")?.or(old),
            stands: f.opt("stands")?,
            paper: f.opt("paper")?,
            veil: f.or("veil", DEFAULT_VEIL)?,
            edge: f.or("edge", Edge::Cut)?,
            rect: f.opt("rect")?,
            home: f.opt("home")?,
            hidden: f.or("hidden", false)?,
            without: f.or("without", Vec::new())?.into_iter().map(LayerId).collect(),
            was: f.or("was", Vec::new())?,
            solids: f.or("solids", Vec::new())?,
            apart: f.or("apart", false)?,
            locked: f.or("locked", false)?,
            opacity: f.or("opacity", 1.0)?,
            below: f.or("below", 1.0)?,
            folder: f.opt("folder")?,
            sun: f.or("sun", USUAL_SUN)?,
            title: f.opt("title")?,
            print: f.opt("print")?,
            legend: f.or("legend", false)?,
            lists: f.or("lists", Vec::new())?,
            hung: f.or("hung", Vec::new())?,
            family: f.opt("family")?,
        })
    }
}

/// The words by name, without the empty ones.
impl ToJson for Title {
    fn write(&self, out: &mut Out) {
        let mut out = out.obj();
        for (name, word) in FIELDS.iter().zip(&self.0) {
            out.field_if(!word.is_empty(), name, word);
        }
    }
}

impl FromJson for Title {
    fn read(v: &Value) -> Result<Self, Error> {
        let (f, mut title) = (Fields::of(v)?, Self::default());
        for (name, word) in FIELDS.iter().zip(&mut title.0) {
            *word = f.or(name, String::new())?;
        }
        Ok(title)
    }
}

/// `[min x, min y, max x, max y]`.
impl ToJson for Rect {
    fn write(&self, out: &mut Out) {
        <[f64; 4]>::from(*self).write(out);
    }
}

impl FromJson for Rect {
    fn read(v: &Value) -> Result<Self, Error> {
        <[f64; 4]>::read(v).map(Self::from)
    }
}

const NO_TURN: Vec2 = Vec2::new(1.0, 0.0);

impl ToJson for Home {
    fn write(&self, out: &mut Out) {
        out.obj().field("centre", &self.centre).field("mm_per_unit", &self.mm_per_unit).field_if(
            self.turn != NO_TURN,
            "turn",
            &self.turn,
        );
    }
}

impl FromJson for Home {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Self { centre: f.req("centre")?, mm_per_unit: f.req("mm_per_unit")?, turn: f.or("turn", NO_TURN)? })
    }
}

#[derive(Clone, Copy, PartialEq)]
enum AnchorOn {
    Page,
    View,
    DrawingSheet,
    Table,
}
names!(AnchorOn { Page: "page", View: "view", DrawingSheet: "drawing_sheet", Table: "table" });

impl ToJson for Anchor {
    fn write(&self, out: &mut Out) {
        let mut o = out.obj();
        match self {
            Anchor::Page { scale } => o.field("on", &AnchorOn::Page).field_if(scale.is_some(), "scale", scale),
            Anchor::View { view, frame } => o.field("on", &AnchorOn::View).field("view", view).field("frame", frame),
            Anchor::DrawingSheet { sheet } => o.field("on", &AnchorOn::DrawingSheet).field("sheet", sheet),
            Anchor::Table { table, cells } => {
                o.field("on", &AnchorOn::Table).field("table", table).field("cells", cells)
            }
        };
    }
}

impl FromJson for Anchor {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(match f.req("on")? {
            AnchorOn::Page => Anchor::Page { scale: f.opt("scale")? },
            AnchorOn::View => Anchor::View { view: f.req("view")?, frame: f.req("frame")? },
            AnchorOn::DrawingSheet => Anchor::DrawingSheet { sheet: f.req("sheet")? },
            AnchorOn::Table => Anchor::Table { table: f.req("table")?, cells: f.req("cells")? },
        })
    }
}

#[derive(Clone, Copy, PartialEq)]
enum FrameKind {
    Plane,
    Camera,
}
names!(FrameKind { Plane: "plane", Camera: "camera" });

impl ToJson for Frame {
    fn write(&self, out: &mut Out) {
        self.fields(&mut out.obj());
    }
}

impl Frame {
    /// Writes its fields into a record that says more than where it lies.
    pub(crate) fn fields(&self, o: &mut Obj) {
        match self {
            Frame::Plane { origin, u, v } => {
                o.field("kind", &FrameKind::Plane).field("origin", origin).field("u", u).field("v", v)
            }
            Frame::Camera { eye, forward, up, half_height, shift } => o
                .field("kind", &FrameKind::Camera)
                .field("eye", eye)
                .field("forward", forward)
                .field("up", up)
                .field("half_height", half_height)
                .field_if(*shift != 0.0, "shift", shift),
        };
    }
}

impl FromJson for Frame {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(match f.req("kind")? {
            FrameKind::Plane => Frame::Plane { origin: f.req("origin")?, u: f.req("u")?, v: f.req("v")? },
            FrameKind::Camera => Frame::Camera {
                eye: f.req("eye")?,
                forward: f.req("forward")?,
                up: f.req("up")?,
                half_height: f.req("half_height")?,
                shift: f.or("shift", 0.0)?,
            },
        })
    }
}

impl ToJson for Item {
    fn write(&self, out: &mut Out) {
        let own = self.on.as_ref().map_or(Own::default(), |on| on.own);
        let mut o = out.obj();
        o.field("meta", &self.meta)
            .field("medium", &self.medium)
            .field("size", &self.size)
            .field_if(!self.dash.is_solid(), "dash", &self.dash)
            .field_if(self.colour.is_some(), "colour", &self.colour)
            .field_if(self.opacity != Opacity::FULL, "opacity", &self.opacity)
            .field_if(self.outline != Outline::None, "outline", &self.outline)
            .field_if(self.light.is_some(), "light", &self.light)
            .field_if(self.burn.is_some(), "burn", &self.burn)
            .field_if(self.rubs, "rubs", &self.rubs)
            .field_if(self.on.is_some(), "layer", &self.on.as_ref().map(|on| &on.layer.0))
            .field_if(own != Own::default(), "own", &own)
            .field_if(self.tied.is_some(), "group", &self.tied.as_ref().map(|group| &group.0))
            .field_if(self.high.is_some(), "high", &self.high);
        self.mark.fields(&mut o);
        o.field_if(!self.place.is_identity(), "place", &self.place).field("body", &self.body);
    }
}

impl FromJson for Item {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let (medium, colour) = f.req::<StoredMedium>("medium")?.with(f.opt("colour")?);
        let own = f.or("own", Own::default())?;
        Ok(Self {
            meta: f.req("meta")?,
            medium,
            size: f.or("size", Size::default())?,
            dash: f.or("dash", Dash::Solid)?,
            colour,
            opacity: f.or("opacity", Opacity::FULL)?,
            outline: f.or("outline", Outline::None)?,
            light: f.opt("light")?,
            burn: f.opt("burn")?,
            rubs: f.or("rubs", false)?,
            on: f.opt("layer")?.map(|id| Layered { layer: LayerId(id), own }),
            tied: f.opt("group")?.map(GroupId),
            high: f.opt("high")?,
            mark: Mark::of(&f)?,
            stood: false,
            veil: None,
            place: f.or("place", Place::IDENTITY)?,
            body: f.req("body")?,
        })
    }
}

/// `[a, b, tx, ty]`.
impl ToJson for Place {
    fn write(&self, out: &mut Out) {
        <[f64; 4]>::from(*self).write(out);
    }
}

impl FromJson for Place {
    fn read(v: &Value) -> Result<Self, Error> {
        <[f64; 4]>::read(v).map(Self::from)
    }
}

/// `[x, y, pressure, tilt_deg, t_ms]`, and `toward_deg` where it is not 0.
impl ToJson for Sample {
    fn write(&self, out: &mut Out) {
        let [x, y, pressure, tilt, t] = <[f64; 5]>::from(*self);
        if self.toward_deg == 0.0 {
            [x, y, pressure, tilt, t].write(out);
        } else {
            [x, y, pressure, tilt, t, self.toward_deg].write(out);
        }
    }
}

impl FromJson for Sample {
    fn read(v: &Value) -> Result<Self, Error> {
        if v.as_array().is_some_and(|all| all.len() == 6) {
            let [x, y, pressure, tilt, t, toward_deg] = FromJson::read(v)?;
            return Ok(Self { toward_deg, ..Self::from([x, y, pressure, tilt, t]) });
        }
        <[f64; 5]>::read(v).map(Self::from)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum BodyKind {
    Stroke,
    Line,
    Construction,
    Path,
    Hatch,
    Note,
    Dimension,
    Image,
    View,
    /// A hatch as an earlier book named it: read, never written.
    Fill,
}
names!(BodyKind {
    Stroke: "stroke",
    Line: "line",
    Construction: "construction",
    Path: "path",
    Hatch: "hatch",
    Note: "note",
    Dimension: "dimension",
    Image: "image",
    View: "view",
    Fill: "fill",
});

impl ToJson for Body {
    fn write(&self, out: &mut Out) {
        let mut o = out.obj();
        match self {
            Body::Stroke(s) => stroke(o.field("kind", &BodyKind::Stroke), s),
            Body::Line(l) => o
                .field("kind", &BodyKind::Line)
                .field("vertices", &l.vertices)
                .field_if(l.closed, "closed", &l.closed)
                .field("scale", &l.scale),
            Body::Construction(c) => o
                .field("kind", &BodyKind::Construction)
                .field("at", &c.at)
                .field("along", &c.along)
                .field_if(c.both, "both", &c.both),
            Body::Path(p) => {
                o.field("kind", &BodyKind::Path)
                    .field("start", &p.path.start())
                    .field("spans", &p.path.spans().collect::<Vec<_>>())
                    .field("scale", &p.scale);
                o.field_if(p.corner, "corner", &p.corner);
                if let Some(circle) = p.path.circle() {
                    o.field("circle_radius", &circle.radius());
                }
                if let Some((names, next)) = p.names.written() {
                    o.field("names", &names.to_vec()).field("next_name", &next);
                }
                &mut o
            }
            Body::Hatch(h) => {
                o.field("kind", &BodyKind::Hatch);
                match &h.fill {
                    Fill::Pattern(p) => o.field("pattern", p),
                    Fill::Section(s) => o.field("section", s),
                    Fill::Paper(c) => o.field("paper", &c.texture).field_if(!c.torn.is_empty(), "torn", &c.torn),
                    Fill::Tape(t) => o.field("tape", t),
                    Fill::Screen(p) => o.field("screen", &p.tone.map_or(Vec::new(), |t| t.to_vec())),
                };
                o.field("boundary", &h.boundary)
                    .field_if(!h.holes.is_empty(), "holes", &h.holes)
                    .field_if(!h.spans.is_empty(), "spans", &h.spans)
                    .field("scale", &h.scale)
            }
            Body::Note(n) => o
                .field("kind", &BodyKind::Note)
                .field("text", &n.text)
                .field("at", &n.at)
                .field("em", &n.em)
                .field("extent", &n.extent)
                .field_if(n.sticky.is_some(), "sticky", &n.sticky)
                .field_if(n.lettered, "lettered", &n.lettered)
                .field_if(n.typed, "typed", &n.typed),
            Body::Dimension(d) => {
                let along = match d.kind {
                    DimensionKind::Linear(along) | DimensionKind::Level(along) => Some(along),
                    _ => None,
                };
                let measures = match d.kind {
                    DimensionKind::Level(_) => Some("level"),
                    DimensionKind::Leader => Some("leader"),
                    kind => MEASURES.iter().find(|(_, k)| *k == kind).map(|(name, _)| *name),
                };
                o.field("kind", &BodyKind::Dimension)
                    .field_if(measures.is_some(), "measures", &measures)
                    .field("a", &d.a)
                    .field("b", &d.b)
                    .field_if(d.c.is_some(), "c", &d.c)
                    .field_if(along.is_some(), "along", &along)
                    .field_if(d.at.is_some(), "at", &d.at)
                    .field_if(d.on[0].is_some(), "a_on", &d.on[0].clone().map(Ref::On))
                    .field_if(d.on[1].is_some(), "b_on", &d.on[1].clone().map(Ref::On))
                    .field_if(d.on[2].is_some(), "c_on", &d.on[2].clone().map(Ref::On))
                    .field_if(d.through.is_some(), "through", &d.through.as_ref().map(|view| &view.0))
                    .field_if(d.unresolved, "unresolved", &d.unresolved)
                    .field_if(!d.text.is_empty(), "text", &d.text)
                    .field_if(d.number != Number::Typed, "number", &d.number)
                    .field("em", &d.em)
                    .field("scale", &d.scale)
            }
            Body::Image(i) => {
                o.field("kind", &BodyKind::Image).field("hash", &i.hash).field("w", &i.w).field("h", &i.h)
            }
            Body::View(v) => {
                let without: Vec<&String> = v.without.iter().map(|l| &l.0).collect();
                o.field("kind", &BodyKind::View)
                    .field("of", &v.of.0)
                    .field("scale", &v.scale)
                    .field_if(!without.is_empty(), "without", &without)
                    .field_if(v.within.is_some(), "within", &v.within)
                    .field_if(v.copy, "copy", &v.copy)
                    .field_if(v.mirrored, "mirrored", &v.mirrored)
                    .field_if(v.fit.kind.is_some(), "type", &v.fit.kind)
                    .field_if(!v.fit.values.0.is_empty(), "values", &v.fit.values)
                    .field_if(v.titled, "titled", &v.titled)
            }
        };
    }
}

/// A path's span: `{"to": [x, y]}` straight; an arc adds its `"center"` and `"ccw"`, a free curve what it follows.
impl ToJson for Span {
    fn write(&self, out: &mut Out) {
        let mut o = out.obj();
        match self {
            Span::Line { to } => o.field("to", to),
            Span::Arc { center, to, ccw } => o.field("to", to).field("center", center).field("ccw", ccw),
            Span::Free { way, to } => write_way(o.field("to", to), way),
        };
    }
}

impl FromJson for Span {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let to = f.req("to")?;
        if let Some(way) = read_way(&f)? {
            return Ok(Span::Free { way, to });
        }
        Ok(match f.opt("center")? {
            None => Span::Line { to },
            Some(center) => Span::Arc { center, to, ccw: f.req("ccw")? },
        })
    }
}

/// A path from its start and spans, each checked as a curve to the model's resolution; a refusal names its span.
fn read_path(f: &Fields) -> Result<path::Path, Error> {
    let spans: Vec<Span> = f.req("spans")?;
    if spans.is_empty() {
        return Err(Error::new("a path needs a span").in_field("spans"));
    }
    let start = f.req("start")?;
    let path = path::Path::new(start, &spans, Tol::RESOLUTION).map_err(|r| {
        let why = match r.why {
            Refusal::OutOfSpace => "outside model space",
            Refusal::Degenerate => "no longer than the resolution",
            Refusal::OffCircle => "its end is off its circle",
        };
        Error::new(why).in_element(r.span).in_field("spans")
    })?;
    let Some(radius) = f.opt("circle_radius")? else { return Ok(path) };
    let error = || Error::new("circle radius and spans must describe the same full circle").in_field("circle_radius");
    let [Span::Arc { center, .. }, Span::Arc { .. }] = spans.as_slice() else { return Err(error()) };
    let circle = Circle::new(*center, radius, Tol::RESOLUTION).map_err(|_| error())?;
    let full = path::Path::from_circle(circle, Tol::RESOLUTION).map_err(|_| error())?;
    if full.start() != start || !full.spans().eq(spans) {
        return Err(error());
    }
    Ok(full)
}

fn stroke<'o, 'a>(o: &'o mut Obj<'a>, s: &Stroke) -> &'o mut Obj<'a> {
    o.field("pressure", &s.pressure)
        .field("scale", &s.scale)
        .field("samples", &samples::Samples(&s.samples))
        .field_if(!s.guide.is_hand(), "guide", &s.guide)
        .field_if(!s.turns.is_empty(), "turns", &s.turns)
        .field_if(s.edge_ink.is_some(), "edge_ink", &s.edge_ink)
        .field_if(s.stabilization.is_some(), "stabilization", &s.stabilization)
        .field_if(s.began.is_some(), "began", &s.began)
        .field_if(!s.kept.is_empty(), "kept", &s.kept)
}

impl ToJson for GuideTurn {
    fn write(&self, out: &mut Out) {
        out.obj().field("from", &self.from).field("guide", &self.guide);
    }
}

impl FromJson for GuideTurn {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Self { from: f.req("from")?, guide: f.req("guide")? })
    }
}

impl ToJson for EdgeInk {
    fn write(&self, out: &mut Out) {
        out.obj().field("alignment", &self.alignment).field_if(self.inset, "inset", &self.inset);
    }
}

impl FromJson for EdgeInk {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Self { alignment: f.req("alignment")?, inset: f.or("inset", false)? })
    }
}

/// The scale of a body: above zero, as an edit has it. A length divided by any other never ends, or draws backwards.
fn scale(f: &Fields) -> Result<f64, Error> {
    f.req("scale")
        .and_then(|k| if k > 0.0 { Ok(k) } else { Err(Error::new("a scale is above zero").in_field("scale")) })
}

impl FromJson for Body {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(match f.req("kind")? {
            BodyKind::Stroke => Body::Stroke(Stroke {
                pressure: f.req("pressure")?,
                scale: scale(&f)?,
                samples: f.need("samples").and_then(|v| samples::read(v).map_err(|e| e.in_field("samples")))?,
                guide: f.or("guide", Guide::Hand)?,
                turns: f.or("turns", Vec::new())?,
                edge_ink: f.opt("edge_ink")?,
                stabilization: f.opt("stabilization")?,
                began: f.opt("began")?,
                kept: f.or("kept", Vec::new())?,
            }),
            BodyKind::Line => {
                Body::Line(Line { vertices: f.req("vertices")?, closed: f.or("closed", false)?, scale: scale(&f)? })
            }
            BodyKind::Path => {
                let mut p = Path { corner: f.or("corner", false)?, ..Path::new(read_path(&f)?, scale(&f)?) };
                if let Some(names) = f.opt("names")? {
                    let own = SpanNames::read(names, f.req("next_name")?, p.count());
                    p.names = own.ok_or_else(|| Error::new("each span needs a name of its own").in_field("names"))?;
                }
                Body::Path(p)
            }
            BodyKind::Hatch | BodyKind::Fill => Body::Hatch(Hatch {
                fill: match (f.opt("section")?, f.opt("paper")?, f.opt::<Vec<Point2>>("screen")?) {
                    _ if f.opt::<Tape>("tape")?.is_some() => Fill::Tape(f.req("tape")?),
                    (Some(section), ..) => Fill::Section(section),
                    (None, None, Some(run)) => Fill::Screen(match run[..] {
                        [] => Pulled::default(),
                        [from, to] => Pulled { tone: Some([from, to]) },
                        _ => return Err(Error::new("a tone runs from one point to another").in_field("screen")),
                    }),
                    (None, Some(texture), _) => Fill::Paper(Cutout { texture, torn: f.or("torn", Vec::new())? }),
                    (None, None, None) => Fill::Pattern(f.req("pattern")?),
                },
                boundary: f.req("boundary")?,
                holes: f.or("holes", Vec::new())?,
                spans: f.or("spans", Vec::new())?,
                scale: scale(&f)?,
            }),
            BodyKind::Construction => Body::Construction(Construction {
                at: f.req("at")?,
                along: f.req("along")?,
                both: f.or("both", false)?,
            }),
            BodyKind::Note => Body::Note(Note {
                text: f.req("text")?,
                at: f.req("at")?,
                em: f.req("em")?,
                extent: f.req("extent")?,
                sticky: f.opt("sticky")?,
                lettered: f.or("lettered", false)?,
                typed: f.or("typed", false)?,
            }),
            BodyKind::Dimension => {
                Body::Dimension(Dimension {
                    // A fixed direction makes it linear; an earlier book's (G4) is aligned, its number typed.
                    kind: match f.opt::<String>("measures")? {
                        None => f.opt("along")?.map_or(DimensionKind::Aligned, DimensionKind::Linear),
                        Some(m) if m == "level" => DimensionKind::Level(f.req("along")?),
                        Some(m) if m == "leader" => DimensionKind::Leader,
                        Some(m) => MEASURES.iter().find(|(name, _)| *name == m).map(|(_, k)| *k).ok_or_else(|| {
                            Error::new("one of angle, radius, diameter, arc_length, level, leader").in_field("measures")
                        })?,
                    },
                    a: f.req("a")?,
                    b: f.req("b")?,
                    c: f.opt("c")?,
                    at: f.opt("at")?,
                    on: Box::new([construction(&f, "a_on")?, construction(&f, "b_on")?, construction(&f, "c_on")?]),
                    through: f.opt("through")?.map(ItemId),
                    unresolved: f.or("unresolved", false)?,
                    text: f.or("text", String::new())?,
                    number: f.or("number", Number::Typed)?,
                    em: f.req("em")?,
                    scale: scale(&f)?,
                })
            }
            BodyKind::Image => Body::Image(Image { hash: f.req("hash")?, w: f.req("w")?, h: f.req("h")? }),
            BodyKind::View => {
                let without = f.or("without", Vec::new())?.into_iter().map(LayerId).collect();
                let view = View {
                    of: SheetId(f.req("of")?),
                    scale: scale(&f)?,
                    without,
                    within: f.opt("within")?,
                    copy: f.or("copy", false)?,
                    mirrored: f.or("mirrored", false)?,
                    fit: Fit { kind: f.opt("type")?, values: f.or("values", Values::default())? },
                    titled: f.or("titled", false)?,
                    // A drawing says it, and no view does.
                    apart: false,
                };
                if view.within.is_some_and(|r| !r.is_open()) {
                    return Err(Error::new("[least x, least y, most x, most y]").in_field("within"));
                }
                Body::View(view)
            }
        })
    }
}

/// A dimension point's construction: a reference that is one, never a bare point.
fn construction(f: &Fields, key: &str) -> Result<Option<On<CurveRef>>, Error> {
    match f.opt(key)? {
        None => Ok(None),
        Some(Ref::On(on)) => Ok(Some(on)),
        Some(Ref::At(_)) => Err(Error::new("a construction, not a point").in_field(key)),
    }
}

#[derive(Clone, Copy, PartialEq)]
enum GuideBy {
    Hand,
    Ruler,
    Compass,
    Template,
}
names!(GuideBy { Hand: "hand", Ruler: "ruler", Compass: "compass", Template: "template" });

impl ToJson for Guide {
    fn write(&self, out: &mut Out) {
        let mut o = out.obj();
        match self {
            Guide::Hand => o.field("by", &GuideBy::Hand),
            Guide::Ruler { a, b } => o.field("by", &GuideBy::Ruler).field("a", a).field("b", b),
            Guide::Compass { centre, radius } => {
                o.field("by", &GuideBy::Compass).field("centre", centre).field("radius", radius)
            }
            Guide::Template { hole, centre, axis, size } => o
                .field("by", &GuideBy::Template)
                .field("hole", hole)
                .field("centre", centre)
                .field("axis", axis)
                .field("size", size),
        };
    }
}

impl FromJson for Guide {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(match f.req("by")? {
            GuideBy::Hand => Guide::Hand,
            GuideBy::Ruler => Guide::Ruler { a: f.req("a")?, b: f.req("b")? },
            GuideBy::Compass => Guide::Compass { centre: f.req("centre")?, radius: f.req("radius")? },
            GuideBy::Template => Guide::Template {
                hole: f.req("hole")?,
                centre: f.req("centre")?,
                axis: f.req("axis")?,
                size: f.req("size")?,
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json;
    use crate::model::{Hole, Sticky};
    use crate::{Point2, Point3, Vec2, Vec3};

    fn again<T: ToJson + FromJson + PartialEq + std::fmt::Debug>(v: T) {
        let text = json::to_string(&v);
        assert_eq!(json::from_str::<T>(&text), Ok(v), "{text}");
    }

    #[test]
    fn every_choice_reads_back_as_written() {
        let p = |x, y| Point2::new(x, y);
        again(Guide::Hand);
        again(Guide::Ruler { a: p(0.0, 0.0), b: p(1.0, 2.0) });
        again(Guide::Compass { centre: p(3.0, 4.0), radius: 5.0 });
        again(Guide::Template {
            hole: Hole::Ellipse,
            centre: p(3.0, 4.0),
            axis: Vec2::new(0.0, 1.0),
            size: Vec2::new(12.0, 6.9),
        });
        again(GuideTurn { from: 7, guide: Guide::Ruler { a: p(0.0, 0.0), b: p(1.0, 2.0) } });
        again(Frame::plan(Point3::new(1.0, 2.0, 3.0)));
        let cam = Frame::Camera {
            eye: Point3::new(0.0, -5.0, 2.0),
            forward: Vec3::new(0.0, 1.0, 0.0),
            up: Vec3::new(0.0, 0.0, 1.0),
            half_height: 0.5,
            shift: 0.0,
        };
        again(cam);
        again(Anchor::PAGE);
        again(Anchor::Page { scale: Some(50.0) });
        again(Anchor::View { view: "plan".into(), frame: cam });
        again(Anchor::DrawingSheet { sheet: "A1".into() });
        again(Anchor::Table { table: "doors".into(), cells: "B2:C4".into() });
        again(Body::Line(Line { vertices: vec![p(0.0, 0.0), p(1.0, 0.0)], closed: true, scale: 0.5 }));
        let plain = Dimension::new(p(0.0, 0.0), p(3.0, 4.0), "5.00".into(), 2.0, 0.5);
        again(Body::Dimension(plain.clone()));
        again(Body::Dimension(Dimension { text: String::new(), ..plain.clone() }));
        let kind = DimensionKind::Linear(Vec2::new(0.6, 0.8));
        again(Body::Dimension(Dimension { kind, at: Some(p(9.0, -1.0)), number: Number::Plain, ..plain.clone() }));
        for kind in MEASURES.map(|(_, k)| k) {
            let c = kind.three().then(|| p(-4.0, 3.0));
            again(Body::Dimension(Dimension {
                kind,
                c,
                at: Some(p(1.0, 9.0)),
                number: Number::Plain,
                ..plain.clone()
            }));
        }
        again(Body::Note(Note {
            text: "a\nb".into(),
            at: p(1.0, 1.0),
            em: 4.0,
            extent: Vec2::new(2.0, 2.6),
            sticky: Some(Sticky::Mint),
            lettered: false,
            typed: false,
        }));
        for tone in [None, Some([p(0.0, 1.0), p(4.0, 1.0)])] {
            let ring = [p(0.0, 0.0), p(4.0, 0.0), p(4.0, 3.0)].map(|p| (p, false)).to_vec();
            again(Body::Hatch(crate::screen::print(vec![ring], Pulled { tone }, 0.3)));
        }
        again(Body::Note(Note::typed("Dear Sir,\nno.".into(), p(1.0, 1.0), 5.0)));
        again(Body::Note(Note::label("Hall\n12.5 m²".into(), p(1.0, 1.0), 5.0)));
        again(Body::Image(crate::model::Image { hash: "0f".repeat(32), w: 1280, h: 720 }));
        again(Body::View(View {
            of: SheetId("plan".into()),
            scale: 50.0,
            without: vec![],
            within: None,
            copy: false,
            mirrored: false,
            fit: Fit { kind: Some("800".into()), values: Values(vec![("width".into(), 820.5)]) },
            titled: true,
            apart: false,
        }));
    }

    #[test]
    fn a_choice_without_its_field_is_refused_and_named() {
        let e = |text: &str| json::from_str::<Body>(text).unwrap_err().to_string();
        assert_eq!(
            json::from_str::<Guide>(r#"{"by":"ruler","a":[0,0]}"#).unwrap_err().to_string(),
            "missing field `b`"
        );
        assert_eq!(e(r#"{"kind":"line","scale":1}"#), "missing field `vertices`");
        assert_eq!(e(r#"{"kind":"line","scale":-1,"vertices":[]}"#), "scale: a scale is above zero");
        assert_eq!(
            e(r#"{"kind":"line","scale":1,"vertices":[[0,0],[1]]}"#),
            "vertices[1]: expected 2 numbers, found 1"
        );
        assert!(e(r#"{"kind":"blob"}"#).starts_with("kind: unknown name `blob`"));
        assert!(json::from_str::<Anchor>(r#"{"on":"nowhere"}"#).is_err());
    }
}
