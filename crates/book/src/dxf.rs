//! A drawing saved as DXF, the exchange format of drawing programs (D2), so that another program opens it in
//! millimetres at true size. The format is the one of 2000 (AC1015): the oldest that states its unit.
//!
//! A figure lies in the file's model at true size. A page is the file's paper: each figure it shows lies once in the
//! model, side by side, and each placed view is a window onto its figure at 1:N. A page with a scale of its own is
//! drawn in the model too, and one window shows all of it. So a length measured in the model is the real one.
//!
//! A path is one polyline whose arcs are kept as arcs, a circle is a circle, and text is text, its height the
//! capitals'. What lies on a layer goes on that layer, whose look the file keeps; every other kind of thing has a layer
//! of its own. What the format or this writer cannot carry is listed with
//! its item, never dropped in silence. Numbers read back to the same bits, and the bytes are the same on every
//! platform.

use crate::beside;
use crate::cache::Derived;
use crate::cut;
use crate::dimension;
use crate::family::{self, Values};
use crate::hatch;
use crate::hit::Bounds;
use crate::layer::{DrawnOn, LayerDef};
use crate::model::{
    Anchor, BASELINE, Body, Book, CAPITAL, Dimension, DimensionKind, Fill, Hatch, Item, ItemId, NOTE_LINE, Note, Place,
    Sheet, SheetId, Span, View,
};
use crate::outline::line_radius;
use crate::paint::{self, Geom, Part};
use crate::pen::{Colour, Dash, Opacity, Outline, Pen};
use crate::placed;
use crate::screen::Pulled;
use crate::veil;
use crate::{Point2, Vec2};
use file::{CONSTRUCTION, DIMENSIONS, FileLayer, HATCH, LINES, Out, Paper, STYLE, TEXT, VIEWS, Window};
use ludwig_math::area::arc_sweep;
use ludwig_math::num as maths;
use ludwig_math::tol::Tol;
use ludwig_plane::biarc;
use ludwig_plane::curve::Curve;
use ludwig_plane::path::{Path, Span as Course};
use std::fmt::Write;

mod colours;
pub mod drawing;
mod file;
mod path;
pub mod read;

/// A drawing as DXF.
#[derive(Clone, Debug, PartialEq)]
pub struct Dxf {
    /// The file, in the character set its header names (Windows 1252).
    pub bytes: Vec<u8>,
    /// What each item lost on the way, in paint order.
    pub lost: Vec<(ItemId, &'static str)>,
}

/// Why a sheet is not written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unwritten {
    /// Neither a figure in model mm nor paper.
    NoDrawing,
    /// Paper that covers the whole view, so it has no size.
    NoSize,
}

impl std::fmt::Display for Unwritten {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Unwritten::NoDrawing => "this sheet is neither a figure nor paper: it has no size in mm",
            Unwritten::NoSize => "this sheet has no paper size",
        })
    }
}

/// What a hatch loses beside its lines.
const OUTLINE: &str = "a hatch's dots or outline";

/// What `item`, drawn with `pen`, looks like beyond the lines, areas and words a file has.
fn beyond(item: &Item, pen: Pen) -> Option<&'static str> {
    match &item.body {
        Body::Hatch(Hatch { fill: Fill::Paper(_), .. }) => Some("paper's grain and torn edge, kept as an area"),
        Body::Hatch(Hatch { fill: Fill::Screen(Pulled { tone: Some(_) }), .. }) => {
            Some("a print's dots, kept as an area")
        }
        _ if pen.light.is_some() => Some("a light, kept as its line"),
        _ if pen.burn.is_some() => Some("a laser's job, which the file for the laser has"),
        _ => None,
    }
}
/// What a window shows past its figure on every side, in paper mm: more than half the widest line the format has.
const EDGE: f64 = 2.0;
/// Figures lie at whole steps of this from their own coordinates, in mm.
const STEP: f64 = 1000.0;
/// Line weights the format knows, in hundredths of a mm.
const WEIGHTS: [u16; 24] =
    [0, 5, 9, 13, 15, 18, 20, 25, 30, 35, 40, 50, 53, 60, 70, 80, 90, 100, 106, 120, 140, 158, 200, 211];

