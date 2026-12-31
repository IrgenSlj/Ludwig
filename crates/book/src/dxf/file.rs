//! The file a drawing is written into: its groups and handles, and the fixed records every reader of the format needs
//! around what is drawn. The model holds things at true size; the paper is one sheet with windows onto the model.

use super::{colours, line_type, nearest};
use crate::dash;
use crate::layer::{LayerDef, LayerId};
use crate::page::svg::num;
use crate::pen::Dash;
use crate::{Point2, Vec2};
use ludwig_math::num as maths;
use std::fmt::{Display, Write};

pub(super) const LINES: &str = "LINES";
pub(super) const TEXT: &str = "TEXT";
pub(super) const DIMENSIONS: &str = "DIMENSIONS";
/// Lines without end, which no program prints from here.
pub(super) const CONSTRUCTION: &str = "CONSTRUCTION";
pub(super) const HATCH: &str = "HATCH";
/// The windows' own layer, whose frames show on a screen and are not printed.
pub(super) const VIEWS: &str = "VIEWS";
/// The text style: a stroke font of the same standard as our lettering, which the reading program supplies.
pub(super) const STYLE: (&str, &str) = ("LETTERING", "isocp.shx");

// The handles of the records others point to.
const MODEL: u32 = 0x10;
const PAPER: u32 = 0x11;
const ROOT: u32 = 0x12;
const GROUPS: u32 = 0x13;
const LAYOUTS: u32 = 0x14;
const MODEL_LAYOUT: u32 = 0x15;
const PAPER_LAYOUT: u32 = 0x16;
const WHOLE: u32 = 0x17;
/// The first handle of the tables.
const TABLES: u32 = 0x100;
/// The book's layers, which windows point to, and after them what is drawn.
const DRAWN: u32 = 0x1000;

/// The paper of the file.
pub(super) struct Paper {
    pub name: String,
    /// Width and height in mm.
    pub size: Vec2,
    /// Whether the file opens on it, its dashes measured on paper through every window; else on the model.
    pub first: bool,
}

/// A window in the paper onto the model.
pub(super) struct Window {
    /// Its middle and size on the paper, in mm.
    pub at: Point2,
    pub size: Vec2,
    /// The point of the model at its middle.
    pub onto: Point2,
    /// N in 1:N.
    pub scale: f64,
    /// How far the model is turned in it, counter-clockwise, in degrees.
    pub turn: f64,
    /// The layers it leaves out, by their places in [`Out::layers`].
    pub without: Vec<usize>,
}

/// A layer of the book as the file has it.
pub(super) struct FileLayer {
    pub id: LayerId,
    pub name: String,
    pub def: LayerDef,
}

/// The file as it is written: a group is a code and a value, each on a line of its own.
pub(super) struct Out {
    text: String,
    /// The next handle, the name in the file of a record.
    next: u32,
    /// Whether what is drawn lies on the paper, not in the model.
    pub paper: bool,
    /// The windows so far, with the one that stands for the whole paper.
    windows: u32,
    /// Whether it has a line without end, whose layer other files do not have.
    pub endless: bool,
    /// The dashes with lengths of their own that a line of it has.
    pub own: Vec<Dash>,
    pub layers: Vec<FileLayer>,
    /// The blocks, each written whole before the copy that first names it.
    pub blocks: Vec<Block>,
    /// The record of the block that what is drawn lies in; none in the model and on the paper.
    within: Option<u32>,
}

/// A block of the file: its name, its record and what is drawn in it.
pub(super) struct Block {
    pub name: String,
    record: u32,
    text: String,
}

impl Out {
    pub fn new(layers: Vec<FileLayer>) -> Self {
        Out {
            text: String::new(),
            next: DRAWN + layers.len() as u32,
            paper: false,
            windows: 1,
            endless: false,
            own: Vec::new(),
            layers,
            blocks: Vec::new(),
            within: None,
        }
    }

    /// The whole file round what is drawn; a dash is `scale` times its length on paper.
    pub fn finish(self, paper: &Paper, scale: f64) -> Vec<u8> {
        let mut out =
            Out { next: TABLES, blocks: self.blocks, endless: self.endless, own: self.own, ..Out::new(self.layers) };
        out.header(self.next, paper.first);
        out.tables(scale);
        out.blocks();
        out.section("ENTITIES", |o| {
            let middle = Point2::ORIGIN + paper.size * 0.5;
            o.paper = true;
            o.pane(
                WHOLE,
                1,
                &Window { at: middle, size: paper.size, onto: middle, scale: 1.0, turn: 0.0, without: vec![] },
            );
            o.text.push_str(&self.text);
        });
        out.objects(paper);
        out.group(0, "EOF");
        // Every character is below 256 by now ([`super::plain`]), where the file's set has it at its own number.
        out.text.chars().map(|c| u32::from(c) as u8).collect()
    }

