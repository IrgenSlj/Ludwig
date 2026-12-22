//! A DXF file as a figure, by call (PLAN D2d): what the file's model holds, at true size, on a sheet of its own. What
//! the reader ([`ludwig_book::dxf::read`]) passes over, changes or moves is named in the proposal's notes.
//!
//! A native build reads the file's text itself. The page's drafting module is built without the feature `dxf`, so it
//! does not hold the reader: the files module reads there, and the call takes the drawing it read.

use crate::figure;
use ludwig_book::Vec2;
use ludwig_book::dxf::drawing::Drawing;
use ludwig_book::edit::Edit;
use ludwig_book::json::{Error, Fields, FromJson, Value};
use ludwig_book::keyed::Keyed;
use ludwig_book::model::{Body, Place};
use ludwig_book::pen::{Opacity, Outline};
use ludwig_sketchbook::tool::Cx;

/// Kinds a note spells out: a file may name any number.
const KINDS: usize = 20;

/// `{"dxf": text, "name": text}`, with `"unit"` for a file that does not state its own or states it wrong; or as `dxf` the
/// drawing already read from it in that unit.
pub(crate) fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let fields = Fields::of(args).map_err(|e| e.to_string())?;
    let said = |e: Error| e.to_string();
    let unit = fields.opt::<String>("unit").map_err(said)?;
    let drawing = match fields.need("dxf").map_err(said)? {
        Value::Str(text) => read(text, unit.as_deref())?,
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
    let Drawing { items, unread, changed, moved, .. } = drawing;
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
    for item in items {
        let id = cx.ids.item(None);
        let mut pen = cx.style.pen;
        pen.dash = item.dash;
        if matches!(item.body, Body::Hatch(_)) {
            // One without a colour of its own is drawn in our pen, as the lines are.
            pen.outline = Outline::None;
            if item.colour.is_some() || item.opacity != Opacity::FULL {
                pen.opacity = item.opacity;
            }
            pen.colour = item.colour.or(pen.colour);
        }
        edits.push(Edit::Add { sheet: sheet.clone(), id: id.clone(), pen, layer: None, body: item.body });
        if item.place != Place::IDENTITY {
            edits.push(Edit::Place { sheet: sheet.clone(), id, place: item.place });
        }
    }
    Ok(edits)
}

/// What to try when a building's size came out in mm: many a file states millimetres and is drawn in metres.
fn doubt(size: Vec2, unit: f64) -> Option<String> {
    let (longest, meters) = (size.x.max(size.y), |mm: f64| tenths(mm / unit));
    let building = longest < 200.0 && (5.0..200.0).contains(&(longest / unit));
    let (wide, high) = (meters(size.x), meters(size.y));
    building.then(|| format!("that is small for a building; {wide} by {high} m if it is drawn in metres: choose m"))
}

#[cfg(feature = "dxf")]
fn read(text: &str, unit: Option<&str>) -> Result<Drawing, String> {
    ludwig_book::dxf::read::asked(text, unit)
}

#[cfg(not(feature = "dxf"))]
fn read(_: &str, _: Option<&str>) -> Result<Drawing, String> {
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