/// `sheet`, a figure or a page of `book`, as DXF.
pub fn dxf(book: &Book, sheet: &Sheet) -> Result<Dxf, Unwritten> {
    if placed::is_figure(sheet) {
        let blocks = blocks(book, sheet.live());
        let beside = beside::items(book, sheet);
        let all = sheet.live().chain(blocks.iter().flat_map(|b| b.live())).chain(&beside);
        let mut draw = Draw::new(book, all, true);
        for item in sheet.live() {
            draw.item(item, &Place::IDENTITY, true);
        }
        for item in &beside {
            draw.item(item, &Place::IDENTITY, true);
        }
        // The format wants a sheet of paper in every file, so an empty one.
        let paper = Paper { name: "Layout1".into(), size: Vec2::new(210.0, 297.0), first: false };
        return Ok(Dxf {
            bytes: draw.out.finish(&paper, crate::nib::shown_at(book, sheet).unwrap_or(crate::scale::USUAL)),
            lost: draw.lost,
        });
    }
    if sheet.head.anchor.paper_per_unit() != Some(1.0) {
        return Err(Unwritten::NoDrawing);
    }
    let rect = sheet.head.rect.ok_or(Unwritten::NoSize)?;
    let (size, corner) = (rect.max - rect.min, Place::translate(rect.min.to_vec() * -1.0));
    let mut draw = if let Anchor::Page { scale: Some(n) } = sheet.head.anchor
        && n != 1.0
    {
        let mut draw = Draw::new(book, shown(book, sheet), false);
        let real = Place { a: n, b: 0.0, t: Vec2::ZERO }.after(&corner);
        for item in shown(book, sheet) {
            draw.item(item, &real, false);
        }
        let middle = size * 0.5;
        draw.out.paper = true;
        for item in &beside::items(book, sheet) {
            draw.item(item, &corner, false);
        }
        let (at, onto) = (Point2::ORIGIN + middle, Point2::ORIGIN + middle * n);
        draw.out.window(&Window { at, size, onto, scale: n, turn: 0.0, without: vec![] });
        draw
    } else {
        let behind = behind(book, sheet);
        let drawn = || behind.iter().flat_map(|b| b.figure.live());
        let blocks = blocks(book, drawn());
        let beside: Vec<Vec<Item>> = behind.iter().map(|b| beside::of_figure(book, b.figure, Some(b.scale))).collect();
        let all = shown(book, sheet).chain(drawn()).chain(blocks.iter().flat_map(|b| b.live()));
        let all = all.chain(beside.iter().flatten());
        let mut draw = Draw { behind: true, ..Draw::new(book, all, false) };
        for (b, beside) in behind.iter().zip(&beside) {
            for item in b.figure.live().filter(in_model) {
                draw.item(item, &Place::translate(b.shift), true);
            }
            for item in beside {
                draw.item(item, &Place::translate(b.shift), true);
            }
        }
        draw.out.paper = true;
        for item in shown(book, sheet).chain(&beside::items(book, sheet)) {
            match placed::onto(item) {
                Some(onto) => draw.view(book, item, &corner, &corner.after(&onto.place), &behind),
                None => draw.item(item, &corner, false),
            }
        }
        draw
    };
    // A window has its layers' colours in this format, so the file says what was drawn, not how it prints.
    let on = book.drawn_on(&sheet.id());
    if on.print.is_some() {
        for item in shown(book, sheet) {
            if Derived::on(book, on, item).parts != Derived::on(book, DrawnOn { print: None, ..on }, item).parts {
                draw.lose(item, "the colours of the sheet's print look: the file has those drawn");
            }
        }
    }
    let paper = Paper { name: layout_name(&sheet.head.name), size, first: true };
    Ok(Dxf { bytes: draw.out.finish(&paper, 1.0), lost: draw.lost })
}

/// What a page shows of its own: what lies on a hidden layer is not on it.
fn shown<'a>(book: &'a Book, page: &'a Sheet) -> impl Iterator<Item = &'a Item> {
    page.live().filter(|i| !book.hides(page.head.left_out(), i))
}

/// Whether it lies in the model behind a page: a hatch's lines do not, as their spacing belongs to the paper.
fn in_model(item: &&Item) -> bool {
    match &item.body {
        Body::Path(_) | Body::View(_) => true,
        Body::Hatch(h) => matches!(item.outline, Outline::Alone(_)) || hatch::families(h).is_empty(),
        _ => false,
    }
}

/// The blocks whose copies lie among `items`, and in one another, each once.
fn blocks<'a>(book: &'a Book, items: impl Iterator<Item = &'a Item>) -> Vec<&'a Sheet> {
    let mut all: Vec<&Sheet> = Vec::new();
    let add = |all: &mut Vec<&'a Sheet>, item: &Item| {
        if let Some(block) = placed::figure(book, item).filter(|b| all.iter().all(|a| a.id() != b.id())) {
            all.push(block);
        }
    };
    items.for_each(|item| add(&mut all, item));
    let mut next = 0;
    while let Some(block) = all.get(next).copied() {
        block.live().filter(placed::drawn).for_each(|item| add(&mut all, item));
        next += 1;
    }
    all
}

