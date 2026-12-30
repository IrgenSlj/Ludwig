//! Kept views by call (W2a): a place to look at the solids from is kept, changed or removed by its name. By hand the
//! same call is made beside the places to look from, in 3D. And what the view in hand shows of the solids (V155), by hand in
//! the list of views.

use crate::Command;
use crate::fields;
use crate::section_line;
use ludwig_book::dress::Dress;
use ludwig_book::edit::Edit;
use ludwig_book::eye::{EyeDef, Stand};
use ludwig_book::json::{Error, Fields, Value};
use ludwig_book::layer::LayerId;
use ludwig_ops::table::ludwig;
use ludwig_sketchbook::tool::Cx;
use ludwig_sketchbook::tool::catalogue::{Call, Entry};

pub(crate) const COMMAND: Command = Command::new(
    "Keeps a view of the solids, or sets what a drawn one shows.",
    Entry::program(
        &ludwig::VIEW,
        Call::new(
            call,
            r#"{"kept":"From the street","stand":{"middle":[3000,2000,1600],"turn":240,"tilt":0,"height":9000,"perspective":true}}"#,
        ),
    ),
    &[
        (
            "kept",
            r#"{"type":"string","minLength":1,"description":"The name of a view of the solids that the project keeps: a new one with stand, or one kept before."}"#,
        ),
        (
            "stand",
            r#"{"type":"object","properties":{"middle":{"type":"array","items":{"type":"number","minimum":-10000000,"maximum":10000000},"minItems":3,"maxItems":3,"description":"The point of the model in the middle of the view, x, y, z in mm; z is up."},"turn":{"type":"number","description":"Degrees the eye stands round the upright axis from +x: -90 looks along +y."},"tilt":{"type":"number","minimum":-90,"maximum":90,"description":"Degrees the eye stands above the middle: 90 looks straight down."},"height":{"type":"number","exclusiveMinimum":0,"description":"How many mm of the model show from top to bottom, at the middle."},"perspective":{"type":"boolean","description":"Omit for a parallel view."},"lens":{"type":"number","minimum":8,"maximum":1200,"description":"In perspective, the focal length in mm before a picture 24 mm high: 24 sees wide, 85 a detail. Omit for 28."},"upright":{"type":"boolean","description":"Whether upright lines stay upright in perspective, however it looks up or down, at most 60 degrees. Omit for false."},"format":{"type":"array","items":{"type":"number","exclusiveMinimum":0},"minItems":2,"maxItems":2,"description":"How wide the picture is to how high, as [3, 2]. Omit for as wide as the window."}},"required":["middle","turn","tilt","height"],"additionalProperties":false,"description":"Where the solids are looked at from."}"#,
        ),
        (
            "dress",
            r#"{"type":"object","properties":{"style":{"enum":["paper","white","see-through","lines","element"]},"by":{"type":"string","minLength":1,"description":"For element, what its colours go by: role, material, layer, level or the name of a property. Omit for role."},"figures":{"type":"boolean","description":"Whether the lines drawn on the plans, sections and elevations are seen in their place among the solids. Omit for false."}},"required":["style"],"additionalProperties":false,"description":"What the solids look like in a kept view. Omit it on a new one for paper."}"#,
        ),
        (
            "without",
            r#"{"type":"array","items":{"type":"string","minLength":1},"maxItems":200,"description":"The names of the layers a kept view leaves out; [] shows all again."}"#,
        ),
        fields::NAME,
        fields::REMOVE,
        (
            "beyond",
            r#"{"type":"boolean","description":"Whether the section or floor plan in hand shows what lies beyond its cut, not the cut alone. Given without kept."}"#,
        ),
        (
            "hidden_lines",
            r#"{"type":"boolean","description":"Whether the section, elevation or floor plan in hand shows, dashed, the lines that are hidden from there; true shows what lies beyond the cut too. Given without kept."}"#,
        ),
    ],
);

/// `{"kept": "From the street", "stand": {"middle": [x, y, z], "turn", "tilt", "height", "perspective", "lens", "upright", "format"}}`
/// keeps a view, or has the kept one of that name look from there; `"name"` calls it otherwise, `"dress": {"style", "by"}` says what
/// the solids look like in it, and `"without": ["Roof"]` which layers it leaves out. `{"kept", "remove": true}` removes it.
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
        let without = f.opt::<Vec<String>>("without")?;
        Ok((f.req::<String>("kept")?, stand, dress, without, f.opt::<String>("name")?, f.or("remove", false)?))
    };
    let (kept, stand, dress, without, name, remove) = read().map_err(|e: Error| e.to_string())?;
    let kept = kept.trim();
    let missing = || {
        let names: Vec<&str> = cx.book.live_eyes().map(|e| &*e.def.name).collect();
        let there = if names.is_empty() { "none is kept yet".into() } else { format!("kept: {}", names.join(", ")) };
        format!("no view is kept as {kept} ({there}); `stand` keeps one")
    };
    let found = cx.book.eye_named(kept, None);
    if remove {
        return match (found, stand, dress, without, name) {
            (Some(eye), None, None, None, None) => Ok(vec![Edit::DeleteEye { id: eye.id() }]),
            (None, ..) => Err(missing()),
            _ => Err("`remove` is given alone with `kept`".into()),
        };
    }
    let called = |was: &str| name.as_deref().map_or(was, str::trim).to_owned();
    let without = without.map(|names| names.iter().map(|n| layer(cx, n)).collect::<Result<Vec<_>, _>>()).transpose()?;
    match (found, stand) {
        (Some(eye), stand) => {
            let dress = dress.unwrap_or_else(|| eye.def.dress.clone());
            let without = without.unwrap_or_else(|| eye.def.without.clone());
            let def = EyeDef { name: called(&eye.def.name), stand: stand.unwrap_or(eye.def.stand), dress, without };
            Ok((def != eye.def).then(|| Edit::SetEye { id: eye.id(), def }).into_iter().collect())
        }
        (None, Some(stand)) => {
            let (dress, without) = (dress.unwrap_or_default(), without.unwrap_or_default());
            let def = EyeDef { name: called(kept), stand, dress, without };
            Ok(vec![Edit::AddEye { id: cx.ids.eye(cx.book), def }])
        }
        (None, None) => Err(missing()),
    }
}

fn layer(cx: &Cx, name: &str) -> Result<LayerId, String> {
    let found = cx.book.layer_named(name.trim(), None).map(|l| l.id());
    found.ok_or_else(|| {
        let there: Vec<&str> = cx.book.live_layers().map(|l| &*l.def.name).collect();
        format!("no layer is called {name} (there: {})", there.join(", "))
    })
}
