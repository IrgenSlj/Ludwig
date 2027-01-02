//! Kept views by call (W2a): a place to look at the solids from is kept, changed or removed by its name. By hand the
//! same call is made beside the places to look from, in 3D. And what the view in hand shows of the solids (V155), by hand in
//! the list of views.

use crate::Command;
use crate::fields;
use crate::section_line;
use ludwig_book::dress::Dress;
use ludwig_book::edit::Edit;
use ludwig_book::eye::{Eye, EyeDef, EyeId, Stand};
use ludwig_book::json::{Error, Fields, FromJson, Value};
use ludwig_book::layer::LayerId;
use ludwig_book::model::{ItemId, Sheet};
use ludwig_book::walk::{EYE, PACE, Rail, Walk};
use ludwig_book::{Point3, placed};
use ludwig_ops::table::ludwig;
use ludwig_sketchbook::tool::Cx;
use ludwig_sketchbook::tool::catalogue::{Call, Entry};

pub(crate) const COMMAND: Command = Command::new(
    "Keeps a view, or sets what a drawn one shows.",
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
            r#"{"type":"object","properties":{"style":{"enum":["model","white","x-ray","element"],"description":"model: in their own colours. x-ray: seen through, as xray says."},"by":{"type":"string","minLength":1,"description":"For element, what its colours go by: role, material, layer, level or the name of a property. Omit for role."},"light":{"enum":["soft","drawing","sun"],"description":"Whether shadows fall: soft has none, drawing from the upper left, sun from where sun says. Omit for soft."},"sun":{"type":"array","items":{"type":"number"},"minItems":2,"maxItems":2,"description":"Degrees the sun stands round the upright axis from +x, and above the ground, 1 to 90."},"shadows":{"type":"array","items":{"type":"number"},"minItems":2,"maxItems":2,"description":"How strong shadows are, 0 to 200 percent of the usual, and how warm, from -100, blue, to 100, brown. Omit for [100, 0]."},"lines":{"type":"array","items":{"type":"number","minimum":0,"maximum":8},"minItems":2,"maxItems":2,"description":"How wide lines are, px: round the solids, where 0 is no wider than within, and within them, where 0 is none; 0.5 is the thinnest. Omit for what the style has."},"xray":{"type":"array","items":{"type":"number","minimum":0,"maximum":100},"minItems":3,"maxItems":3,"description":"Of x-ray, percent: how much there is of the faces, where 0 is a wireframe, how white they are, and how much what lies farther off fades. Omit for [5, 0, 50]."},"figures":{"type":"boolean","description":"Whether the lines drawn on the plans, sections and elevations are seen in their place among the solids. Omit for false."}},"required":["style"],"additionalProperties":false,"description":"What the solids look like in a kept view. Omit it on a new one for model."}"#,
        ),
        (
            "without",
            r#"{"type":"array","items":{"type":"string","minLength":1},"maxItems":200,"description":"The names of the layers a kept view leaves out; [] shows all again."}"#,
        ),
        (
            "walk",
            r#"{"type":"object","properties":{"line":{"type":"string","minLength":1,"description":"The id of a line, an arc or a curve on a plan: the eye goes along it, and follows when it is changed."},"through":{"type":"array","items":{"type":"string","minLength":1},"minItems":2,"maxItems":200,"description":"In place of line, the names of the kept views it goes through, in order."},"eye":{"type":"number","minimum":0,"maximum":1000000,"description":"How many mm the eye is above the line. Omit for 1600."},"back":{"type":"boolean","description":"Whether it goes from the line's end to its start. Omit for false."},"pace":{"type":"number","minimum":0.05,"maximum":100,"description":"Metres a second. Omit for 1.4."}},"additionalProperties":false,"description":"Has the kept view go along instead of standing still: a walk, with line or through. Its stand, if given, says only the lens, the tilt and the format. To stand still again, give stand without it."}"#,
        ),
        (
            "standing",
            r#"{"enum":["top","front","back","left","right","section_front","section_right"],"description":"Alone: opens that view, or section through the middle, which every project has."}"#,
        ),
        fields::NAME,
        fields::FOLDER,
        ("nth", r#"{"type":"integer","minimum":1,"description":"Its place in the order of the kept views, from 1."}"#),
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
/// keeps a view, or has the kept one of that name look from there; `"name"` calls it otherwise, `"folder"` files it in the list,
/// `"dress": {"style", "by", "light", "sun", "shadows", "lines", "xray"}` says what the solids look like in it, `"without": ["Roof"]` which layers it leaves out, and
/// `"nth": 1` where it comes among them. `"walk": {"line": "i7", "eye", "back", "pace"}` or `{"through": ["Street", "Hall"]}` has it go
/// along ([`ludwig_book::walk`]). `{"kept", "remove": true}` removes it.
/// `{"standing": "section_front"}` opens a view that every project has ([`ludwig_book::section::standing`]).
/// `{"beyond": true, "hidden_lines": false}`, one or both, is for the section, elevation or floor plan in hand.
pub(crate) fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    if !cx.layered {
        return Err("a sketch has no 3D".into());
    }
    if let Some(name) = args.get("standing") {
        return section_line::standing(cx, name.as_str().unwrap_or_default());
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
        let nth = f.opt::<u32>("nth")?;
        if nth == Some(0) {
            return Err(Error::new("`nth` counts from 1"));
        }
        let called = (f.opt::<String>("name")?, f.opt::<String>("folder")?);
        let walk = f.opt::<Goes>("walk")?;
        Ok((f.req::<String>("kept")?, stand, dress, without, called, nth, walk, f.or("remove", false)?))
    };
    let (kept, stand, dress, without, (name, folder), nth, walk, remove) = read().map_err(|e: Error| e.to_string())?;
    let kept = kept.trim();
    let missing = || {
        let names: Vec<&str> = cx.book.live_eyes().map(|e| &*e.def.name).collect();
        let there = if names.is_empty() { "none is kept yet".into() } else { format!("kept: {}", names.join(", ")) };
        format!("no view is kept as {kept} ({there}); `stand` keeps one")
    };
    let found = cx.book.eye_named(kept, None);
    if remove {
        return match (found, stand, dress, without, (name, folder), nth, walk) {
            (Some(eye), None, None, None, (None, None), None, None) => Ok(vec![Edit::DeleteEye { id: eye.id() }]),
            (None, ..) => Err(missing()),
            _ => Err("`remove` is given alone with `kept`".into()),
        };
    }
    let called = |was: &str| name.as_deref().map_or(was, str::trim).to_owned();
    let without = without.map(|names| names.iter().map(|n| layer(cx, n)).collect::<Result<Vec<_>, _>>()).transpose()?;
    let walk = walk.map(|goes| goes.walk(cx, found.and_then(|eye| eye.def.walk.as_ref()))).transpose()?;
    let in_folder = |was: Option<&String>| match &folder {
        Some(name) => Some(name.trim().to_owned()).filter(|name| !name.is_empty()),
        None => was.cloned(),
    };
    // A new walk looks level through the usual lens.
    let stand = stand.or_else(|| (walk.is_some() && found.is_none()).then(level));
    let (id, change) = match (found, stand) {
        (Some(eye), stand) => {
            let dress = dress.unwrap_or_else(|| eye.def.dress.clone());
            let without = without.unwrap_or_else(|| eye.def.without.clone());
            let walk = walk.or_else(|| eye.def.walk.clone().filter(|_| stand.is_none()));
            let (name, folder) = (called(&eye.def.name), in_folder(eye.def.folder.as_ref()));
            let def = EyeDef { name, stand: stand.unwrap_or(eye.def.stand), dress, without, walk, folder };
            (eye.id(), (def != eye.def).then(|| Edit::SetEye { id: eye.id(), def }))
        }
        (None, Some(stand)) => {
            let (dress, without) = (dress.unwrap_or_default(), without.unwrap_or_default());
            let def = EyeDef { name: called(kept), stand, dress, without, walk, folder: in_folder(None) };
            let id = cx.ids.eye(cx.book);
            (id.clone(), Some(Edit::AddEye { id, def }))
        }
        (None, None) => return Err(missing()),
    };
    let mut edits: Vec<Edit> = change.into_iter().collect();
    if let Some(nth) = nth {
        edits.extend(sorted(cx, &id, nth as usize));
    }
    Ok(edits)
}

