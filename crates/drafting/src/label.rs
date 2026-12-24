//! Labels by call: text in the lettering, new at a point or said again (PLAN D1). By hand the text tool of a drawing
//! mode types one ([`ludwig_sketchbook::tool::Writer`]).

use crate::fields;
use crate::refs::{Ref, TOL};
use ludwig_book::edit::Edit;
use ludwig_book::json::{Fields, Value};
use ludwig_book::model::{BASELINE, Body, CAPITAL, ItemId, Note};
use ludwig_book::typed::HIGH;
use ludwig_ops::table::{ludwig, shared};
use ludwig_plane::letter::{self, Unset};
use ludwig_sketchbook::tool::Cx;
use ludwig_sketchbook::tool::catalogue::{Call, Entry, Field, Kind, Takes};
use ludwig_sketchbook::{Point2, Vec2};

const HEIGHT: Field = (
    "height",
    r#"{"type":"number","exclusiveMinimum":0,"description":"How high a label's capitals are, in the sheet's units: 3.5 on a page is usual. Label a figure on the page that shows it: a view shows no text."}"#,
);

/// The command as it is offered.
pub(crate) const TYPEWRITER_ENTRY: Entry = Entry::of(
    &ludwig::TYPEWRITER,
    Kind::Typed(Call::new(typed_call, r#"{"text":"Dear all,\nthe oak is in.","start":[20,250]}"#)),
);

/// What a program writes to call `typewriter`.
pub(crate) const TYPEWRITER_TAKES: Takes =
    Takes { id: "typewriter", fields: &[fields::TEXT, HEIGHT, fields::START, fields::MIDDLE] };

/// The command as it is offered.
pub(crate) const TEXT_ENTRY: Entry = Entry::of(
    &shared::TEXT,
    Kind::Label(Call::new(call, r#"{"text":"Living room\n24.5 m²","middle":[105,150],"height":3.5}"#)),
);

/// What a program writes to call `text`.
pub(crate) const TEXT_TAKES: Takes =
    Takes { id: "text", fields: &[fields::TEXT, HEIGHT, fields::START, fields::MIDDLE, fields::ITEM] };

/// `{"text", "height", "start"}` or `"middle"` in its place: a label whose capitals are `height` high, its first
/// line's base line starting at a point or its box centred on one. `{"item", "text"}`: a label says something else.
pub(crate) fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    write(args, cx, false)
}

/// The same on a typewriter's type; on paper its letters are ten to the inch when no height is given.
pub(crate) fn typed_call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    write(args, cx, true)
}

fn write(args: &Value, cx: &mut Cx, typed: bool) -> Result<Vec<Edit>, String> {
    let fields = Fields::of(args).map_err(|e| e.to_string())?;
    let read = |e: ludwig_book::json::Error| e.to_string();
    let text: String = fields.req("text").map_err(read)?;
    let text = text.trim_end().to_owned();
    if text.trim().is_empty() {
        return Err("a label needs some text".into());
    }
    for line in text.split('\n') {
        if let Err(Unset::Char(c)) = letter::width(line, CAPITAL) {
            return Err(format!("the lettering has no '{c}'"));
        }
    }
    let sheet = cx.sheet.clone();
    let (start, middle) = (fields.opt::<Ref>("start").map_err(read)?, fields.opt::<Ref>("middle").map_err(read)?);
    let height: Option<f64> = fields.opt("height").map_err(read)?;
    if let Some(item) = fields.opt::<String>("item").map_err(read)? {
        if start.is_some() || middle.is_some() || height.is_some() {
            return Err("item changes what a label says; move and scale change where it is and its size".into());
        }
        let found = cx.active().and_then(|s| s.item(&ItemId(item.clone())));
        return match found.map(|i| &i.body) {
            Some(Body::Note(n)) if n.lettered => {
                Ok(vec![Edit::Retext { sheet, id: ItemId(item), text, extent: Vec2::ZERO }])
            }
            _ => Err(format!("{item} is not a label on this sheet")),
        };
    }
    let paper = cx.active().and_then(|s| s.head.anchor.paper_per_unit());
    let height = height
        .or(paper.filter(|_| typed).map(|k| HIGH / k))
        .filter(|h| h.is_finite() && *h > 0.0)
        .ok_or("a label needs a height above zero")?;
    let em = height / CAPITAL;
    let note = if typed { Note::typed } else { Note::label }(text, Point2::ORIGIN, em);
    let resolve = |r: &Ref, name: &str| {
        crate::call::curves(cx).resolve(r, TOL).ok_or(format!("{name} does not resolve on the sheet's curves"))
    };
    let at = match (start, middle) {
        // From the box's top left to the start of the first base line, and to the box's middle.
        (Some(p), None) => resolve(&p, "start")? - (note.text_at() - Point2::ORIGIN) + Vec2::new(0.0, BASELINE * em),
        (None, Some(p)) => resolve(&p, "middle")? - Vec2::new(note.extent.x, -note.extent.y) * 0.5,
        _ => return Err("say where the label goes: start or middle".into()),
    };
    let id = cx.ids.item(cx.book.sheet(cx.sheet));
    Ok(vec![Edit::Add { sheet, id, pen: cx.style.pen, layer: cx.layer.clone(), body: Body::Note(Note { at, ..note }) }])
}