/// A figure as it lies in the model behind a page.
struct Behind<'a> {
    figure: &'a Sheet,
    extent: Bounds,
    /// The largest N it is shown at.
    scale: f64,
    /// From its own coordinates to where it lies.
    shift: Vec2,
}

/// The figures a page shows, each once, in a row and so far apart that no window onto one, turned any way, reaches
/// another. The first keeps its own coordinates.
fn behind<'a>(book: &'a Book, page: &Sheet) -> Vec<Behind<'a>> {
    let mut all: Vec<Behind> = Vec::new();
    for item in page.live() {
        let (Some(figure), Some(scale)) = (placed::figure(book, item), placed::scale(item)) else { continue };
        let had = all.iter_mut().find(|b| b.figure.id() == figure.id());
        if had.as_ref().is_some_and(|b| b.scale >= scale) {
            continue;
        }
        let Some(extent) = placed::extent(book, figure, &Default::default(), Some(scale)) else { continue };
        match had {
            Some(b) => (b.scale, b.extent) = (scale, extent),
            None => all.push(Behind { figure, extent, scale, shift: Vec2::ZERO }),
        }
    }
    let mut taken: Option<f64> = None;
    for b in &mut all {
        let half = (b.extent.max - b.extent.min) * 0.5;
        let middle = b.extent.min.x + half.x;
        // A window's half sides are at most the figure's half diagonal and the edge, so its corners are no farther.
        let reach = std::f64::consts::SQRT_2 * (half.length() + EDGE * b.scale);
        if let Some(end) = taken {
            b.shift.x = ((end + reach - middle) / STEP).ceil() * STEP;
        }
        taken = Some(middle + b.shift.x + reach);
    }
    all
}

/// The sheet's name as the format takes it: without the marks it keeps for itself, and never the model's.
fn layout_name(name: &str) -> String {
    let name = kept_name(name);
    if name.is_empty() || name.eq_ignore_ascii_case("model") { "Page".into() } else { name }
}

fn kept_name(name: &str) -> String {
    // A match, not `str::contains`: a second caller of that links its searcher into the pad, 5 KB.
    let kept = |c| matches!(c, '<' | '>' | '/' | '\\' | '"' | ':' | ';' | '?' | '*' | '|' | '=' | ',' | '`');
    let name: String = name.chars().map(|c| if kept(c) { '-' } else { c }).collect();
    plain(name.trim())
}

/// The weight the format knows that is nearest to one in hundredths of a mm.
fn nearest(weight: f64) -> u16 {
    let off = |w: u16| (f64::from(w) - weight).abs();
    WEIGHTS.into_iter().min_by(|&a, &b| off(a).total_cmp(&off(b))).unwrap_or(25)
}

/// The name of a dash's line type.
fn line_type(dash: Dash) -> String {
    let usual = match dash.usual() {
        Dash::Dashed => "DASHED",
        Dash::Dotted => "DOTTED",
        Dash::DashDot => "DASHDOT",
        _ => "CONTINUOUS",
    };
    match dash {
        Dash::Own { line, gap, .. } => format!("{usual}-{line}-{gap}"),
        // Its pieces and gaps in turn, in hundredths as the others'.
        Dash::Made(_) => crate::dash::sample(dash)
            .iter()
            .fold("MADE".to_owned(), |name, l| format!("{name}-{}", (l * 100.0).round() as i32)),
        _ => usual.to_owned(),
    }
}

/// The dash that [`line_type`] calls so, where it has lengths of its own.
fn own_type(name: &str) -> Option<Dash> {
    let mut words = name.split('-');
    if words.clone().next()?.eq_ignore_ascii_case("MADE") {
        return Dash::pieced(words.skip(1).map(|w| w.parse().ok()));
    }
    let usual = [Dash::Dashed, Dash::Dotted, Dash::DashDot];
    let usual = words.next().and_then(|n| usual.into_iter().find(|&d| line_type(d).eq_ignore_ascii_case(n)))?;
    let mut length = || words.next()?.parse::<u16>().ok().map(|l| f64::from(l) / 100.0);
    usual.with([length()?, length()?]).ok()
}

/// The colour the pen's ink has on white paper where only `part` of it shows.
fn paled(pen: Pen, part: f64) -> Colour {
    let ink = paint::colour(pen).0 >> 8;
    let pale = |shift: u32| (255.0 + (f64::from(ink >> shift & 0xff) - 255.0) * part).round() as u32;
    Colour(pale(16) << 16 | pale(8) << 8 | pale(0))
}

