//! Describe: what a part is called, what it is in the building and what is known of it (K2e). In the page it is
//! beside a part that is picked in 3D. The solid stays as it is.

use crate::Command;
use crate::fields;
use ludwig_book::about::{About, Props, Role, Said};
use ludwig_book::edit::Edit;
use ludwig_book::json::{Error, Fields, FromJson, Named, Value};
use ludwig_book::layer::LayerId;
use ludwig_book::level::LevelId;
use ludwig_book::matter::MadeOf;
use ludwig_book::model::{Book, Definition, Part, PlaceId};
use ludwig_book::pen::Colour;
use ludwig_ops::table::ludwig;
use ludwig_sketchbook::tool::Cx;
use ludwig_sketchbook::tool::catalogue::{Call, Entry};

use crate::combine::part;
use crate::family::given;
use crate::layers;
use crate::levels::named;
use crate::materials;
use crate::written::{self, record, text, written_as};

pub(crate) const COMMAND: Command = Command::new(
    "Says what a solid is: name, role, material and more.",
    Entry::program(
        &ludwig::DESCRIBE,
        Call::new(
            call,
            r#"{"part":"part","role":"wall","material":"LW-CONCRETE","about":[{"name":"Fire rating","to":"EI 30"}]}"#,
        ),
    ),
    &[
        fields::PART,
        fields::PARTS,
        fields::PLACE,
        fields::NAME,
        fields::NUMBER,
        fields::ROLE,
        fields::MATERIAL,
        fields::LAYER,
        fields::COLOUR,
        (
            "on_level",
            r#"{"type":["string","null"],"description":"The name of the level the part stands on. Omit it where the height of its foot tells; null has that tell again."}"#,
        ),
        (
            "loose",
            r#"{"type":["boolean","null"],"description":"true lets the part loose: it stays where a line of the grid or a level that it stands on moves. null has its place say what its part says."}"#,
        ),
        (
            "about",
            r#"{"type":"array","minItems":1,"items":{"type":"object","properties":{"name":{"type":"string","minLength":1,"description":"Such as Fire rating or Supplier."},"to":{"type":["string","number","boolean","null"],"description":"A number with its unit is a measure: 30 min, 2.1 m, 0.18 W/m²K. null takes the property away."}},"required":["name","to"],"additionalProperties":false},"description":"What is known of the part, by name. Those not listed stay."}"#,
        ),
    ],
);

/// `{"name": "Fire rating", "to": "EI 30"}`; null takes it away. A list of them, as an agent's fields have fixed names.
struct Change {
    name: String,
    to: Option<Said>,
}

impl FromJson for Change {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        f.need("to")?;
        // Words are read as they are typed beside the part, so both mean the same by "30 min".
        let to = match f.opt("to")? {
            Some(Said::Text(text)) if !text.trim().is_empty() => Said::typed(&text),
            to => to,
        };
        Ok(Self { name: f.req::<String>("name")?.trim().to_owned(), to })
    }
}

fn set(props: &mut Props, change: &Change) -> String {
    let said = match &change.to {
        None => format!("takes {} away", change.name),
        Some(said) => format!("{}: {}", change.name, said.shown()),
    };
    props.set(&change.name, change.to.clone());
    said
}

/// What a call says of a solid: each left as it is when it is not given, and taken away by null.
struct Asked {
    name: Option<String>,
    number: Option<Option<String>>,
    role: Option<Option<Role>>,
    material: Option<Option<(MadeOf, String)>>,
    layer: Option<Option<(LayerId, String)>>,
    level: Option<Option<(LevelId, String)>>,
    loose: Option<Option<bool>>,
    colour: Option<Option<Colour>>,
    about: Vec<Change>,
}

impl Asked {
    /// A layer that is not there yet is made by `edits`, in the system of what the parts are, and so is a material of the library.
    fn read(f: &Fields, of: &[&Part], cx: &mut Cx, edits: &mut Vec<Edit>) -> Result<Self, String> {
        let own = given::<String>;
        let read = || {
            let (role, material) = (given::<Role>(f, "role")?, own(f, "material")?);
            Ok((f.opt::<String>("name")?, own(f, "number")?, role, material, f.or("about", Vec::<Change>::new())?))
        };
        let (name, number, role, material, about) = read().map_err(|e: Error| e.to_string())?;
        let read =
            || Ok((own(f, "layer")?, own(f, "on_level")?, given::<bool>(f, "loose")?, f.opt::<String>("colour")?));
        let (layer, level, loose, colour) = read().map_err(|e: Error| e.to_string())?;
        let colour = match colour {
            Some(text) if text == "medium" => Some(None),
            Some(text) => Some(Some(Colour::parse(&text).ok_or("`colour` is written #rrggbb, or medium for none")?)),
            None => None,
        };
        let known = |name: &String| named(cx.book, name).map(|level| (level.id(), level.def.name.clone()));
        let level = level.map(|name| name.as_ref().map(known).transpose()).transpose()?;
        let is = role.unwrap_or_else(|| of.iter().find_map(|p| p.def.about.role));
        let mut lies = |name: String| (layers::named_or_new(cx, &name, is, edits), name.trim().to_owned());
        let layer = layer.map(|name| name.map(&mut lies));
        let mut made_of = |name: String| materials::given(&name, cx, edits);
        let material = material.map(|name| name.map(&mut made_of).transpose()).transpose()?;
        Ok(Self { name, number, role, material, layer, level, loose, colour, about })
    }

