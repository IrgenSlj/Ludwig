//! A figure saved as DXF, the exchange format of drawing programs (D2a), so that another program opens it in
//! millimetres at true size. The format is the one of 2000 (AC1015): the oldest that states its unit. A path is one
//! polyline whose arcs are kept as arcs, a circle is a circle, and text is text, its height the capitals'. Every kind
//! of thing has a layer of its own. What the format or this writer cannot carry is listed with its item, never
//! dropped in silence. Numbers read back to the same bits, and the bytes are the same on every platform.

use crate::dash;
use crate::dimension;
use crate::model::{BASELINE, Body, Book, CAPITAL, ItemId, NOTE_LINE, Note, Place, Sheet};
use crate::outline::line_radius;
use crate::page::svg::num;
use crate::pen::{Dash, Pen};
use crate::placed;
use crate::{Point2, Vec2};
use ludwig_math::num as maths;
use ludwig_plane::curve::Curve;
use ludwig_plane::path::Path;
use std::fmt::{Display, Write};

/// A figure as DXF.
#[derive(Clone, Debug, PartialEq)]
pub struct Dxf {
    /// The file, in the character set its header names (Windows 1252).
    pub bytes: Vec<u8>,
    /// What each item lost on the way, in paint order.
    pub lost: Vec<(ItemId, &'static str)>,
}

/// The sheet is no figure: only a sheet drawn in model mm has a true size of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotFigure;

impl Display for NotFigure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("this sheet is not a figure: only a sheet drawn in model mm is written as DXF")
    }
}

const LINES: &str = "LINES";
const TEXT: &str = "TEXT";
const DIMENSIONS: &str = "DIMENSIONS";
/// The text style: a stroke font of the same standard as our lettering, which the reading program supplies.
const STYLE: (&str, &str) = ("LETTERING", "isocp.shx");
/// The handle of the block that holds the drawing, which owns everything drawn.
const MODEL: u32 = 0x10;
const PAPER: u32 = 0x11;
const ROOT: u32 = 0x12;
const GROUPS: u32 = 0x13;
/// Line weights the format knows, in hundredths of a mm.
const WEIGHTS: [u16; 24] =
    [0, 5, 9, 13, 15, 18, 20, 25, 30, 35, 40, 50, 53, 60, 70, 80, 90, 100, 106, 120, 140, 158, 200, 211];

