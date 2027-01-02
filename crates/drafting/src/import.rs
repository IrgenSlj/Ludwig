//! A DXF file as a figure, by call (D2d): what the file's model holds, at true size, on a sheet of its own. What
//! the reader ([`ludwig_book::dxf::read`]) passes over, changes or moves is named in the proposal's notes. A block of the file
//! is a block here, on a sheet of its own (R3).
//!
//! A native build reads the file's text itself. The page's drafting module is built without the feature `dxf`, so it
//! does not hold the reader: the files module reads there, or the program beside the page ([`FileText`]), and the call
//! takes the drawing read.

use crate::Command;
use crate::fields;
use crate::figure;
use ludwig_book::Vec2;
use ludwig_book::dxf::drawing::{Drawing, Drawn};
use ludwig_book::edit::{Edit, LONGEST};
use ludwig_book::frame::Frame;
use ludwig_book::hatch::Pattern;
use ludwig_book::json::{self, Error, Fields, FromJson, Value};
use ludwig_book::keyed::Keyed;
use ludwig_book::layer::{LayerDef, LayerId, Own};
use ludwig_book::model::{Body, Fill, Place, SheetId, SheetKind};
use ludwig_book::pen::{Opacity, Outline};
use ludwig_book::placed;
use ludwig_ops::table::ludwig;
use ludwig_sketchbook::tool::Cx;
use ludwig_sketchbook::tool::catalogue::{Call, Entry, FileText};

const CALL: Call = {
    let call = Call::new(
        call,
        r#"{"name":"Site","unit":"m","dxf":"0\nSECTION\n2\nENTITIES\n0\nLINE\n10\n0\n20\n0\n11\n3\n21\n0\n0\nENDSEC\n0\nEOF\n"}"#,
    );
    // Held nowhere, the reader is left out of the page's module.
    if cfg!(feature = "dxf") { call.with_file(FileText { argument: "dxf", read: read_text }) } else { call }
};