    /// Says it of `def`, which is `of`'s, or of one of its places alone; and what was said, for the person. It is one of `among` that
    /// the call names.
    fn say(
        &self,
        def: &mut Definition,
        of: &Part,
        place: Option<PlaceId>,
        among: usize,
    ) -> Result<Vec<String>, String> {
        let mut said = Vec::new();
        if let Some(name) = &self.name {
            if place.is_some() {
                return Err("a place is called as its part is: its own is a number".into());
            }
            def.name = name.trim().to_owned();
            let was = if among > 1 { each(among) } else { of.def.name.clone() };
            said.push(format!("calls {was} {}", def.name));
        }
        let who = match place {
            Some(place) => format!("{}, place {},", def.name, place.0 + 1),
            None if among > 1 => each(among),
            None => def.name.clone(),
        };
        let about = match place {
            None => &mut def.about,
            Some(place) => def.places.about(place).ok_or_else(|| crate::solids::no_place(of, place))?,
        };
        if let Some(number) = &self.number {
            said.push(number.as_ref().map_or(format!("{who} has no number"), |n| format!("{who} has the number {n}")));
            about.number.clone_from(number);
        }
        if let Some(role) = self.role {
            said.push(role.map_or(format!("{who} is no kind of part"), |r| format!("{who} is {}", called(r))));
            about.role = role;
        }
        if let Some(material) = &self.material {
            said.push(material.as_ref().map_or(format!("{who} says no material"), |(_, m)| format!("{who} is of {m}")));
            about.material = material.as_ref().map(|(of, _)| of.clone());
        }
        if let Some(layer) = &self.layer {
            let on = |(_, name): &(LayerId, String)| format!("{who} lies on {name}");
            said.push(layer.as_ref().map_or(format!("{who} lies on the layer of its outline"), on));
            about.layer = layer.as_ref().map(|(id, _)| id.clone());
        }
        if let Some(level) = &self.level {
            let on = |(_, name): &(LevelId, String)| format!("{who} stands on {name}");
            said.push(level.as_ref().map_or(format!("{who} stands on the level under its foot"), on));
            about.level = level.as_ref().map(|(id, _)| id.clone());
        }
        if let Some(loose) = self.loose {
            let goes = if loose == Some(true) {
                "stays where what it stands on moves"
            } else {
                "goes along with what it stands on"
            };
            said.push(format!("{who} {goes}"));
            about.loose = loose.filter(|loose| *loose || place.is_some());
        }
        if let Some(colour) = self.colour {
            said.push(colour.map_or(format!("{who} has the colour of its view"), |c| format!("{who} is {c}")));
            about.colour = colour;
        }
        for change in &self.about {
            said.push(format!("{who} {}", set(&mut about.props, change)));
        }
        Ok(said)
    }
}

fn each(among: usize) -> String {
    format!("each of the {among}")
}

/// `{"part": id}` with `"name"`, `"number"`, `"role"`, `"material"`, `"layer"`, `"on_level"`, `"loose"` and `"about": [{"name", "to"},
/// ...]`, and `"colour"`, each left as it is when it is not given and taken away by null. With `"place"`, the number of one of its places,
/// it is said of that one alone, and null has it as its part again. In place of `"part"`, `"parts"`: ids, or a name for all called so.
pub(crate) fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let f = Fields::of(args).map_err(|e| e.to_string())?;
    let read = || Ok((f.opt::<String>("part")?, f.opt::<Vec<String>>("parts")?));
    let of = match read().map_err(|e: Error| e.to_string())? {
        (Some(_), Some(_)) => return Err("`part` or `parts`, not both".into()),
        (Some(id), None) => vec![part(cx, &id)?],
        (None, Some(names)) => crate::solids::named(cx, &names)?,
        (None, None) => return Err("`part`: the id of the solid, or `parts` for several".into()),
    };
    let place = crate::solids::placed(&f, &of)?;
    let mut edits = Vec::new();
    let asked = Asked::read(&f, &of, cx, &mut edits)?;
    let (made, among) = (edits.len(), of.len());
    let mut said = Vec::new();
    for of in of {
        let mut def = of.def.clone();
        let of_it = asked.say(&mut def, of, place, among)?;
        if def != of.def {
            said = of_it;
            edits.push(Edit::SetPart { id: of.id(), def });
        }
    }
    if edits.len() == made {
        return Ok(Vec::new());
    }
    cx.notes.extend(said);
    Ok(edits)
}

/// What a record says of a solid or of one of its places, as the fields of this call that say it again. Its name is said where it is made.
pub(crate) fn said(book: &Book, of: &About) -> written::Fields {
    let material = of.material.as_ref().and_then(|made| match made {
        MadeOf::Kind(kind) => Some(text(kind.name())),
        MadeOf::Own(id) => Some(text(&book.live_materials().find(|m| m.id() == *id)?.def.name)),
    });
    let layer = of.layer.as_ref().and_then(|id| Some(text(&book.layer(id)?.def.name)));
    let level = of.level.as_ref().and_then(|id| Some(text(&book.level(id)?.def.name)));
    let props = of.props.0.iter().map(|(name, to)| record(vec![("name", text(name)), ("to", written_as(to))]));
    let props: Vec<Value> = props.collect();
    let said = [
        ("layer", layer),
        ("number", of.number.as_deref().map(text)),
        ("role", of.role.map(|role| text(role.name()))),
        ("material", material),
        ("colour", of.colour.as_ref().map(written_as)),
        ("on_level", level),
        ("loose", of.loose.map(Value::Bool)),
        ("about", (!props.is_empty()).then_some(Value::Arr(props))),
    ];
    said.into_iter().filter_map(|(key, v)| Some((key, v?))).collect()
}

/// What a part is, as a sentence says it.
fn called(role: Role) -> String {
    match role {
        Role::Furniture | Role::Ground | Role::Water => role.name().into(),
        Role::Shading => "sun shading".into(),
        Role::Sanitary => "sanitary ware".into(),
        Role::Opening => "an opening".into(),
        _ => format!("a {}", role.name()),
    }
}
