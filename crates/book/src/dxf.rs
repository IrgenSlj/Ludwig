//! A drawing saved as DXF, the exchange format of drawing programs (D2), so that another program opens it in
//! millimetres at true size. The format is the one of 2000 (AC1015): the oldest that states its unit.
//!
//! A figure lies in the file's model at true size. A page is the file's paper: each figure it shows lies once in the
//! model, side by side, and each placed view is a window onto its figure at 1:N. A page with a scale of its own is
//! drawn in the model too, and one window shows all of it. So a length measured in the model is the real one.
//!
//! A path is one polyline whose arcs are kept as arcs, a circle is a circle, and text is text, its height the
//! capitals'. Every kind of thing has a layer of its own. What the format or this writer cannot carry is listed with
//! its item, never dropped in silence. Numbers read back to the same bits, and the bytes are the same on every
//! platform.

use crate::cache::Derived;
use crate::dimension;
use crate::hit::Bounds;
use crate::model::{Anchor, BASELINE, Body, Book, CAPITAL, Dimension, Item, ItemId, NOTE_LINE, Note, Place, Sheet};
use crate::outline::line_radius;
use crate::paint::{self, Geom, Part};
use crate::pen::Dash;
use crate::placed;
use crate::title;
use crate::{Point2, Vec2};
use file::{DIMENSIONS, HATCH, LINES, Out, Paper, STYLE, TEXT, Window};
use ludwig_math::num as maths;
use ludwig_plane::curve::Curve;
use ludwig_plane::path::Path;
use std::fmt::Write;

pub mod drawing;
mod file;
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

/// What a window shows past its figure on every side, in paper mm: more than half the widest line the format has.
const EDGE: f64 = 2.0;
/// Figures lie at whole steps of this from their own coordinates, in mm.
const STEP: f64 = 1000.0;
/// Line weights the format knows, in hundredths of a mm.
const WEIGHTS: [u16; 24] =
    [0, 5, 9, 13, 15, 18, 20, 25, 30, 35, 40, 50, 53, 60, 70, 80, 90, 100, 106, 120, 140, 158, 200, 211];