fn level() -> Stand {
    Stand::new(Point3::new(0.0, 0.0, EYE), [180.0, 0.0], 3000.0, true)
}

/// A walk as a call says it: its views by their names, its line by its id.
struct Goes {
    line: Option<String>,
    through: Option<Vec<String>>,
    eye: Option<f64>,
    back: Option<bool>,
    pace: f64,
}

impl FromJson for Goes {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let pace = f.or("pace", PACE)?;
        Ok(Self { line: f.opt("line")?, through: f.opt("through")?, eye: f.opt("eye")?, back: f.opt("back")?, pace })
    }
}

impl Goes {
    fn walk(self, cx: &Cx, was: Option<&Walk>) -> Result<Walk, String> {
        let by = match (self.line, self.through) {
            (Some(line), None) => {
                let line = ItemId(line);
                let has = |s: &&Sheet| s.own().any(|i| i.meta.id == line.0);
                // An id may be on more sheets than one: the line it has comes first, then the sheet in hand.
                let had = was.and_then(|w| w.by.line()).filter(|(_, l)| **l == line).map(|(on, _)| on.clone());
                let live = || cx.book.sheets.iter().filter(|s| !s.head.meta.deleted);
                let there = || cx.active().filter(has).or_else(|| live().find(|s| has(s) && placed::stands(s)));
                let on = had.or_else(|| there().map(Sheet::id));
                let on = on.ok_or_else(|| format!("no line has the id {}", line.0))?;
                Rail::Line { on, line, eye: self.eye.unwrap_or(EYE), back: self.back.unwrap_or(false) }
            }
            (None, Some(names)) => {
                if self.eye.is_some() || self.back.is_some() {
                    return Err("`eye` and `back` are for a walk along a `line`".into());
                }
                let id = |name: &String| {
                    let there = cx.book.eye_named(name, None).map(Eye::id);
                    there.ok_or_else(|| format!("no view is kept as {name}, for the walk to go through"))
                };
                Rail::Through(names.iter().map(id).collect::<Result<_, _>>()?)
            }
            _ => return Err("a walk goes along a `line` or `through` kept views, one of the two".into()),
        };
        Ok(Walk { by, pace: self.pace })
    }
}