pub(crate) const COMMAND: Command = Command::new(
    "Makes a figure of a DXF file.",
    Entry::program(&ludwig::IMPORT_DXF, CALL),
    &[
        ("dxf", r#"{"type":"string","minLength":1,"description":"A DXF file's whole text, in its ASCII form."}"#),
        fields::NAME,
        (
            "unit",
            r#"{"enum":["mm","cm","m","in","ft"],"description":"What one unit of the file is. Omit it when the file states its own; never guess it: ask the person."}"#,
        ),
        (
            "weights",
            r##"{"type":"array","items":{"type":"object","properties":{"colour":{"type":"string","description":"As #rrggbb, or medium for black."},"weight":{"type":"integer","minimum":1,"maximum":211}},"required":["colour","weight"],"additionalProperties":false},"description":"For a file that states no line weights: the weight of each colour's lines, in hundredths of a mm. The first proposal names the colours; ask the person which weight each stands for."}"##,
        ),
    ],
);

/// Kinds a note spells out: a file may name any number.
const KINDS: usize = 20;

/// `{"dxf": text, "name": text}`, with `"unit"` for a file that does not state its own or states it wrong and `"weights"` for
/// one that states no line weights; or as `dxf` the drawing already read from it with those. Its layers join the project's:
/// what lies on one whose name is there already follows that one's look. In Sketch its lines are on
/// none, in the hand's ink.
pub(crate) fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let fields = Fields::of(args).map_err(|e| e.to_string())?;
    let said = |e: Error| e.to_string();
    let unit = fields.opt::<String>("unit").map_err(said)?;
    let drawing = match fields.need("dxf").map_err(said)? {
        Value::Str(text) => read(text, args)?,
        read => Drawing::read(read).map_err(|e| said(e.in_field("dxf")))?,
    };
    let figure: String = fields.req("name").map_err(said)?;
    let (sheet, new) = figure::new(figure.clone(), cx)?;
    // First, as a file may state one unit and be drawn in another: the size shows it.
    if let Some(size) = drawing.size() {
        let (wide, high, one) = (tenths(size.x), tenths(size.y), tenths(drawing.unit));
        cx.notes.push(match unit {
            None => format!("{wide} by {high} mm, as the file says 1 of its units is {one} mm"),
            Some(_) => format!("{wide} by {high} mm, with 1 unit of the file as {one} mm"),
        });
        if unit.is_none() {
            cx.notes.extend(doubt(size, drawing.unit));
        }
    }
    let Drawing { items, layers, blocks, unread, changed, moved, notes, .. } = drawing;
    if items.is_empty() {
        let why = if unread.is_empty() { String::new() } else { format!("; not read: {}", kinds(&unread)) };
        return Err(format!("nothing in the file's model can be read{why}"));
    }
    if !unread.is_empty() {
        cx.notes.push(format!("not read: {}", kinds(&unread)));
    }
    if !changed.is_empty() {
        cx.notes.push(format!("changed: {}", kinds(&changed)));
    }
    if moved != Default::default() {
        // Whole metres, so whole numbers.
        let (x, y) = ((-moved.x / 1000.0) as i64, (-moved.y / 1000.0) as i64);
        cx.notes.push(format!("moved by {x}, {y} m, as site coordinates lie outside model space"));
    }
    let mut edits = vec![new];
    let mut on: Vec<(LayerId, LayerDef)> = Vec::new();
    let mut joined = Vec::new();
    if cx.layered {
        cx.notes.extend(notes);
        for def in &layers {
            on.push(match cx.book.layer_named(&def.name, None) {
                Some(there) => {
                    joined.push(there.def.name.as_str());
                    (there.id(), there.def.clone())
                }
                None => {
                    let id = cx.ids.layer(cx.book);
                    edits.push(Edit::AddLayer {
                        id: id.clone(),
                        def: LayerDef { name: short(&def.name).into(), locked: false, ..def.clone() },
                    });
                    (id, def.clone())
                }
            });
        }
    }
    if !joined.is_empty() {
        cx.notes.push(format!("there already, and what is read follows their look: {}", joined.join(", ")));
    }
    // A block holds copies of those before it, so each is there when a copy names it. They go under every sheet, as a
    // book opens on the topmost one.
    let mut made: Vec<SheetId> = Vec::new();
    let mut names: Vec<String> = Vec::new();
    for block in blocks {
        let taken = |name: &str| {
            let live = cx.book.sheets.iter().filter(|s| !s.head.meta.deleted).map(|s| s.head.name.as_str());
            live.chain(names.iter().map(String::as_str)).chain([figure.as_str()]).any(|n| n == name)
        };
        let base = if block.name.trim().is_empty() { "Block" } else { block.name.trim() };
        let base = short(base);
        let name = if taken(base) {
            (2..).map(|n| format!("{base} {n}")).find(|n| !taken(n)).unwrap_or_default()
        } else {
            base.to_owned()
        };
        let id = SheetId(format!("sheet-{}", cx.ids.item(None).0));
        let anchor = placed::block_anchor(&id, Frame::plan(Default::default()));
        edits.push(Edit::AddSheet { id: id.clone(), name: name.clone(), kind: SheetKind::Paper, anchor });
        edits.push(Edit::MoveSheet { sheet: id.clone(), above: None });
        lay(cx, &id, block.items, (&layers, &on), &made, &mut edits);
        made.push(id);
        names.push(name);
    }
    if !made.is_empty() {
        cx.notes.push(format!("blocks, each drawn once and changed in one place: {}", some(&names)));
    }
    lay(cx, &sheet, items, (&layers, &on), &made, &mut edits);
    // A lock goes on last: nothing is laid on a locked layer.
    let locked = on.into_iter().zip(&layers).filter(|((id, _), def)| def.locked && cx.book.layer(id).is_none());
    edits.extend(locked.map(|((id, _), def)| Edit::SetLayer { id, def: def.clone() }));
    Ok(edits)
}

