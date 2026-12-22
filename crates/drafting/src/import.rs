//! A DXF file as a figure, by call (PLAN D2d): what the file's model holds, at true size, on a sheet of its own. What
//! the reader ([`ludwig_book::dxf::read`]) passes over, changes or moves is named in the proposal's notes.

use crate::figure;
use ludwig_book::dxf::read::{self, Drawing, Unread};
use ludwig_book::edit::Edit;
use ludwig_book::json::{Error, Fields, Value};
use ludwig_book::keyed::Keyed;
use ludwig_book::model::Place;
use ludwig_sketchbook::tool::Cx;

const UNITS: &str = "mm, cm, m, in or ft";
/// Kinds a note spells out: a file may name any number.
const KINDS: usize = 20;

/// `{"dxf": text, "name": text}`, with `"unit"` for a file that does not state its own or states it wrong.
pub(crate) fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let fields = Fields::of(args).map_err(|e| e.to_string())?;
    let said = |e: Error| e.to_string();
    let text: String = fields.req("dxf").map_err(said)?;
    let unit = match fields.opt::<String>("unit").map_err(said)? {
        Some(name) => Some(read::unit(&name).ok_or_else(|| format!("the unit is {UNITS}"))?),
        None => None,
    };
    let (sheet, new) = figure::new(fields.req("name").map_err(said)?, cx)?;
    let Drawing { items, unread, changed, moved, .. } = read::read(&text, unit).map_err(|why| match why {
        Unread::NoUnit => format!("{why}: {UNITS}"),
        _ => why.to_string(),
    })?;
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
        edits.push(Edit::Add { sheet: sheet.clone(), id: id.clone(), pen, body: item.body });
        if item.place != Place::IDENTITY {
            edits.push(Edit::Place { sheet: sheet.clone(), id, place: item.place });
        }
    }
    Ok(edits)
}

/// `INSERT (2), LINE on a hidden layer (3)`.
fn kinds(all: &Keyed<String, usize>) -> String {
    let mut out: Vec<String> = all.iter().take(KINDS).map(|(kind, n)| format!("{kind} ({n})")).collect();
    if all.len() > KINDS {
        out.push(format!("and {} more kinds", all.len() - KINDS));
    }
    out.join(", ")
}