/// A line's text for the file: the signs of a drawing (°, Ø, ±, ², accents) as they are in its character set, the marks
/// for feet and inches and the thin space as plain ones, another character by its number, and what would start a code
/// escaped.
fn plain(text: &str) -> String {
    let coded = text.contains("%%");
    let mut out = String::new();
    for c in text.chars() {
        match c {
            '%' if coded => out.push_str("%%%"),
            '^' => out.push_str("^ "),
            ' '..='~' | '\u{a0}'..='\u{ff}' => out.push(c),
            '\t' | '\u{2009}' => out.push(' '),
            '′' => out.push('\''),
            '″' => out.push('"'),
            c if c.is_control() => {}
            c => {
                let mut units = [0; 2];
                for u in c.encode_utf16(&mut units) {
                    let _ = write!(out, "\\U+{u:04X}");
                }
            }
        }
    }
    out
}

/// A block as a copy has it. The format has no named values that other programs read, so each set of them that is used is a
/// plain block of its own.
type Cast = (SheetId, Values);

/// What is drawn, as it is written, and what is lost.
struct Draw<'a> {
    book: &'a Book,
    out: Out,
    /// The name in the file of each block that is in it, or is being drawn into it, at each set of values.
    named: Vec<(Cast, String)>,
    /// Whether it lies in the model behind a page, whose hatches are lines on the paper.
    behind: bool,
    lost: Vec<(ItemId, &'static str)>,
}

/// The layer a thing goes on and what it says of itself; what it does not say is its layer's.
#[derive(Clone)]
struct Look {
    layer: String,
    weight: bool,
    dash: bool,
    colour: Option<Option<Colour>>,
}