/// `sheet`, a figure or a page of `book`, as DXF.
pub fn dxf(book: &Book, sheet: &Sheet) -> Result<Dxf, Unwritten> {
    let mut draw = Draw { out: Out::new(), lost: Vec::new() };
    if placed::is_figure(sheet) {
        for item in sheet.live() {
            draw.item(item, &Place::IDENTITY, true);
        }
        // The format wants a sheet of paper in every file, so an empty one.
        let paper = Paper { name: "Layout1".into(), size: Vec2::new(210.0, 297.0), first: false };
        return Ok(Dxf { bytes: draw.out.finish(&paper, shown_at(book, sheet)), lost: draw.lost });
    }
    if sheet.head.anchor.paper_per_unit() != Some(1.0) {
        return Err(Unwritten::NoDrawing);
    }
    let rect = sheet.head.rect.ok_or(Unwritten::NoSize)?;
    let (size, corner) = (rect.max - rect.min, Place::translate(rect.min.to_vec() * -1.0));
    if let Anchor::Page { scale: Some(n) } = sheet.head.anchor
        && n != 1.0
    {
        let real = Place { a: n, b: 0.0, t: Vec2::ZERO }.after(&corner);
        for item in sheet.live() {
            draw.item(item, &real, false);
        }
        let middle = size * 0.5;
        draw.out.paper = true;
        for item in &title::items(book, sheet) {
            draw.item(item, &corner, false);
        }
        let (at, onto) = (Point2::ORIGIN + middle, Point2::ORIGIN + middle * n);
        draw.out.window(&Window { at, size, onto, scale: n, turn: 0.0 });
    } else {
        let behind = behind(book, sheet);
        for b in &behind {
            for item in b.figure.live().filter(|i| matches!(i.body, Body::Path(_))) {
                draw.item(item, &Place::translate(b.shift), true);
            }
        }
        draw.out.paper = true;
        for item in sheet.live().chain(&title::items(book, sheet)) {
            match placed::onto(item) {
                Some(onto) => draw.view(book, item, &corner, &corner.after(&onto), &behind),
                None => draw.item(item, &corner, false),
            }
        }
    }
    let paper = Paper { name: layout_name(&sheet.head.name), size, first: true };
    Ok(Dxf { bytes: draw.out.finish(&paper, 1.0), lost: draw.lost })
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
        if let Some(b) = all.iter_mut().find(|b| b.figure.id() == figure.id()) {
            b.scale = b.scale.max(scale);
        } else if let Some(extent) = placed::extent(figure) {
            all.push(Behind { figure, extent, scale, shift: Vec2::ZERO });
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

/// N of the first view at 1:N that shows the figure, for the length of its dashes; the usual one when none does.
fn shown_at(book: &Book, figure: &Sheet) -> f64 {
    let live = book.sheets.iter().filter(|s| !s.head.meta.deleted).flat_map(Sheet::live);
    let mut views = live.filter_map(|i| match &i.body {
        Body::View(v) if v.of == figure.id() => Some(v.scale),
        _ => None,
    });
    views.next().unwrap_or(crate::scale::USUAL)
}

/// The sheet's name as the format takes it: without the marks it keeps for itself, and never the model's.
fn layout_name(name: &str) -> String {
    // A match, not `str::contains`: a second caller of that links its searcher into the pad, 5 KB.
    let kept = |c| matches!(c, '<' | '>' | '/' | '\\' | '"' | ':' | ';' | '?' | '*' | '|' | '=' | ',' | '`');
    let name: String = name.chars().map(|c| if kept(c) { '-' } else { c }).collect();
    let name = plain(name.trim());
    if name.is_empty() || name.eq_ignore_ascii_case("model") { "Page".into() } else { name }
}

/// The name of a dash's line type.
fn line_type(dash: Dash) -> &'static str {
    match dash {
        Dash::Solid => "CONTINUOUS",
        Dash::Dashed => "DASHED",
        Dash::Dotted => "DOTTED",
        Dash::DashDot => "DASHDOT",
    }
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

/// What is drawn, as it is written, and what is lost.
struct Draw {
    out: Out,
    lost: Vec<(ItemId, &'static str)>,
}

impl Draw {
    fn lose(&mut self, item: &Item, what: &'static str) {
        self.lost.push((ItemId(item.meta.id.clone()), what));
    }

    /// An item where `base` puts its sheet. A figure's lines take their width on paper from their pen, and its hatches
    /// have no spacing until a view shows them; on a page both are as they were laid.
    fn item(&mut self, item: &Item, base: &Place, figure: bool) {
        let (pen, place) = (item.pen(), base.after(&item.place));
        let wide = |laid: f64| {
            let scale = if figure { placed::PAPER } else { laid * item.place.scale() };
            2.0 * line_radius(pen.medium, pen.size, scale)
        };
        match &item.body {
            Body::Path(p) => self.path(LINES, &p.path, &place, (pen.dash, wide(p.scale))),
            Body::Note(n) => {
                self.note(n, &place);
                if n.sticky.is_some() {
                    self.lose(item, "the paper of a sticky note");
                }
            }
            Body::Dimension(d) => {
                self.dimension(&d.placed(&place), wide(d.scale));
                self.lose(item, "a dimension, kept as its lines and its number");
            }
            Body::Hatch(_) if figure => self.lose(item, "a hatch"),
            Body::Hatch(_) => self.hatches(item, paint::item(item, &[]), base),
            Body::Stroke(_) | Body::Line(_) => self.lose(item, "ink"),
            Body::Image(_) => self.lose(item, "a picture"),
            Body::View(_) => self.lose(item, "a placed view"),
        }
    }

    /// A placed view as a window onto its figure, which `onto` puts on the paper. A hatch's spacing belongs to the
    /// paper, so its lines lie there.
    fn view(&mut self, book: &Book, item: &Item, corner: &Place, onto: &Place, behind: &[Behind]) {
        let figure = placed::figure(book, item).map(Sheet::id);
        let (Some(b), Some(scale)) = (behind.iter().find(|b| Some(b.figure.id()) == figure), placed::scale(item))
        else {
            return self.lose(item, "a placed view with nothing to show");
        };
        let Bounds { min, max } = b.extent;
        let corners = [min, Point2::new(max.x, min.y), max, Point2::new(min.x, max.y)];
        let Some(seen) = Bounds::of(corners.map(|p| onto.apply(p))).map(|b| b.grow(EDGE)) else { return };
        let at = seen.min.lerp(seen.max, 0.5);
        let Some(middle) = onto.unapply(at) else { return };
        let turn = maths::atan2(onto.b, onto.a).to_degrees();
        self.out.window(&Window { at, size: seen.max - seen.min, onto: middle + b.shift, scale, turn });
        self.hatches(item, Derived::of(book, item).parts, corner);
    }

    /// The lines of the hatches among `parts`, which lie on the sheet.
    fn hatches(&mut self, item: &Item, parts: Vec<Part>, base: &Place) {
        let (mut lines, mut fills) = (false, false);
        for part in parts {
            match part.geom {
                Geom::Path { .. } => {}
                Geom::Lines { segs, width } => {
                    lines = true;
                    for s in segs {
                        self.line(HATCH, s.map(|p| base.apply(p)), width);
                    }
                }
                _ => fills = true,
            }
        }
        if lines {
            self.lose(item, "a hatch, kept as its lines");
        }
        if fills {
            self.lose(item, "a hatch's fill, dots or outline");
        }
    }

    /// The dash, sized by its line, and the line weight nearest to its width on paper.
    fn pen(&mut self, dash: Dash, width: f64) {
        if !dash.is_solid() {
            self.out.group(6, line_type(dash));
            self.out.real(48, width);
        }
        let off = |w: u16| (f64::from(w) - 100.0 * width).abs();
        let nearest = WEIGHTS.into_iter().min_by(|&a, &b| off(a).total_cmp(&off(b))).unwrap_or(25);
        self.out.group(370, nearest);
    }

    fn line(&mut self, layer: &str, [a, b]: [Point2; 2], width: f64) {
        self.out.entity("LINE", layer);
        self.pen(Dash::Solid, width);
        self.out.group(100, "AcDbLine");
        self.out.point(10, a);
        self.out.point(11, b);
    }

    /// A path as one polyline, each arc by its bulge, the tangent of a quarter of its sweep; or a circle.
    fn path(&mut self, layer: &str, path: &Path, place: &Place, (dash, width): (Dash, f64)) {
        if let Some(c) = path.circle() {
            self.out.entity("CIRCLE", layer);
            self.pen(dash, width);
            self.out.group(100, "AcDbCircle");
            self.out.point(10, place.apply(c.center()));
            self.out.real(40, c.radius() * place.scale());
            return;
        }
        self.out.entity("LWPOLYLINE", layer);
        self.pen(dash, width);
        self.out.group(100, "AcDbPolyline");
        self.out.group(90, path.curves().len() + usize::from(!path.closed()));
        self.out.group(70, u8::from(path.closed()));
        let mut at = path.start();
        for (curve, span) in path.curves().iter().zip(path.spans()) {
            self.out.flat(10, place.apply(at));
            if let Curve::Arc(a) = curve {
                let quarter = a.sweep() / 4.0;
                self.out.real(42, maths::sin(quarter) / maths::cos(quarter));
            }
            at = span.to();
        }
        if !path.closed() {
            self.out.flat(10, place.apply(at));
        }
    }

    /// One line of text, its base line starting at `at` and running along `along`.
    fn text(&mut self, layer: &str, text: &str, at: Point2, along: Vec2, height: f64) {
        self.out.entity("TEXT", layer);
        self.out.group(100, "AcDbText");
        self.out.point(10, at);
        self.out.real(40, height);
        self.out.group(1, plain(text));
        self.out.real(50, maths::atan2(along.y, along.x).to_degrees());
        self.out.group(7, STYLE.0);
        self.out.group(100, "AcDbText");
    }

    fn note(&mut self, n: &Note, place: &Place) {
        let at = n.text_at();
        for (i, line) in n.text.split('\n').enumerate().filter(|(_, l)| !l.trim().is_empty()) {
            let base = Point2::new(at.x, at.y - (i as f64 * NOTE_LINE + BASELINE) * n.em);
            self.text(TEXT, line, place.apply(base), Vec2::new(place.a, place.b), CAPITAL * n.em * place.scale());
        }
    }

    fn dimension(&mut self, d: &Dimension, width: f64) {
        let marks = dimension::marks(d);
        for ends in marks.lines.into_iter().chain(marks.ticks) {
            self.line(DIMENSIONS, ends, width);
        }
        for [start, center, to] in marks.arcs {
            let arc = ludwig_plane::path::Span::Arc { center, to, ccw: true };
            if let Ok(path) = Path::new(start, &[arc], ludwig_math::tol::Tol::RESOLUTION) {
                self.path(DIMENSIONS, &path, &Place::IDENTITY, (Dash::Solid, width));
            }
        }
        for [a, b, c] in marks.heads {
            self.out.entity("SOLID", DIMENSIONS);
            self.out.group(100, "AcDbTrace");
            for (code, p) in [(10, a), (11, b), (12, c), (13, c)] {
                self.out.point(code, p);
            }
        }
        if !d.text.is_empty() || d.unresolved {
            let slot = dimension::slot(d);
            self.text(DIMENSIONS, &dimension::shown(d), slot.at, slot.along.vec(), dimension::height(d));
        }
    }
}
