//! Describe: what a part is called, what it is in the building and what is known of it (PLAN K2e). In the page it is
//! beside a part that is picked in 3D. The solid stays as it is.

use crate::Command;
use crate::fields;
use ludwig_book::about::{Props, Role, Said};
use ludwig_book::edit::Edit;
use ludwig_book::json::{Error, Fields, FromJson, Named, Value};
use ludwig_book::layer::LayerDef;
use ludwig_book::model::PlaceId;
use ludwig_book::pen::Colour;
use ludwig_material::catalogue::Material;
use ludwig_ops::table::ludwig;
use ludwig_sketchbook::tool::Cx;
use ludwig_sketchbook::tool::catalogue::{Call, Entry};

use crate::combine::part;
use crate::family::given;
use crate::levels::named;

pub(crate) const COMMAND: Command = Command::new(
    "Says what a solid is: name, role, material, level and more.",
    Entry::program(
        &ludwig::DESCRIBE,
        Call::new(
            call,
            r#"{"part":"part","role":"wall","material":"LW-CONCRETE","about":[{"name":"Fire rating","to":"EI 30"}]}"#,
        ),
    ),
    &[
        fields::PART,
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

fn set(props: &mut Props, change: Change) -> String {
    let said = match &change.to {
        None => format!("takes {} away", change.name),
        Some(said) => format!("{}: {}", change.name, said.shown()),
    };
    props.set(&change.name, change.to);
    said
}

/// `{"part": id}` with `"name"`, `"number"`, `"role"`, `"material"`, `"layer"`, `"on_level"`, `"loose"` and `"about": [{"name", "to"},
/// ...]`, and `"colour"`, each left as it is when it is not given and taken away by null. With `"place"`, the number of one of its places,
/// it is said of that one alone, and null has it as its part again.
pub(crate) fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let f = Fields::of(args).map_err(|e| e.to_string())?;
    let own = given::<String>;
    let read = || {
        let about = f.or("about", Vec::<Change>::new())?;
        Ok((f.req::<String>("part")?, f.opt::<u32>("place")?.map(PlaceId), f.opt::<String>("name")?, about))
    };
    let (id, place, name, changes) = read().map_err(|e: Error| e.to_string())?;
    let read = || Ok((own(&f, "number")?, given::<Role>(&f, "role")?, given::<Material>(&f, "material")?));
    let (number, role, material) = read().map_err(|e: Error| e.to_string())?;
    let read = || Ok((own(&f, "layer")?, own(&f, "on_level")?));
    let (layer, level) = read().map_err(|e: Error| e.to_string())?;
    let loose = given::<bool>(&f, "loose").map_err(|e| e.to_string())?;
    let colour = match f.opt::<String>("colour").map_err(|e| e.to_string())? {
        Some(text) if text == "medium" => Some(None),
        Some(text) => Some(Some(Colour::parse(&text).ok_or("`colour` is written #rrggbb, or medium for none")?)),
        None => None,
    };

    let of = part(cx, &id)?;
    let mut def = of.def.clone();
    let (mut said, mut edits) = (Vec::new(), Vec::new());
    if let Some(name) = name {
        if place.is_some() {
            return Err("a place is called as its part is: its own is a number".into());
        }
        def.name = name.trim().to_owned();
        said.push(format!("calls {} {}", of.def.name, def.name));
    }
    let who = match place {
        Some(place) => format!("{}, place {},", def.name, place.0 + 1),
        None => def.name.clone(),
    };
    let about = match place {
        None => &mut def.about,
        Some(place) => def.places.about(place).ok_or_else(|| crate::solids::no_place(of, place))?,
    };
    if let Some(number) = number {
        said.push(number.as_ref().map_or(format!("{who} has no number"), |n| format!("{who} has the number {n}")));
        about.number = number;
    }
    if let Some(role) = role {
        said.push(role.map_or(format!("{who} is no kind of part"), |r| format!("{who} is a {}", r.name())));
        about.role = role;
    }
    if let Some(material) = material {
        said.push(material.map_or(format!("{who} says no material"), |m| format!("{who} is of {}", m.name())));
        about.material = material;
    }
    if let Some(layer) = layer {
        let on = |name: &String| format!("{who} lies on {}", name.trim());
        said.push(layer.as_ref().map_or(format!("{who} lies on the layer of its outline"), on));
        about.layer = layer.map(|name| match cx.book.layer_named(&name, None) {
            Some(layer) => layer.id(),
            None => {
                let id = cx.ids.layer(cx.book);
                edits.push(Edit::AddLayer { id: id.clone(), def: LayerDef::new(name.trim().to_owned()) });
                id
            }
        });
    }
    if let Some(level) = level {
        about.level = match level {
            None => {
                said.push(format!("{who} stands on the level under its foot"));
                None
            }
            Some(name) => {
                let level = named(cx.book, &name)?;
                said.push(format!("{who} stands on {}", level.def.name));
                Some(level.id())
            }
        };
    }
    if let Some(loose) = loose {
        let goes = if loose == Some(true) {
            "stays where what it stands on moves"
        } else {
            "goes along with what it stands on"
        };
        said.push(format!("{who} {goes}"));
        about.loose = loose.filter(|loose| *loose || place.is_some());
    }
    if let Some(colour) = colour {
        said.push(colour.map_or(format!("{who} has the colour of its view"), |c| format!("{who} is {c}")));
        about.colour = colour;
    }
    for change in changes {
        said.push(format!("{who} {}", set(&mut about.props, change)));
    }
    if def == of.def {
        return Ok(Vec::new());
    }
    cx.notes.extend(said);
    edits.push(Edit::SetPart { id: of.id(), def });
    Ok(edits)
}