impl<'a> Draw<'a> {
    /// `items` are all that will be drawn: their layers are the file's. One hidden in the model is off there, but a
    /// page has its own word on what its views leave out.
    fn new<'i>(book: &'a Book, items: impl Iterator<Item = &'i Item>, model: bool) -> Self {
        let mut layers: Vec<FileLayer> = Vec::new();
        let items: Vec<&Item> = items.collect();
        // The windows' layer is never printed, and in a block 0 is the layer of its copy, so none of ours can be those.
        let copies = items.iter().any(|i| matches!(&i.body, Body::View(v) if v.copy));
        let kept = |name: &str| name.eq_ignore_ascii_case(VIEWS) || copies && name == "0";
        for item in items {
            let Some(layer) = book.layer_of(item) else { continue };
            if layers.iter().any(|l| l.id == layer.id()) {
                continue;
            }
            // Two sketches may each have a layer of that name: in the file they say whose it is.
            // A background is called as its sketch already.
            let of = layer.def.of.as_ref().filter(|_| layer.def.system.as_deref() != Some(placed::BEHIND));
            let of = of.and_then(|of| book.sheet(of)).map(|s| format!("{} ", s.head.name));
            let base = kept_name(&format!("{}{}", of.unwrap_or_default(), layer.def.name));
            let base = if base.is_empty() { "Layer".to_owned() } else { base };
            let mut name = base.clone();
            let mut n = 1;
            while layers.iter().any(|l| l.name.eq_ignore_ascii_case(&name)) || kept(&name) {
                n += 1;
                name = format!("{base}-{n}");
            }
            let def = LayerDef { hidden: model && layer.def.hidden, ..layer.def.clone() };
            layers.push(FileLayer { id: layer.id(), name, def });
        }
        Draw { book, out: Out::new(layers), named: Vec::new(), behind: false, lost: Vec::new() }
    }

    /// How `item` is drawn: on its layer, or on the one of its `kind`, where it says all that the layer does not.
    fn look(&mut self, item: &Item, kind: &str) -> Look {
        let pen = self.book.pen(item);
        if pen.colour.is_some_and(|c| !colours::exact(c)) {
            self.lose(item, "a colour, kept as the nearest one of the format");
        }
        let ruled = matches!(item.body, Body::Path(_));
        let on = item.on.as_ref().and_then(|on| Some((self.out.layers.iter().find(|l| l.id == on.layer)?, on.own)));
        if let Some((layer, own)) = on {
            // A sketch's layer gives no look, so what lies on it says all of its own.
            let all = !ruled || layer.def.of.is_some();
            let colour = (own.colour || layer.def.of.is_some()).then_some(pen.colour);
            return Look { layer: layer.name.clone(), weight: all || own.weight, dash: all || own.dash, colour };
        }
        // In a block this layer stands for the copy's.
        if self.out.in_block() {
            return Look { layer: "0".into(), weight: true, dash: true, colour: Some(pen.colour) };
        }
        // One of ours may have that name, and a look that is not this item's.
        let ours = self.out.layers.iter().find(|l| l.name.eq_ignore_ascii_case(kind)).map(|l| l.name.clone());
        let (dash, colour) = (!pen.dash.is_solid() || ours.is_some(), pen.colour.is_some() || ours.is_some());
        Look {
            layer: ours.unwrap_or_else(|| kind.to_owned()),
            weight: true,
            dash,
            colour: colour.then_some(pen.colour),
        }
    }

    fn lose(&mut self, item: &Item, what: &'static str) {
        self.lost.push((ItemId(item.meta.id.clone()), what));
    }

    /// An item where `base` puts its sheet. A figure's lines take their width on paper from their pen, and its hatches
    /// have no spacing until a view shows them; on a page both are as they were laid.
    fn item(&mut self, item: &Item, base: &Place, figure: bool) {
        // What the solids leave of a line on a view; one that no file has is told of once.
        if item.veil.is_some() && matches!(item.body, Body::Path(_)) {
            return veil::shown(item.clone()).iter().for_each(|item| self.item(item, base, figure));
        }
        let (pen, place) = (self.book.pen(item), base.after(&item.place));
        let wide = |laid: f64| {
            let scale = if figure { placed::PAPER } else { laid * item.place.scale() };
            2.0 * line_radius(pen.medium, pen.size, scale)
        };
        // Behind a page the view that shows it tells that.
        let told = figure && self.behind;
        if let Some(what) = beyond(item, pen).filter(|_| !told) {
            self.lose(item, what);
        }
        match &item.body {
            Body::Construction(c) => {
                let (look, c) = (self.look(item, CONSTRUCTION), c.placed(&place));
                let (kind, class) = if c.both { ("XLINE", "AcDbXline") } else { ("RAY", "AcDbRay") };
                self.out.endless = true;
                self.start(kind, &look, (pen.dash, 0.0));
                self.out.group(100, class);
                self.out.point(10, c.at);
                self.out.point(11, Point2::ORIGIN + c.along);
            }
            Body::Path(p) => {
                let look = self.look(item, LINES);
                let mut several = false;
                for layer in pen.dash.layers() {
                    let look = self.faint(item, &look, pen, layer.strong);
                    let Some(way) = layer.way(&p.path, wide(p.scale) / place.scale()) else { continue };
                    several |= self.path(&look, &way, &place, (layer.dash, wide(p.scale)));
                }
                if several {
                    self.lose(item, "the join of a path's free curves with the rest of it, kept as pieces end to end");
                }
            }
            Body::Note(n) => {
                let look = self.look(item, TEXT);
                self.note(&look, n, &place);
                if n.sticky.is_some() {
                    self.lose(item, "the paper of a sticky note");
                }
            }
            Body::Dimension(d) => {
                let look = self.look(item, DIMENSIONS);
                self.dimension(&look, &d.placed(&place), wide(d.scale));
                self.lose(
                    item,
                    match d.kind {
                        DimensionKind::Leader => "a leader, kept as its lines and its words",
                        DimensionKind::Level(_) => "a level mark, kept as its lines and its number",
                        _ => "a dimension, kept as its lines and its number",
                    },
                );
            }
            Body::Hatch(h) if let Outline::Alone(line) = pen.outline => {
                let mut look = self.look(item, HATCH);
                look.colour = Some(line);
                if line.is_some_and(|c| !colours::exact(c)) {
                    self.lose(item, "a colour, kept as the nearest one of the format");
                }
                for ring in rings(h) {
                    self.path(&look, &ring, &place, (Dash::Solid, wide(h.scale)));
                }
            }
            Body::Hatch(h) if hatch::families(h).is_empty() => {
                self.area(item, h, &place);
                if pen.outline != Outline::None && !told {
                    self.lose(item, OUTLINE);
                }
            }
            Body::Hatch(_) if figure => self.lose(item, "a hatch"),
            Body::Hatch(_) => self.hatches(item, paint::item(item, &[]), &[], base),
            Body::Stroke(_) | Body::Line(_) => self.lose(item, "ink"),
            Body::Image(_) => self.lose(item, "a picture"),
            Body::View(view) if view.copy => self.copy(item, view, base),
            Body::View(_) => self.lose(item, "a placed view"),
        }
    }

    /// A copy of a block, and before the first of them the block.
    fn copy(&mut self, item: &Item, view: &View, base: &Place) {
        let Some(block) = placed::figure(self.book, item) else {
            return self.lose(item, "a copy whose block is gone");
        };
        let shift = family::shift(block, &view.fit);
        let cast = (view.of.clone(), family::given(&shift, block));
        let known = self.named.iter().find(|(of, _)| *of == cast).map(|(_, name)| name.clone());
        // Two books merged can hold a block in itself, which no edit makes.
        if known.as_ref().is_some_and(|name| self.out.blocks.iter().all(|b| b.name != *name)) {
            return self.lose(item, "a copy of a block in itself");
        }
        let name = known.unwrap_or_else(|| {
            let mut kept = kept_name(&block.head.name);
            if kept.is_empty() {
                kept.push_str("Block");
            }
            // As its type is called, or by the values it has.
            match &view.fit.kind {
                _ if shift.is_empty() => {}
                Some(kind) if view.fit.values.0.is_empty() => kept = format!("{kept} {}", kept_name(kind)),
                _ => cast
                    .1
                    .0
                    .iter()
                    .for_each(|(name, is)| kept = format!("{kept} {} {}", kept_name(name), family::mm(*is))),
            }
            let taken = |name: &str| self.named.iter().any(|(_, n)| n.eq_ignore_ascii_case(name));
            let mut name = kept.clone();
            let mut n = 1;
            while taken(&name) {
                n += 1;
                name = format!("{kept}-{n}");
            }
            self.named.push((cast, name.clone()));
            Out::block(
                self,
                |d| &mut d.out,
                name.clone(),
                |d| {
                    let behind = d.behind;
                    for item in block.live().filter(placed::drawn).filter(|i| !behind || in_model(i)) {
                        d.item(&family::seen(item, &shift), &Place::IDENTITY, true);
                    }
                },
            );
            name
        });
        let (look, place, size) = (self.look(item, LINES), base.after(&item.place), 1.0 / view.scale);
        self.out.entity("INSERT", &look.layer);
        self.out.group(100, "AcDbBlockReference");
        self.out.group(2, name);
        self.out.point(10, place.apply(Point2::ORIGIN));
        self.out.real(41, if view.mirrored { -size } else { size });
        self.out.real(42, size);
        self.out.real(43, size);
        self.out.real(50, maths::atan2(place.b, place.a).to_degrees());
    }

    /// A placed view as a window onto its figure, which `onto` puts on the paper. A hatch's spacing belongs to the
    /// paper, so its lines lie there.
    fn view(&mut self, book: &Book, item: &Item, corner: &Place, onto: &Place, behind: &[Behind]) {
        let figure = placed::figure(book, item).map(Sheet::id);
        let (Some(b), Some(scale)) = (behind.iter().find(|b| Some(b.figure.id()) == figure), placed::scale(item))
        else {
            return self.lose(item, "a placed view with nothing to show");
        };
        let Body::View(view) = &item.body else { return };
        let on_paper = |b: Bounds| Bounds::of(b.ring().into_iter().map(|p| onto.apply(p)));
        let Some(mut seen) = on_paper(b.extent).map(|b| b.grow(EDGE)) else { return };
        if let Some(part) = view.within.and_then(|r| on_paper(Bounds { min: r.min, max: r.max })) {
            if !part.overlaps(&seen) {
                return self.lose(item, "a placed view with nothing to show");
            }
            if onto.a != 0.0 && onto.b != 0.0 {
                self.lose(item, "the edge of a turned view, straight in the file, which shows more at its corners");
            }
            seen = seen.within(&part);
        }
        let at = seen.min.lerp(seen.max, 0.5);
        let Some(middle) = onto.unapply(at) else { return };
        let turn = maths::atan2(onto.b, onto.a).to_degrees();
        let layers = &self.out.layers;
        let without = view.without.iter().filter_map(|id| layers.iter().position(|l| l.id == *id)).collect();
        self.out.window(&Window { at, size: seen.max - seen.min, onto: middle + b.shift, scale, turn, without });
        let (mut parts, mut told) = (Vec::new(), Vec::new());
        placed::each(book, view, item.place, &mut |shown| {
            let Body::Hatch(h) = &shown.body else { return told.extend(beyond(shown, shown.pen())) };
            told.extend(beyond(shown, shown.pen()));
            // Its line lies in the figure behind.
            if matches!(shown.outline, Outline::Alone(_)) {
                return;
            }
            // A solid area lies in the figure behind; one too fine for this scale is a frame here.
            if hatch::families(h).is_empty() {
                told.extend((shown.pen().outline != Outline::None).then_some(OUTLINE));
            } else if hatch::fault(h, shown.size).is_some() {
                told.push(OUTLINE);
            } else {
                parts.extend(paint::item(shown, &[]));
            }
        });
        let edge = placed::window(view, item.place);
        self.hatches(item, parts, edge.as_ref().map_or(&[], |e| e), corner);
        for (i, what) in told.iter().enumerate() {
            if !told[..i].contains(what) && !self.lost.contains(&(ItemId(item.meta.id.clone()), *what)) {
                self.lose(item, what);
            }
        }
    }

    /// A solid area, its outer ring and then what is cut out of it, arcs kept as arcs. The format of that year has no word for how
    /// much shows through, so a pale one has the colour it has on white paper.
    fn area(&mut self, item: &Item, hatch: &Hatch, place: &Place) {
        let (mut look, pen) = (self.look(item, HATCH), self.book.pen(item));
        if pen.opacity != Opacity::FULL {
            look.colour = Some(Some(paled(pen, f64::from(pen.opacity.alpha()) / 255.0)));
            self.lose(item, "how much shows through an area, kept as a paler colour");
        }
        // The format's outline of lines and arcs: a free curve in it is drawn with arcs.
        let bent = bent(hatch);
        if bent.is_some() {
            self.lose(item, "a free curve round an area, drawn as arcs that lie within 0.01 mm of it");
        }
        let rings = hatch::loops(bent.as_ref().unwrap_or(hatch));
        self.out.entity("HATCH", &look.layer);
        self.tint(&look);
        self.out.group(100, "AcDbHatch");
        self.out.point(10, Point2::ORIGIN);
        self.out.groups(&[(210, "0"), (220, "0"), (230, "1"), (2, "SOLID"), (70, "1"), (71, "0")]);
        self.out.group(91, rings.len());
        for (i, ring) in rings.iter().enumerate() {
            let bulge = |k: usize| match ring.spans.and_then(|s| s.get(k)) {
                Some(&Span::Arc { center, ccw }) => {
                    let to = ring.vertices[(k + 1) % ring.vertices.len()];
                    let quarter = arc_sweep(ring.vertices[k], to, center, ccw) / 4.0;
                    maths::sin(quarter) / maths::cos(quarter)
                }
                _ => 0.0,
            };
            let corners: Vec<(Point2, f64)> = ring.vertices.iter().enumerate().map(|(k, &at)| (at, bulge(k))).collect();
            // An outline given as a polyline: the outermost, or one inside it.
            self.out.group(92, if i == 0 { 1 | 2 } else { 16 | 2 });
            let bent = corners.iter().any(|c| c.1 != 0.0);
            self.out.group(72, u8::from(bent));
            self.out.group(73, 1);
            self.out.group(93, corners.len());
            for (at, bulge) in corners {
                self.out.flat(10, place.apply(at));
                if bent {
                    self.out.real(42, bulge);
                }
            }
            self.out.group(97, 0);
        }
        // Every second ring is cut out, as our painter has it.
        self.out.groups(&[(75, "0"), (76, "1"), (98, "0")]);
    }

    /// The lines of hatches, their `parts` as they lie on the sheet, within `edge` where it has corners.
    fn hatches(&mut self, item: &Item, parts: Vec<Part>, edge: &[Point2], base: &Place) {
        let (mut lines, mut fills) = (false, false);
        let look = self.look(item, HATCH);
        for part in parts {
            match part.geom {
                // A solid area is written where it lies.
                Geom::Path { .. } | Geom::Rings(_) => {}
                Geom::Lines { segs, width } => {
                    lines = true;
                    let shown = |s| if edge.is_empty() { Some(s) } else { cut::inside(&cut::Ring(edge), s) };
                    for s in segs.into_iter().filter_map(shown) {
                        self.line(&look, s.map(|p| base.apply(p)), width);
                    }
                }
                _ => fills = true,
            }
        }
        if lines {
            self.lose(item, "a hatch, kept as its lines");
        }
        if fills {
            self.lose(item, OUTLINE);
        }
    }

    /// The look of the pieces of a line type that are `strong` percent as strong as the pen: a paler colour, as an area's.
    fn faint(&mut self, item: &Item, look: &Look, pen: Pen, strong: u8) -> Look {
        let mut look = look.clone();
        // One of several is not its layer's line type.
        look.dash |= matches!(pen.dash, Dash::Made(_));
        if strong < 100 {
            look.colour = Some(Some(paled(pen, f64::from(strong) / 100.0)));
            self.lose(item, "how much shows through a line's faint pieces, kept as a paler colour");
        }
        look
    }

    /// The groups a line starts with: what it says itself of its dash, its weight, the one nearest to its width on paper,
    /// and its colour. A dash is as long as its line is wide, its layer's too.
    fn start(&mut self, kind: &str, look: &Look, (dash, width): (Dash, f64)) {
        self.out.entity(kind, &look.layer);
        if look.dash {
            self.out.breaks(dash);
        }
        if !dash.is_solid() {
            self.out.real(48, width);
        }
        if look.weight {
            self.out.group(370, nearest(width * 100.0));
        }
        self.tint(look);
    }

    fn tint(&mut self, look: &Look) {
        if let Some(colour) = look.colour {
            self.out.group(62, colours::number(colour));
        }
    }

    fn line(&mut self, look: &Look, [a, b]: [Point2; 2], width: f64) {
        self.start("LINE", look, (Dash::Solid, width));
        self.out.group(100, "AcDbLine");
        self.out.point(10, a);
        self.out.point(11, b);
    }

    /// One line of text, its base line starting at `at` and running along `along`.
    fn text(&mut self, look: &Look, text: &str, at: Point2, along: Vec2, height: f64) {
        self.out.entity("TEXT", &look.layer);
        self.tint(look);
        self.out.group(100, "AcDbText");
        self.out.point(10, at);
        self.out.real(40, height);
        self.out.group(1, plain(text));
        self.out.real(50, maths::atan2(along.y, along.x).to_degrees());
        self.out.group(7, STYLE.0);
        self.out.group(100, "AcDbText");
    }

    fn note(&mut self, look: &Look, n: &Note, place: &Place) {
        let at = n.text_at();
        for (i, line) in n.text.split('\n').enumerate().filter(|(_, l)| !l.trim().is_empty()) {
            let base = Point2::new(at.x, at.y - (i as f64 * NOTE_LINE + BASELINE) * n.em);
            self.text(look, line, place.apply(base), Vec2::new(place.a, place.b), CAPITAL * n.em * place.scale());
        }
    }

    fn dimension(&mut self, look: &Look, d: &Dimension, width: f64) {
        let marks = dimension::marks(d);
        for ends in marks.lines.into_iter().chain(marks.ticks) {
            self.line(look, ends, width);
        }
        for [start, center, to] in marks.arcs {
            let arc = Course::Arc { center, to, ccw: true };
            if let Ok(path) = Path::new(start, &[arc], Tol::RESOLUTION) {
                self.path(look, &path, &Place::IDENTITY, (Dash::Solid, width));
            }
        }
        for [a, b, c] in marks.heads {
            self.out.entity("SOLID", &look.layer);
            self.tint(look);
            self.out.group(100, "AcDbTrace");
            for (code, p) in [(10, a), (11, b), (12, c), (13, c)] {
                self.out.point(code, p);
            }
        }
        if !d.text.is_empty() || d.unresolved {
            let slot = dimension::slot(d);
            self.text(look, &dimension::shown(d), slot.at, slot.along.vec(), dimension::height(d));
        }
    }
}

