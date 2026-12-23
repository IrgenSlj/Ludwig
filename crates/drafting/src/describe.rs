//! Describe: what a part is called, what it is in the building and what is known of it (PLAN K2e). In the page it is
//! beside a part that is picked in 3D. The solid stays as it is.

use ludwig_book::about::{Props, Role, Said};
use ludwig_book::edit::Edit;
use ludwig_book::json::{self, Error, Fields, FromJson, Named, Value};
use ludwig_sketchbook::tool::Cx;

use crate::combine::part;
use crate::family::given;

/// `{"name": "Fire rating", "to": "EI 30"}`; null takes it away. A list of them, as an agent's fields have fixed names.
struct Change {
    name: String,
    to: Option<Said>,
}

impl FromJson for Change {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        f.need("to")?;
        Ok(Self { name: f.req::<String>("name")?.trim().to_owned(), to: f.opt("to")? })
    }
}

fn set(props: &mut Props, change: Change) -> String {
    let said = match &change.to {
        None => format!("takes {} away", change.name),
        Some(Said::Text(text)) => format!("{}: {text}", change.name),
        Some(Said::Number(n)) => format!("{}: {}", change.name, json::to_string(n)),
        Some(Said::Yes(yes)) => format!("{}: {}", change.name, if *yes { "yes" } else { "no" }),
    };
    props.set(&change.name, change.to);
    said
}

/// `{"part": id}` with `"name"`, `"role"` and `"about": [{"name", "to"}, ...]`, each left as it is when it is not given.
pub(crate) fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let read = || {
        let f = Fields::of(args)?;
        let about = f.or("about", Vec::<Change>::new())?;
        Ok((f.req::<String>("part")?, f.opt::<String>("name")?, given::<Role>(&f, "role")?, about))
    };
    let (id, name, role, about) = read().map_err(|e: Error| e.to_string())?;
    let of = part(cx, &id)?;
    let mut def = of.def.clone();
    let mut said = Vec::new();
    if let Some(name) = name {
        def.name = name.trim().to_owned();
        said.push(format!("calls {} {}", of.def.name, def.name));
    }
    if let Some(role) = role {
        def.about.role = role;
        said.push(match role {
            Some(role) => format!("{} is a {}", def.name, role.name()),
            None => format!("{} is no kind of part", def.name),
        });
    }
    said.extend(about.into_iter().map(|change| format!("{}, {}", def.name, set(&mut def.about.props, change))));
    if def == of.def {
        return Ok(Vec::new());
    }
    cx.notes.extend(said);
    Ok(vec![Edit::SetPart { id: of.id(), def }])
}