/// Lays what was read on `sheet`: on its layers, the file's and then what each is here, with copies of the blocks `made`.
fn lay(
    cx: &mut Cx,
    sheet: &SheetId,
    items: Vec<Drawn>,
    (layers, on): (&[LayerDef], &[(LayerId, LayerDef)]),
    made: &[SheetId],
    edits: &mut Vec<Edit>,
) {
    for mut item in items {
        let id = cx.ids.item(None);
        let mut pen = cx.style.pen;
        pen.dash = item.dash;
        let solid = matches!(&item.body, Body::Hatch(h) if h.fill == Fill::Pattern(Pattern::Solid));
        if let Some((_, there)) = on.get(item.layer) {
            // What it does not share with its layer in the file is its own here, and all of it when it is on none.
            let file = &layers[item.layer];
            let same = |shared: bool| shared && !item.loose;
            let look = LayerDef {
                weight: if same(item.weight == file.weight) { there.weight } else { item.weight },
                dash: if same(item.dash == file.dash) { there.dash } else { item.dash },
                colour: if same(item.colour == file.colour) { there.colour } else { item.colour },
                ..there.clone()
            };
            pen = look.onto(pen, matches!(item.body, Body::Path(_)), Own::default());
        } else if solid && !item.mark {
            // In our own ink it would hide what lies under it.
            pen.colour = item.colour.or(pen.colour);
        }
        if matches!(item.body, Body::Hatch(_)) {
            pen.outline = Outline::None;
            if item.colour.is_some() || item.opacity != Opacity::FULL {
                pen.opacity = item.opacity;
            }
        }
        if let Body::View(view) = &mut item.body
            && let Some(block) = view.of.0.parse().ok().and_then(|at: usize| made.get(at))
        {
            view.of = block.clone();
        }
        let layer = on.get(item.layer).filter(|_| !item.loose).map(|l| l.0.clone());
        edits.push(Edit::Add { sheet: sheet.clone(), id: id.clone(), pen, layer, body: item.body });
        if item.place != Place::IDENTITY {
            edits.push(Edit::Place { sheet: sheet.clone(), id, place: item.place });
        }
    }
}

/// The first of many names.
fn some(all: &[String]) -> String {
    let mut out = all[..all.len().min(KINDS)].join(", ");
    if all.len() > KINDS {
        out += &format!(" and {} more", all.len() - KINDS);
    }
    out
}

/// What to try when a building's size came out in mm: many a file states millimetres and is drawn in metres.
fn doubt(size: Vec2, unit: f64) -> Option<String> {
    let (longest, meters) = (size.x.max(size.y), |mm: f64| tenths(mm / unit));
    let building = longest < 200.0 && (5.0..200.0).contains(&(longest / unit));
    let (wide, high) = (meters(size.x), meters(size.y));
    building.then(|| format!("that is small for a building; {wide} by {high} m if it is drawn in metres: choose m"))
}

/// The drawing in a file's text, with the weights it leaves open told in words; the page shows them as rows.
#[cfg(feature = "dxf")]
fn read(text: &str, args: &Value) -> Result<Drawing, String> {
    use ludwig_book::{layer::mm, pen::Colour};
    let answers = FromJson::read(args).map_err(|e: Error| e.to_string())?;
    let mut drawing = ludwig_book::dxf::read::asked(text, &answers)?;
    let named = |colour: Option<Colour>| colour.map_or_else(|| "medium".to_owned(), |c| c.to_string());
    let open = drawing.asks.iter().map(|a| format!("{} {} ({})", named(a.colour), mm(a.weight), a.items));
    let open: Vec<_> = open.collect();
    if !open.is_empty() {
        drawing.notes.push(format!("the file states no line weight for some; by colour: {}", open.join(", ")));
    }
    Ok(drawing)
}

#[cfg(not(feature = "dxf"))]
fn read(_: &str, _: &Value) -> Result<Drawing, String> {
    Err("this module takes a drawing already read, not a file's text".into())
}

fn read_text(text: &str, args: &Value) -> Result<String, String> {
    read(text, args).map(|drawing| json::to_string(&drawing))
}

/// A length to a tenth, without the standard float printer, which the page's module has no room for.
fn tenths(mm: f64) -> String {
    let all = (mm * 10.0).round() as i64;
    if all % 10 == 0 { format!("{}", all / 10) } else { format!("{}.{}", all / 10, all % 10) }
}

/// `INSERT (2), LINE on a hidden layer (3)`.
fn kinds(all: &Keyed<String, usize>) -> String {
    let mut out: Vec<String> = all.iter().take(KINDS).map(|(kind, n)| format!("{kind} ({n})")).collect();
    if all.len() > KINDS {
        out.push(format!("and {} more kinds", all.len() - KINDS));
    }
    out.join(", ")
}

/// A name of the file, which may be longer there than a book has them; room stays for a number.
fn short(name: &str) -> &str {
    name.char_indices().nth(LONGEST - 8).and_then(|(end, _)| name.get(..end)).map_or(name, str::trim_end)
}