/// The line round a ring of an area: straight where `spans` says nothing.
fn round(ring: &[Point2], spans: &[Span]) -> Option<Path> {
    let along = ring.iter().cycle().skip(1).take(ring.len()).enumerate().map(|(i, &to)| match spans.get(i) {
        Some(&Span::Arc { center, ccw }) => Course::Arc { center, to, ccw },
        Some(&Span::Free { way }) => Course::Free { way, to },
        Some(Span::Line) | None => Course::Line { to },
    });
    Path::new(*ring.first()?, &along.collect::<Vec<_>>(), Tol::RESOLUTION).ok()
}

/// The lines round an area and round what is cut out of it.
fn rings(hatch: &Hatch) -> impl Iterator<Item = Path> {
    hatch::loops(hatch).into_iter().filter_map(|r| round(r.vertices, r.spans.unwrap_or_default()))
}

/// The area with arcs for each free curve round it, if there is any.
fn bent(hatch: &Hatch) -> Option<Hatch> {
    if !hatch.spans.iter().flatten().any(|s| matches!(s, Span::Free { .. })) {
        return None;
    }
    let mut out = hatch.clone();
    for (ring, spans) in [&mut out.boundary].into_iter().chain(&mut out.holes).zip(&mut out.spans) {
        let path = round(ring, spans)?;
        let path = biarc::bent(&path, Tol::RESOLUTION).ok()?;
        *ring = path.curves().iter().filter_map(Curve::ends).map(|(at, _)| at).collect();
        *spans = path
            .spans()
            .map(|span| match span {
                Course::Arc { center, ccw, .. } => Span::Arc { center, ccw },
                _ => Span::Line,
            })
            .collect();
    }
    Some(out)
}