    pub fn group(&mut self, code: u16, value: impl Display) {
        let _ = writeln!(self.text, "{code}\n{value}");
    }

    pub fn real(&mut self, code: u16, value: f64) {
        self.group(code, num(value));
    }

    /// A point of the plane in groups `code` and `code` + 10.
    pub fn flat(&mut self, code: u16, p: Point2) {
        self.real(code, p.x);
        self.real(code + 10, p.y);
    }

    /// A point of space on the plane, its height in `code` + 20.
    pub fn point(&mut self, code: u16, p: Point2) {
        self.flat(code, p);
        self.group(code + 20, 0);
    }

    pub fn groups(&mut self, all: &[(u16, &str)]) {
        for (code, value) in all {
            self.group(*code, value);
        }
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

    /// The groups every drawn thing starts with.
    pub fn entity(&mut self, kind: &str, layer: &str) {
        let handle = self.handle();
        self.lying(kind, handle, layer);
    }

    fn lying(&mut self, kind: &str, handle: u32, layer: &str) {
        self.record(kind, handle, self.within.unwrap_or(if self.paper { PAPER } else { MODEL }));
        self.group(100, "AcDbEntity");
        if self.paper {
            self.group(67, 1);
        }
        self.group(8, layer);
    }

    /// Writes a block of that name as `draw` draws it, whatever else is being drawn.
    pub fn block<T>(to: &mut T, out: impl Fn(&mut T) -> &mut Out, name: String, draw: impl FnOnce(&mut T)) {
        let o = out(to);
        let record = o.handle();
        let (text, within, paper) =
            (std::mem::take(&mut o.text), o.within.replace(record), std::mem::replace(&mut o.paper, false));
        draw(to);
        let o = out(to);
        let text = std::mem::replace(&mut o.text, text);
        (o.within, o.paper) = (within, paper);
        o.blocks.push(Block { name, record, text });
    }

    /// Whether what is drawn lies in a block.
    pub fn in_block(&self) -> bool {
        self.within.is_some()
    }

    /// A window on the paper.
    pub fn window(&mut self, window: &Window) {
        let handle = self.handle();
        self.windows += 1;
        self.pane(handle, self.windows, window);
    }

    /// Window `id`; the first stands for the whole paper.
    fn pane(&mut self, handle: u32, id: u32, w: &Window) {
        self.lying("VIEWPORT", handle, VIEWS);
        self.group(100, "AcDbViewport");
        self.point(10, w.at);
        self.real(40, w.size.x);
        self.real(41, w.size.y);
        self.group(68, id);
        self.group(69, id);
        // The middle is measured from the target after the turn. The target stays at the origin, as a reader was found
        // that takes none beside a turn.
        let (sin, cos) = (maths::sin(w.turn.to_radians()), maths::cos(w.turn.to_radians()));
        let middle = Point2::new(cos * w.onto.x - sin * w.onto.y, sin * w.onto.x + cos * w.onto.y);
        self.flat(12, middle);
        self.groups(&[(13, "0"), (23, "0"), (14, "10"), (24, "10"), (15, "10"), (25, "10")]);
        self.groups(&[(16, "0"), (26, "0"), (36, "1")]);
        self.point(17, Point2::ORIGIN);
        self.groups(&[(42, "50"), (43, "0"), (44, "0")]);
        self.real(45, w.size.y * w.scale);
        self.group(50, 0);
        self.real(51, w.turn);
        self.group(72, 1000);
        for &layer in &w.without {
            self.group(331, format_args!("{:X}", DRAWN + layer as u32));
        }
        // Always set, and with it the lock that keeps the scale.
        self.group(90, 0x8000 | 0x4000);
        self.groups(&[(1, ""), (281, "0"), (71, "0"), (74, "0")]);
        self.groups(&[(110, "0"), (120, "0"), (130, "0"), (111, "1"), (121, "0"), (131, "0")]);
        self.groups(&[(112, "0"), (122, "1"), (132, "0"), (79, "0"), (146, "0")]);
    }

    fn header(&mut self, seed: u32, paper: bool) {
        self.section("HEADER", |o| {
            for (name, code, value) in [
                ("$ACADVER", 1, "AC1015"),
                ("$DWGCODEPAGE", 3, "ANSI_1252"),
                ("$INSUNITS", 70, "4"),
                ("$MEASUREMENT", 70, "1"),
                ("$TILEMODE", 70, if paper { "0" } else { "1" }),
                ("$PSLTSCALE", 70, if paper { "1" } else { "0" }),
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
                _ if name == "BLOCK_RECORD" => self.blocks.iter().find(|b| b.name == *row).map_or(0, |b| b.record),
                _ => self.layer(name, row).map_or_else(|| self.handle(), |at| DRAWN + at as u32),
            };
            self.record(name, handle, table);
            self.group(100, "AcDbSymbolTableRecord");
            self.group(100, kind);
            self.group(2, row);
            if name != "BLOCK_RECORD" {
                let layer = self.layer(name, row).map(|at| &self.layers[at].def);
                // A copy on a layer that is only off still shows what its block has on others; a frozen one hides it all.
                let frozen = layer.is_some_and(|l| l.hidden) && !self.blocks.is_empty();
                let locked = layer.is_some_and(|l| l.locked);
                self.group(70, if locked { 4 } else { 0 } + if frozen { 1 } else { 0 });
            }
            more(self, row);
        }
        self.group(0, "ENDTAB");
    }

    /// The line type of what is drawn next.
    pub fn breaks(&mut self, dash: Dash) {
        if matches!(dash, Dash::Own { .. } | Dash::Made(_)) && !self.own.contains(&dash) {
            self.own.push(dash);
        }
        self.group(6, line_type(dash));
    }

    /// The place among the book's layers of the row `row` of table `table`.
    fn layer(&self, table: &str, row: &str) -> Option<usize> {
        self.layers.iter().position(|l| table == "LAYER" && l.name == row)
    }

    fn tables(&mut self, scale: f64) {
        let none = |_: &mut Self, _: &str| {};
        self.section("TABLES", |o| {
            o.table("VPORT", "AcDbViewportTableRecord", &[], none);
            let mut own = std::mem::take(&mut o.own);
            for dash in o.layers.iter().map(|l| l.def.dash) {
                if matches!(dash, Dash::Own { .. } | Dash::Made(_)) && !own.contains(&dash) {
                    own.push(dash);
                }
            }
            let all: Vec<(Dash, String)> = Dash::ALL.into_iter().chain(own).map(|d| (d, line_type(d))).collect();
            let types: Vec<&str> = ["BYBLOCK", "BYLAYER"].into_iter().chain(all.iter().map(|t| &*t.1)).collect();
            o.table("LTYPE", "AcDbLinetypeTableRecord", &types, |o, name| {
                // Drawn and gap lengths in turn, a gap below zero, in line widths; a line's own scale, its width on
                // paper, turns them into mm.
                let pattern = all.iter().find(|t| t.1 == name).map_or(Vec::new(), |t| dash::sample(t.0));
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
            let ours: Vec<String> = o.layers.iter().map(|l| l.name.clone()).collect();
            let fixed =
                ["0", LINES, TEXT, DIMENSIONS, HATCH, VIEWS].into_iter().chain(o.endless.then_some(CONSTRUCTION));
            let fixed = fixed.filter(|name| !ours.iter().any(|l| l.eq_ignore_ascii_case(name)));
            let rows: Vec<&str> = fixed.chain(ours.iter().map(String::as_str)).collect();
            o.table("LAYER", "AcDbLayerTableRecord", &rows, |o, name| {
                if let Some(at) = o.layer("LAYER", name) {
                    let LayerDef { colour, dash, weight, hidden, .. } = o.layers[at].def;
                    // One that is off has its number below zero.
                    o.group(62, format_args!("{}{}", if hidden { "-" } else { "" }, colours::number(colour)));
                    o.group(6, line_type(dash));
                    o.group(370, nearest(f64::from(weight)));
                    return;
                }
                o.group(62, 7);
                o.group(6, "CONTINUOUS");
                if name == VIEWS || name == CONSTRUCTION {
                    o.group(290, 0);
                }
            });
            o.table("STYLE", "AcDbTextStyleTableRecord", &["STANDARD", STYLE.0], |o, name| {
                o.groups(&[(40, "0"), (41, "1"), (50, "0"), (71, "0"), (42, "2.5")]);
                o.group(3, if name == STYLE.0 { STYLE.1 } else { "txt" });
                o.group(4, "");
            });
            o.table("VIEW", "AcDbViewTableRecord", &[], none);
            o.table("UCS", "AcDbUCSTableRecord", &[], none);
            o.table("APPID", "AcDbRegAppTableRecord", &["ACAD"], none);
            o.table("DIMSTYLE", "AcDbDimStyleTableRecord", &["STANDARD"], none);
            let blocks: Vec<String> = o.blocks.iter().map(|b| b.name.clone()).collect();
            let rows: Vec<&str> =
                ["*MODEL_SPACE", "*PAPER_SPACE"].into_iter().chain(blocks.iter().map(String::as_str)).collect();
            o.table("BLOCK_RECORD", "AcDbBlockTableRecord", &rows, |o, name| {
                let layout = match name {
                    "*PAPER_SPACE" => PAPER_LAYOUT,
                    "*MODEL_SPACE" => MODEL_LAYOUT,
                    _ => 0,
                };
                o.group(340, format_args!("{layout:X}"));
            });
        });
    }

    fn blocks(&mut self) {
        self.section("BLOCKS", |o| {
            for (name, paper) in [("*MODEL_SPACE", false), ("*PAPER_SPACE", true)] {
                o.paper = paper;
                o.definition(name, "");
            }
            o.paper = false;
            for block in std::mem::take(&mut o.blocks) {
                o.within = Some(block.record);
                o.definition(&block.name, &block.text);
            }
            o.within = None;
        });
    }

    /// A block with what is drawn in it, its base at the origin.
    fn definition(&mut self, name: &str, drawn: &str) {
        self.entity("BLOCK", "0");
        self.group(100, "AcDbBlockBegin");
        self.group(2, name);
        self.group(70, 0);
        self.point(10, Point2::ORIGIN);
        self.group(3, name);
        self.group(1, "");
        self.text.push_str(drawn);
        self.entity("ENDBLK", "0");
        self.group(100, "AcDbBlockEnd");
    }

    fn dictionary(&mut self, handle: u32, owner: u32, entries: &[(&str, u32)]) {
        self.record("DICTIONARY", handle, owner);
        self.group(100, "AcDbDictionary");
        self.group(281, 1);
        for (name, to) in entries {
            self.group(3, name);
            self.group(350, format_args!("{to:X}"));
        }
    }

    fn objects(&mut self, paper: &Paper) {
        self.section("OBJECTS", |o| {
            o.dictionary(ROOT, 0, &[("ACAD_GROUP", GROUPS), ("ACAD_LAYOUT", LAYOUTS)]);
            o.dictionary(GROUPS, ROOT, &[]);
            o.dictionary(LAYOUTS, ROOT, &[("Model", MODEL_LAYOUT), (&paper.name, PAPER_LAYOUT)]);
            o.layout("Model", paper.size, None);
            o.layout(&paper.name, paper.size, Some(WHOLE));
        });
    }

    /// How a space is laid out and printed: the model, or the paper with the window that stands for all of it.
    fn layout(&mut self, name: &str, size: Vec2, whole: Option<u32>) {
        let paper = whole.is_some();
        self.record("LAYOUT", if paper { PAPER_LAYOUT } else { MODEL_LAYOUT }, LAYOUTS);
        self.group(100, "AcDbPlotSettings");
        self.groups(&[(1, ""), (2, "none_device")]);
        self.group(4, format_args!("Sheet_({:.2}_x_{:.2}_MM)", size.x, size.y));
        self.groups(&[(6, ""), (40, "0"), (41, "0"), (42, "0"), (43, "0")]);
        self.real(44, size.x);
        self.real(45, size.y);
        self.groups(&[(46, "0"), (47, "0"), (48, "0"), (49, "0"), (140, "0"), (141, "0"), (142, "1"), (143, "1")]);
        // At a standard scale, 1:1, with line weights, windows first; and the model's own mark.
        self.group(70, 16 + 32 + 128 + 512 + if paper { 0 } else { 1024 });
        self.groups(&[(72, "1"), (73, "0"), (74, "5"), (7, ""), (75, "16"), (147, "1")]);
        self.groups(&[(76, "0"), (77, "2"), (78, "300"), (148, "0"), (149, "0")]);
        self.group(100, "AcDbLayout");
        self.group(1, name);
        self.group(70, 1);
        self.group(71, u8::from(paper));
        let far = Point2::ORIGIN + size;
        self.flat(10, Point2::ORIGIN);
        self.flat(11, far);
        self.point(12, Point2::ORIGIN);
        self.point(14, Point2::ORIGIN);
        self.point(15, far);
        self.groups(&[(146, "0"), (13, "0"), (23, "0"), (33, "0"), (16, "1"), (26, "0"), (36, "0")]);
        self.groups(&[(17, "0"), (27, "1"), (37, "0"), (76, "0")]);
        self.group(330, format_args!("{:X}", if paper { PAPER } else { MODEL }));
        if let Some(window) = whole {
            self.group(331, format_args!("{window:X}"));
        }
    }
}