/// What puts a view at the `nth` place, the last one at most. Two kept apart may have one key: those of the neighbour's
/// key that follow are put after it again, in their order.
fn sorted(cx: &Cx, id: &EyeId, nth: usize) -> Vec<Edit> {
    let before: Vec<&Eye> = cx.book.live_eyes().collect();
    let others: Vec<&Eye> = before.iter().copied().filter(|e| e.id() != *id).collect();
    let at = nth.saturating_sub(1).min(others.len());
    if before.iter().position(|e| e.id() == *id).unwrap_or(others.len()) == at {
        return vec![];
    }
    let last = at.checked_sub(1).map(|i| others[i]);
    let mut after = last.map(Eye::id);
    let same = others[at..].iter().take_while(|e| last.is_some_and(|l| l.meta.order == e.meta.order));
    let ids = std::iter::once(id.clone()).chain(same.map(|e| e.id()));
    ids.map(|id| Edit::MoveEye { id: id.clone(), after: after.replace(id) }).collect()
}

fn layer(cx: &Cx, name: &str) -> Result<LayerId, String> {
    let found = cx.book.layer_named(name.trim(), None).map(|l| l.id());
    found.ok_or_else(|| {
        let there: Vec<&str> = cx.book.live_layers().map(|l| &*l.def.name).collect();
        format!("no layer is called {name} (there: {})", there.join(", "))
    })
}