/// `sheet`, a figure of `book`, as DXF.
pub fn dxf(book: &Book, sheet: &Sheet) -> Result<Dxf, NotFigure> {
    if !placed::is_figure(sheet) {
        return Err(NotFigure);
    }
    let mut out = Out { text: String::new(), next: 0x100 };
    let mut lost = Vec::new();
    let mut drawn = Out { text: String::new(), next: 0x1000 };
    for item in sheet.live() {
        let (pen, place) = (item.pen(), item.place);
        let mut lose = |what| lost.push((ItemId(item.meta.id.clone()), what));
        match &item.body {
            Body::Path(p) => drawn.path(LINES, &p.path, &place, pen),
            Body::Note(n) => {
                drawn.note(n, &place);
                if n.sticky.is_some() {
                    lose("the paper of a sticky note");
                }
            }
            Body::Dimension(d) => {
                drawn.dimension(&d.placed(&place), pen);
                lose("a dimension, kept as its lines and its number");
            }
            Body::Hatch(_) => lose("a hatch"),
            Body::Stroke(_) | Body::Line(_) => lose("ink"),
            Body::Image(_) => lose("a picture"),
            Body::View(_) => lose("a placed view"),
        }
    }
    out.header(drawn.next);
    out.tables(shown_at(book, sheet));
    out.blocks();
    out.section("ENTITIES", |o| o.text.push_str(&drawn.text));
    out.objects();
    out.group(0, "EOF");
    // Every character is below 256 by now ([`plain`]), where the set has it at its own number.
    Ok(Dxf { bytes: out.text.chars().map(|c| u32::from(c) as u8).collect(), lost })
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

/// The file as it is written: a group is a code and a value, each on a line of its own.
struct Out {
    text: String,
    /// The next handle, the name in the file of a record.
    next: u32,
}

impl Out {
    fn group(&mut self, code: u16, value: impl Display) {
        let _ = writeln!(self.text, "{code}\n{value}");
    }

    fn real(&mut self, code: u16, value: f64) {
        self.group(code, num(value));
    }

    /// A point in groups `code` and `code` + 10.
    fn point(&mut self, code: u16, p: Point2) {
        self.real(code, p.x);
        self.real(code + 10, p.y);
    }

    fn section(&mut self, name: &str, body: impl FnOnce(&mut Self)) {
        self.group(0, "SECTION");
        self.group(2, name);
        body(self);
        self.group(0, "ENDSEC");
    }

    /// A record's kind, its handle and the record that owns it.
    fn record(&mut self, kind: &str, handle: u32, owner: u32) {
        self.group(0, kind);
        self.group(if kind == "DIMSTYLE" { 105 } else { 5 }, format_args!("{handle:X}"));
        self.group(330, format_args!("{owner:X}"));
    }

    fn handle(&mut self) -> u32 {
        self.next += 1;
        self.next - 1
    }

    fn header(&mut self, seed: u32) {
        self.section("HEADER", |o| {
            for (name, code, value) in [
                ("$ACADVER", 1, "AC1015"),
                ("$DWGCODEPAGE", 3, "ANSI_1252"),
                ("$INSUNITS", 70, "4"),
                ("$MEASUREMENT", 70, "1"),
            ] {
                o.group(9, name);
                o.group(code, value);
            }
            o.group(9, "$HANDSEED");
            o.group(5, format_args!("{seed:X}"));
        });
        self.section("CLASSES", |_| {});
    }

    /// A table of records, each a name with what `more` adds; `kind` is the records' class in the format.
    fn table(&mut self, name: &str, kind: &str, rows: &[&str], more: impl Fn(&mut Self, &str)) {
        self.group(0, "TABLE");
        self.group(2, name);
        let table = self.handle();
        self.group(5, format_args!("{table:X}"));
        self.group(330, 0);
        self.group(100, "AcDbSymbolTable");
        self.group(70, rows.len());
        for row in rows {
            let handle = match *row {
                "*MODEL_SPACE" => MODEL,
                "*PAPER_SPACE" => PAPER,
                _ => self.handle(),
            };
            self.record(name, handle, table);
            self.group(100, "AcDbSymbolTableRecord");
            self.group(100, kind);
            self.group(2, row);
            if name != "BLOCK_RECORD" {
                self.group(70, 0);
            }
            more(self, row);
        }
        self.group(0, "ENDTAB");
    }

    fn tables(&mut self, scale: f64) {
        let none = |_: &mut Self, _: &str| {};
        self.section("TABLES", |o| {
            o.table("VPORT", "AcDbViewportTableRecord", &[], none);
            let types = ["BYBLOCK", "BYLAYER", "CONTINUOUS", "DASHED", "DOTTED", "DASHDOT"];
            o.table("LTYPE", "AcDbLinetypeTableRecord", &types, |o, name| {
                // Drawn and gap lengths in turn, a gap below zero, in line widths on paper at 1:N; a line's own
                // scale, its width, turns them into model mm.
                let pattern = Dash::ALL.into_iter().find(|&d| line_type(d) == name).map_or(Vec::new(), dash::sample);
                let steps: Vec<f64> =
                    pattern.iter().zip([scale, -scale].into_iter().cycle()).map(|(l, by)| l * by).collect();
                o.group(3, "");
                o.group(72, 65);
                o.group(73, steps.len());
                o.real(40, steps.iter().map(|l| l.abs()).sum());
                for l in steps {
                    o.real(49, l);
                    o.group(74, 0);
                }
            });
            o.table("LAYER", "AcDbLayerTableRecord", &["0", LINES, TEXT, DIMENSIONS], |o, _| {
                o.group(62, 7);
                o.group(6, "CONTINUOUS");
            });
            o.table("STYLE", "AcDbTextStyleTableRecord", &["STANDARD", STYLE.0], |o, name| {
                for (code, value) in [(40, "0"), (41, "1"), (50, "0"), (71, "0"), (42, "2.5")] {
                    o.group(code, value);
                }
                o.group(3, if name == STYLE.0 { STYLE.1 } else { "txt" });
                o.group(4, "");
            });
            o.table("VIEW", "AcDbViewTableRecord", &[], none);
            o.table("UCS", "AcDbUCSTableRecord", &[], none);
            o.table("APPID", "AcDbRegAppTableRecord", &["ACAD"], none);
            o.table("DIMSTYLE", "AcDbDimStyleTableRecord", &["STANDARD"], none);
            o.table("BLOCK_RECORD", "AcDbBlockTableRecord", &["*MODEL_SPACE", "*PAPER_SPACE"], none);
        });
    }

    fn blocks(&mut self) {
        self.section("BLOCKS", |o| {
            for (name, record) in [("*MODEL_SPACE", MODEL), ("*PAPER_SPACE", PAPER)] {
                let entity = |o: &mut Self, kind| {
                    let handle = o.handle();
                    o.record(kind, handle, record);
                    o.group(100, "AcDbEntity");
                    if record == PAPER {
                        o.group(67, 1);
                    }
                    o.group(8, 0);
                };
                entity(o, "BLOCK");
                o.group(100, "AcDbBlockBegin");
                o.group(2, name);
                o.group(70, 0);
                o.point(10, Point2::ORIGIN);
                o.group(30, 0);
                o.group(3, name);
                o.group(1, "");
                entity(o, "ENDBLK");
                o.group(100, "AcDbBlockEnd");
            }
        });
    }

    fn objects(&mut self) {
        self.section("OBJECTS", |o| {
            o.record("DICTIONARY", ROOT, 0);
            o.group(100, "AcDbDictionary");
            o.group(281, 1);
            o.group(3, "ACAD_GROUP");
            o.group(350, format_args!("{GROUPS:X}"));
            o.record("DICTIONARY", GROUPS, ROOT);
            o.group(100, "AcDbDictionary");
            o.group(281, 1);
        });
    }

    /// The groups every drawn thing starts with.
    fn entity(&mut self, kind: &str, layer: &str) {
        let handle = self.handle();
        self.record(kind, handle, MODEL);
        self.group(100, "AcDbEntity");
        self.group(8, layer);
    }

    /// The pen's dash, sized by its line, and the line weight nearest to it on paper.
    fn pen(&mut self, pen: Pen) {
        let width = 2.0 * line_radius(pen.medium, pen.size, placed::PAPER);
        if !pen.dash.is_solid() {
            self.group(6, line_type(pen.dash));
            self.real(48, width);
        }
        let off = |w: u16| (f64::from(w) - 100.0 * width).abs();
        let nearest = WEIGHTS.into_iter().min_by(|&a, &b| off(a).total_cmp(&off(b))).unwrap_or(25);
        self.group(370, nearest);
    }

    /// A path as one polyline, each arc by its bulge, the tangent of a quarter of its sweep; or a circle.
    fn path(&mut self, layer: &str, path: &Path, place: &Place, pen: Pen) {
        if let Some(c) = path.circle() {
            self.entity("CIRCLE", layer);
            self.pen(pen);
            self.group(100, "AcDbCircle");
            self.point(10, place.apply(c.center()));
            self.group(30, 0);
            self.real(40, c.radius() * place.scale());
            return;
        }
        self.entity("LWPOLYLINE", layer);
        self.pen(pen);
        self.group(100, "AcDbPolyline");
        self.group(90, path.curves().len() + usize::from(!path.closed()));
        self.group(70, u8::from(path.closed()));
        let mut at = path.start();
        for (curve, span) in path.curves().iter().zip(path.spans()) {
            self.point(10, place.apply(at));
            if let Curve::Arc(a) = curve {
                let quarter = a.sweep() / 4.0;
                self.real(42, maths::sin(quarter) / maths::cos(quarter));
            }
            at = span.to();
        }
        if !path.closed() {
            self.point(10, place.apply(at));
        }
    }

    /// One line of text, its base line starting at `at` and running along `along`.
    fn text(&mut self, layer: &str, text: &str, at: Point2, along: Vec2, height: f64) {
        self.entity("TEXT", layer);
        self.group(100, "AcDbText");
        self.point(10, at);
        self.group(30, 0);
        self.real(40, height);
        self.group(1, plain(text));
        self.real(50, maths::atan2(along.y, along.x).to_degrees());
        self.group(7, STYLE.0);
        self.group(100, "AcDbText");
    }

    fn note(&mut self, n: &Note, place: &Place) {
        let at = n.text_at();
        for (i, line) in n.text.split('\n').enumerate().filter(|(_, l)| !l.trim().is_empty()) {
            let base = Point2::new(at.x, at.y - (i as f64 * NOTE_LINE + BASELINE) * n.em);
            self.text(TEXT, line, place.apply(base), Vec2::new(place.a, place.b), CAPITAL * n.em * place.scale());
        }
    }

    fn dimension(&mut self, d: &crate::model::Dimension, pen: Pen) {
        let pen = Pen { dash: Dash::Solid, ..pen };
        let marks = dimension::marks(d);
        for [a, b] in marks.lines.into_iter().chain(marks.ticks) {
            self.entity("LINE", DIMENSIONS);
            self.pen(pen);
            self.group(100, "AcDbLine");
            self.point(10, a);
            self.group(30, 0);
            self.point(11, b);
            self.group(31, 0);
        }
        for [start, center, to] in marks.arcs {
            let arc = ludwig_plane::path::Span::Arc { center, to, ccw: true };
            if let Ok(path) = Path::new(start, &[arc], ludwig_math::tol::Tol::RESOLUTION) {
                self.path(DIMENSIONS, &path, &Place::IDENTITY, pen);
            }
        }
        for [a, b, c] in marks.heads {
            self.entity("SOLID", DIMENSIONS);
            self.group(100, "AcDbTrace");
            for (code, p) in [(10, a), (11, b), (12, c), (13, c)] {
                self.point(code, p);
                self.group(code + 20, 0);
            }
        }
        if !d.text.is_empty() || d.unresolved {
            let slot = dimension::slot(d);
            self.text(DIMENSIONS, &dimension::shown(d), slot.at, slot.along.vec(), dimension::height(d));
        }
    }
}
