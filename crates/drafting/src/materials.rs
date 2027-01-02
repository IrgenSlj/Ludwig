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
            r#"{"type":"number","minimum":0,"maximum":1,"description":"From 0, matt, to 1, a mirror. It shows in 3D where the view has a light."}"#,
        ),
        (
            "metal",
            r#"{"type":"boolean","description":"Whether it shines as a metal does. It shows where the view has a light."}"#,
        ),
        (
            "clear",
            r#"{"type":"number","minimum":0,"exclusiveMaximum":1,"description":"How much of what is behind it is seen: 0 nothing, 0.78 through clear glass."}"#,
        ),
        fields::LIKE,
        (
            "replaces",
            r#"{"type":"string","minLength":1,"description":"Puts it wherever this one is: a material of the project, or a kind."}"#,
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

/// What a solid is of already, by the name of a kind or of a material of the project.
fn named(book: &Book, name: &str) -> Result<MadeOf, String> {
    let kind = Material::ALL.into_iter().find(|m| m.name() == name.trim()).map(MadeOf::from);
    kind.or_else(|| found(book, name).map(|m| MadeOf::Own(m.id()))).ok_or_else(|| missing(book, name.trim()))
}

/// What a call says of a material, beside its name.
#[derive(Default, PartialEq)]
struct Asked {
    kind: Option<Material>,
    colour: Option<Colour>,
    gloss: Option<f64>,
    metal: Option<bool>,
    clear: Option<f64>,
    rename: Option<String>,
    like: Option<String>,
    replaces: Option<String>,
}

impl Asked {
    fn read(f: &Fields) -> Result<Self, Error> {
        Ok(Self {
            kind: f.opt("made_as")?,
            colour: f.opt("colour")?,
            gloss: f.opt("gloss")?,
            metal: f.opt("metal")?,
            clear: f.opt("clear")?,
            rename: f.opt("rename")?,
            like: f.opt("like")?,
            replaces: f.opt("replaces")?,
        })
    }

    /// What a new one of that name begins as: another that the project or the library has, or else as its kind looks.
    fn begun(&self, book: &Book, name: &str) -> Result<MatterDef, String> {
        let called = |def: MatterDef| MatterDef { name: name.to_owned(), ..def };
        if let Some(like) = &self.like {
            let own = found(book, like).map(|m| m.def.clone());
            let other = own.or_else(|| known_as(like.trim()).map(MatterDef::from));
            return other.map(called).ok_or_else(|| missing(book, like.trim()));
        }
        let made = |kind: Material| MatterDef { name: name.to_owned(), kind, look: kind.look() };
        let known = known_as(name).map(MatterDef::from).or(self.kind.map(made));
        known.ok_or_else(|| format!("{}, with `made_as`, its kind, or `like`, another", missing(book, name)))
    }

    /// The same with what the call says of it.
    fn said_of(&self, was: MatterDef) -> MatterDef {
        let look = Look {
            colour: self.colour.map_or(was.look.colour, |c| c.0),
            gloss: self.gloss.unwrap_or(was.look.gloss),
            metal: self.metal.unwrap_or(was.look.metal),
            clear: self.clear.unwrap_or(was.look.clear),
        };
        let name = self.rename.as_ref().map_or(was.name, |name| name.trim().to_owned());
        MatterDef { name, kind: self.kind.unwrap_or(was.kind), look }
    }
}

/// Puts the material `new` wherever `old` is, and says how many solids that are.
fn put(cx: &mut Cx, new: MadeOf, old: &str) -> Result<Vec<Edit>, String> {
    let was = named(cx.book, old)?;
    if was == new {
        return Err("a material cannot stand in place of itself".into());
    }
    let called = was.called(cx.book).unwrap_or(old).to_owned();
    let edits = cx.book.put_for(&was, &new);
    if edits.is_empty() {
        return Err(format!("nothing is of {called}"));
    }
    let n = cx.book.stock().iter().find(|s| s.of == was).map_or(0, |s| s.solids.len());
    cx.notes.push(format!("in place of {called}, on {n} solid{}", if n == 1 { "" } else { "s" }));
    Ok(edits)
}

/// `{"material": "Oak"}` takes it from the library. With `"made_as"`, `"colour"`, `"gloss"`, `"metal"` or `"clear"` it is made, or
/// changed with all that is of it; `"like"` has a new one begin as another; `"rename"` calls it otherwise; `"replaces"` puts it
/// wherever another is; and `"remove": true` removes one that nothing is of.
pub(crate) fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    if !cx.layered {
        return Err("a sketch has no materials".into());
    }
    let read = || {
        let f = Fields::of(args)?;
        Ok((f.req::<String>("material")?, Asked::read(&f)?, f.or("remove", false)?))
    };
    let (name, asked, remove) = read().map_err(|e: Error| e.to_string())?;
    let name = name.trim();
    let own = found(cx.book, name);
    if remove {
        let own = own.ok_or_else(|| missing(cx.book, name))?;
        if asked != Asked::default() {
            return Err("`remove` is given alone with `material`".into());
        }
        return Ok(vec![Edit::DeleteMaterial { id: own.id() }]);
    }
    if let (Some(own), Some(_)) = (own, &asked.like) {
        return Err(format!("{} is there already: `like` is for a new one", own.def.name));
    }
    let (id, mut edits) = match own {
        Some(own) => {
            let def = asked.said_of(own.def.clone());
            let change = (def != own.def).then(|| Edit::SetMaterial { id: own.id(), def });
            (own.id(), change.into_iter().collect())
        }
        None => {
            let def = asked.said_of(asked.begun(cx.book, name)?);
            let id = cx.ids.material(cx.book);
            (id.clone(), vec![Edit::AddMaterial { id, def }])
        }
    };
    if let Some(old) = &asked.replaces {
        edits.extend(put(cx, MadeOf::Own(id), old)?);
    }
    Ok(edits)
}
