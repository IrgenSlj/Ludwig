//! Restyle by call: lines get another weight, dash or colour than their layer's, as the style keys give what is
//! selected.

use crate::{Command, fields};
use ludwig_book::edit::Edit;
use ludwig_book::json::{Fields, Value};
use ludwig_book::layer::{self, LayerDef, Own};
use ludwig_book::model::{Body, ItemId};
use ludwig_ops::table::ludwig;
use ludwig_sketchbook::pad::{Relayer, Tint};
use ludwig_sketchbook::tool::Cx;
use ludwig_sketchbook::tool::catalogue::{Call, Entry};

pub(crate) const COMMAND: Command = Command::new(
    "Gives items a weight, dash or colour of their own.",
    Entry::program(&ludwig::RESTYLE, Call::new(call, r##"{"items":["wall"],"weight":70,"colour":"#a84a2c"}"##)),
    &[fields::ITEMS, fields::WEIGHT, fields::DASH, fields::COLOUR],
);

/// `{"items": [ids], "weight", "dash", "colour"}`: what is left out stays. A hatch whose colour is `"none"` has no fill.
fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let read = || {
        let f = Fields::of(args)?;
        let (weight, dash) = (f.opt("weight")?, f.opt("dash")?);
        let change = Relayer { weight, dash, colour: f.opt("colour")?, ..Relayer::default() };
        Ok((f.req::<Vec<String>>("items")?, change))
    };
    let (items, change) = read().map_err(|e: ludwig_book::json::Error| e.to_string())?;
    let kept = Own { weight: change.weight.is_none(), dash: change.dash.is_none(), colour: change.colour.is_none() };
    if kept.weight && kept.dash && kept.colour {
        return Err("give `weight`, `dash` or `colour`".into());
    }
    let tint = change.colour;
    let look = change.onto(&LayerDef::new(String::new()));
    let sheet = cx.active().ok_or("no sheet is open")?;
    let mut edits = Vec::new();
    for id in items.into_iter().map(ItemId) {
        let item =
            sheet.item(&id).filter(|i| !i.meta.deleted).ok_or_else(|| format!("{} is not on this sheet", id.0))?;
        let line = layer::ruled(&item.body);
        if !(line || kept.weight && kept.dash) {
            return Err(format!("{} is no line: only its `colour` can change", id.0));
        }
        let was = cx.book.pen(item);
        let mut pen = look.onto(was, line, kept);
        if matches!(item.body, Body::Hatch(_)) {
            // A fill comes and goes with its colour.
            pen = tint.map_or(pen, |t| t.change().apply(pen));
        } else if tint == Some(Tint::None) {
            return Err(format!("{} is no hatch: only a hatch can be without a colour", id.0));
        }
        let pen = item.body.keeps(pen);
        if !kept.weight && layer::weight(pen) != look.weight {
            let (from, to) = (layer::mm(layer::lightest(was)), layer::mm(LayerDef::HEAVIEST));
            return Err(format!("this line's thickness is from {from} to {to}"));
        }
        if pen != was {
            edits.push(Edit::Restyle { sheet: cx.sheet.clone(), id, pen });
        }
    }
    Ok(edits)
}
