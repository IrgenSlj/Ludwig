//! Kept views by call (PLAN W2a): a place to look at the solids from is kept, changed or removed by its name. By hand the
//! same call is made beside the places to look from, in 3D. And what the view in hand shows of the solids (V155), by hand in
//! the list of views.

use crate::section_line;
use ludwig_book::dress::Dress;
use ludwig_book::edit::Edit;
use ludwig_book::eye::{EyeDef, Stand};
use ludwig_book::json::{Error, Fields, Value};
use ludwig_sketchbook::tool::Cx;

/// `{"kept": "From the street", "stand": {"middle": [x, y, z], "turn", "tilt", "height", "perspective"}}` keeps a view, or
/// has the kept one of that name look from there; `"name"` calls it otherwise, and `"dress": {"style", "by"}` says what the solids
/// look like in it. `{"kept", "remove": true}` removes it.
/// `{"beyond": true, "hidden_lines": false}`, one or both, is for the section, elevation or floor plan in hand.
pub(crate) fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    if !cx.layered {
        return Err("a sketch has no 3D".into());
    }
    let switches = || {
        let f = Fields::of(args)?;
        Ok((f.opt::<bool>("beyond")?, f.opt::<bool>("hidden_lines")?, f.get("kept")?.is_some()))
    };
    match switches().map_err(|e: Error| e.to_string())? {
        (None, None, _) => {}
        (.., true) => {
            return Err("`beyond` and `hidden_lines` are for the drawing in hand, given without `kept`".into());
        }
        (beyond, hidden, false) => return section_line::switch(cx, beyond, hidden),
    }
    let read = || {
        let f = Fields::of(args)?;
        let (stand, dress) = (f.opt::<Stand>("stand")?, f.opt::<Dress>("dress")?);
        Ok((f.req::<String>("kept")?, stand, dress, f.opt::<String>("name")?, f.or("remove", false)?))
    };
    let (kept, stand, dress, name, remove) = read().map_err(|e: Error| e.to_string())?;
    let kept = kept.trim();
    let missing = || {
        let names: Vec<&str> = cx.book.live_eyes().map(|e| &*e.def.name).collect();
        let there = if names.is_empty() { "none is kept yet".into() } else { format!("kept: {}", names.join(", ")) };
        format!("no view is kept as {kept} ({there}); `stand` keeps one")
    };
    let found = cx.book.eye_named(kept, None);
    if remove {
        return match (found, stand, dress, name) {
            (Some(eye), None, None, None) => Ok(vec![Edit::DeleteEye { id: eye.id() }]),
            (None, ..) => Err(missing()),
            _ => Err("`remove` is given alone with `kept`".into()),
        };
    }
    let called = |was: &str| name.as_deref().map_or(was, str::trim).to_owned();
    match (found, stand) {
        (Some(eye), stand) => {
            let dress = dress.unwrap_or_else(|| eye.def.dress.clone());
            let def = EyeDef { name: called(&eye.def.name), stand: stand.unwrap_or(eye.def.stand), dress };
            Ok((def != eye.def).then(|| Edit::SetEye { id: eye.id(), def }).into_iter().collect())
        }
        (None, Some(stand)) => {
            let def = EyeDef { name: called(kept), stand, dress: dress.unwrap_or_default() };
            Ok(vec![Edit::AddEye { id: cx.ids.eye(cx.book), def }])
        }
        (None, None) => Err(missing()),
    }
}
