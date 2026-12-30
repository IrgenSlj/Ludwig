//! The project's materials by call (4.6): one is taken from the library, made or changed by its name, or removed. By hand the
//! same calls are made in the window Materials. A solid is given one by `describe`.

use crate::Command;
use crate::fields;
use ludwig_book::edit::Edit;
use ludwig_book::json::{Error, Fields, Value};
use ludwig_book::matter::{MadeOf, Matter, MatterDef};
use ludwig_book::model::Book;
use ludwig_book::pen::Colour;
use ludwig_material::catalogue::Material;
use ludwig_material::look::{LIBRARY, Look, known_as};
use ludwig_ops::table::ludwig;
use ludwig_sketchbook::tool::Cx;
use ludwig_sketchbook::tool::catalogue::{Call, Entry};

pub(crate) const COMMAND: Command = Command::new(
    "Makes or changes a material.",
    Entry::program(
        &ludwig::MATERIAL,
        Call::new(call, r##"{"material":"Larch","made_as":"LW-TIMBER","colour":"#c89b6a","gloss":0.2}"##),
    ),
    &[
        fields::MATERIAL,
        (
            "made_as",
            r#"{"enum":["LW-MASONRY","LW-STONE","LW-CONCRETE","LW-RC","LW-PRECAST","LW-LWC","LW-PLASTER","LW-SEALANT","LW-METAL","LW-TIMBER","LW-PANEL","LW-GLASS","LW-GROUND","LW-MADEGROUND","LW-SAND"],"description":"Its kind, which gives the hatch where it is cut. A new one that the library has not needs it."}"#,
        ),
        fields::COLOUR,
        (
            "gloss",
            r#"{"type":"number","minimum":0,"maximum":1,"description":"From 0, matt, to 1, a mirror. Kept for pictures with light; 3D does not show it yet."}"#,
        ),
        (
            "metal",
            r#"{"type":"boolean","description":"Whether it shines as a metal does. Kept for pictures with light; 3D does not show it yet."}"#,
        ),
        (
            "clear",
            r#"{"type":"number","minimum":0,"exclusiveMaximum":1,"description":"How much of what is behind it is seen: 0 nothing, 0.78 through clear glass."}"#,
        ),
        fields::RENAME,
        fields::REMOVE,
    ],
);

/// What a solid is said to be of: a kind by its catalogue name, a material of the project by its name or id, or one of the
/// library, which `edits` then makes the project's; and what it is called.
pub(crate) fn given(name: &str, cx: &mut Cx, edits: &mut Vec<Edit>) -> Result<(MadeOf, String), String> {
    let name = name.trim();
    if let Some(kind) = Material::ALL.into_iter().find(|m| m.name() == name) {
        return Ok((kind.into(), kind.name().to_owned()));
    }
    if let Some(own) = found(cx.book, name) {
        return Ok((MadeOf::Own(own.id()), own.def.name.clone()));
    }
    let known = known_as(name).ok_or_else(|| missing(cx.book, name))?;
    let id = cx.ids.material(cx.book);
    edits.push(Edit::AddMaterial { id: id.clone(), def: known.into() });
    Ok((MadeOf::Own(id), known.name.to_owned()))
}

fn found<'a>(book: &'a Book, name: &str) -> Option<&'a Matter> {
    let by_id = || book.live_materials().find(|m| m.meta.id == name);
    book.matter_named(name, None).or_else(by_id)
}

fn missing(book: &Book, name: &str) -> String {
    let own: Vec<&str> = book.live_materials().map(|m| &*m.def.name).collect();
    let own = if own.is_empty() { "none yet".into() } else { own.join(", ") };
    let library: Vec<&str> = LIBRARY.iter().map(|k| k.name).collect();
    let kinds: Vec<&str> = Material::ALL.iter().map(|m| m.name()).collect();
    let (library, kinds) = (library.join(", "), kinds.join(", "));
    format!(
        "no material is called {name}; the project's: {own}; the library's: {library}; or a kind alone: {kinds}. The row material makes one"
    )
}

/// `{"material": "Oak"}` takes it from the library. With `"made_as"`, `"colour"`, `"gloss"`, `"metal"` or `"clear"` it is made, or
/// changed with all that is of it; `"rename"` calls it otherwise, and `"remove": true` removes one that nothing is of.
pub(crate) fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    if !cx.layered {
        return Err("a sketch has no materials".into());
    }
    let read = || {
        let f = Fields::of(args)?;
        let kind = f.opt::<Material>("made_as")?;
        let look =
            (f.opt::<Colour>("colour")?, f.opt::<f64>("gloss")?, f.opt::<bool>("metal")?, f.opt::<f64>("clear")?);
        Ok((f.req::<String>("material")?, kind, look, f.opt::<String>("rename")?, f.or("remove", false)?))
    };
    let (name, kind, look, rename, remove) = read().map_err(|e: Error| e.to_string())?;
    let name = name.trim();
    let own = found(cx.book, name);
    if remove {
        let own = own.ok_or_else(|| missing(cx.book, name))?;
        if (kind, look, rename) != (None, (None, None, None, None), None) {
            return Err("`remove` is given alone with `material`".into());
        }
        return Ok(vec![Edit::DeleteMaterial { id: own.id() }]);
    }
    // The library's, or else a new one that looks as its kind does.
    let new = || {
        let made = |kind: Material| MatterDef { name: name.to_owned(), kind, look: kind.look() };
        let known = known_as(name).map(MatterDef::from).or(kind.map(made));
        known.ok_or_else(|| format!("{}, with `made_as`, its kind", missing(cx.book, name)))
    };
    let was = own.map_or_else(new, |m| Ok(m.def.clone()))?;
    let (colour, gloss, metal, clear) = look;
    let look = Look {
        colour: colour.map_or(was.look.colour, |c| c.0),
        gloss: gloss.unwrap_or(was.look.gloss),
        metal: metal.unwrap_or(was.look.metal),
        clear: clear.unwrap_or(was.look.clear),
    };
    let called = rename.map_or(was.name, |name| name.trim().to_owned());
    let def = MatterDef { name: called, kind: kind.unwrap_or(was.kind), look };
    Ok(match own {
        Some(own) => (def != own.def).then(|| Edit::SetMaterial { id: own.id(), def }).into_iter().collect(),
        None => vec![Edit::AddMaterial { id: cx.ids.material(cx.book), def }],
    })
}
