//! A DXF file as a figure, by call (PLAN D2d): what the file's model holds, at true size, on a sheet of its own. What
//! the reader ([`ludwig_book::dxf::read`]) passes over, changes or moves is named in the proposal's notes.
//!
//! A native build reads the file's text itself. The page's drafting module is built without the feature `dxf`, so it
//! does not hold the reader: the files module reads there, and the call takes the drawing it read.

use crate::figure;
use ludwig_book::Vec2;
use ludwig_book::dxf::drawing::Drawing;
use ludwig_book::edit::Edit;
use ludwig_book::hatch::Pattern;
use ludwig_book::json::{Error, Fields, FromJson, Value};
use ludwig_book::keyed::Keyed;
use ludwig_book::layer::{LayerDef, LayerId, Own};
use ludwig_book::model::{Body, Fill, Place};
use ludwig_book::pen::{Opacity, Outline};
use ludwig_sketchbook::tool::Cx;

/// Kinds a note spells out: a file may name any number.
const KINDS: usize = 20;

/// `{"dxf": text, "name": text}`, with `"unit"` for a file that does not state its own or states it wrong and `"weights"` for
/// one that states no line weights; or as `dxf` the drawing already read from it with those. Its layers join the project's:
/// what lies on one whose name is there already follows that one's look. A sketch has no layers, and its lines are in the
/// hand's ink.
pub(crate) fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let fields = Fields::of(args).map_err(|e| e.to_string())?;
    let said = |e: Error| e.to_string();
    let unit = fields.opt::<String>("unit").map_err(said)?;
    let drawing = match fields.need("dxf").map_err(said)? {
        Value::Str(text) => read(text, args)?,
        read => Drawing::read(read).map_err(|e| said(e.in_field("dxf")))?,
    };
    let (sheet, new) = figure::new(fields.req("name").map_err(said)?, cx)?;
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
    let Drawing { items, layers, unread, changed, moved, notes, .. } = drawing;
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
                    edits.push(Edit::AddLayer { id: id.clone(), def: LayerDef { locked: false, ..def.clone() } });
                    (id, def.clone())
                }
            });
        }
    }
    if !joined.is_empty() {
        cx.notes.push(format!("there already, and what is read follows their look: {}", joined.join(", ")));
    }
    for item in items {
        let id = cx.ids.item(None);
        let mut pen = cx.style.pen;
        pen.dash = item.dash;
        let solid = matches!(&item.body, Body::Hatch(h) if h.fill == Fill::Pattern(Pattern::Solid));
        if let Some((_, there)) = on.get(item.layer) {
            // What it does not share with its layer in the file is its own here.
            let file = &layers[item.layer];
            let look = LayerDef {
                weight: if item.weight == file.weight { there.weight } else { item.weight },
                dash: if item.dash == file.dash { there.dash } else { item.dash },
                colour: if item.colour == file.colour { there.colour } else { item.colour },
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
        let layer = on.get(item.layer).map(|l| l.0.clone());
        edits.push(Edit::Add { sheet: sheet.clone(), id: id.clone(), pen, layer, body: item.body });
        if item.place != Place::IDENTITY {
            edits.push(Edit::Place { sheet: sheet.clone(), id, place: item.place });
        }
    }
    // A lock goes on last: nothing is laid on a locked layer.
    let locked = on.into_iter().zip(&layers).filter(|((id, _), def)| def.locked && cx.book.layer(id).is_none());
    edits.extend(locked.map(|((id, _), def)| Edit::SetLayer { id, def: def.clone() }));
    Ok(edits)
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
