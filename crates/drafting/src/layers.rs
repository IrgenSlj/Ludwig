//! Layers by call (R2b): one is made, changed or removed by its name, items are laid on it, and a placed view leaves
//! it out or shows it. By hand all of it is in the list of layers.

use crate::Command;
use crate::fields;
use ludwig_book::about::Role;
use ludwig_book::edit::Edit;
use ludwig_book::json::{self, Fields, Named, Value};
use ludwig_book::layer::{Layer, LayerDef, LayerId, Own, leaving, mm};
use ludwig_book::model::{Body, ItemId};
use ludwig_book::off::{Act, Others};
use ludwig_ops::table::ludwig;
use ludwig_sketchbook::pad::Relayer;
use ludwig_sketchbook::tool::Cx;
use ludwig_sketchbook::tool::catalogue::{Call, Entry};

pub(crate) const COMMAND: Command = Command::new(
    "Makes, changes, removes a layer; lays items on one.",
    Entry::program(&ludwig::LAYER, Call::new(call, r#"{"layer":"Walls","kind":"wall","weight":50}"#)),
    &[
        fields::LAYER,
        fields::NAME,
        (
            "kind",
            r#"{"enum":["none","wall","door","window","stair","structure","furniture","site","axis","dimension","text","hatch"],"description":"What lies on it. New dimensions, text and hatches find the layer of their kind by themselves."}"#,
        ),
        fields::WEIGHT,
        fields::DASH,
        fields::COLOUR,
        fields::HIDDEN,
        fields::FADED,
        fields::LOCKED,
        fields::SYSTEM,
        fields::OTHERS,
        fields::ITEMS,
        fields::VIEW,
        fields::REMOVE,
    ],
);

/// `{"layer": "Walls", "kind", "weight", "dash", "colour", "hidden", "faded", "locked", "system", "name", "items": [ids]}` makes the layer or
/// changes what is given of it, then lays the items on it in its look; `"layer": null` takes them off theirs.
/// On a sketch they are the sketch's own (2.7), which hold marks and give them no look.
/// `"others": "hide"` hides all but it, and `"show"` shows and unlocks them.
/// `{"system", "hidden", "faded", "locked"}` without `layer` is for all the layers of that system, with `view` too.
/// `{"layer", "view": id, "hidden"}` is for that view alone, or for the drawing whose id it is. `{"layer", "remove": true}` removes it, with what lies on it.
pub(crate) fn call(args: &Value, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let read = || {
        let f = Fields::of(args)?;
        let (layer, items) = (f.opt::<String>("layer")?, f.or("items", Vec::<String>::new())?);
        let others = f.opt::<String>("others")?;
        Ok((layer, items, f.opt::<String>("view")?, f.or("remove", false)?, others, Relayer::read(&f)?))
    };
    let (layer, items, view, remove, others, change) = read().map_err(|e: json::Error| e.to_string())?;
    let plain = change == Relayer::default() && others.is_none();
    let Some(name) = layer else {
        if let (Some(system), true, false, true) = (&change.system, items.is_empty(), remove, others.is_none()) {
            return whole(system.trim(), view, &change, cx);
        }
        if items.is_empty() || view.is_some() || remove || !plain {
            return Err("`layer`: its name; null only takes `items` off their layers".into());
        }
        return Ok(lay(items, None, cx));
    };
    let of = cx.sketch().cloned();
    let found = cx.book.layer_called(of.as_ref(), &name, None).map(|l| (l.id(), l.def.clone()));
    if view.is_some() || remove {
        let (id, def) = found.ok_or_else(|| format!("no layer is called {name}"))?;
        return match view {
            Some(view) if !remove && items.is_empty() && others.is_none() => {
                leave_out(&[id], &def.name, view, change, cx)
            }
            None if plain && items.is_empty() => {
                let mut edits: Vec<Edit> =
                    cx.book.lying_on(&id).into_iter().map(|(sheet, id)| Edit::Delete { sheet, id }).collect();
                cx.notes.push(match edits.len() {
                    0 => format!("{} goes; nothing lies on it", def.name),
                    1 => format!("{} goes, and the one thing on it", def.name),
                    n => format!("{} goes, and the {n} things on it", def.name),
                });
                edits.push(Edit::DeleteLayer { id });
                Ok(edits)
            }
            _ => Err("`view` and `remove` are given alone with `layer`, a view with `hidden`".into()),
        };
    }
    let mut edits = Vec::new();
    let (id, was) = found
        .map_or((None, LayerDef { of: of.clone(), ..LayerDef::new(name.trim().to_owned()) }), |(id, def)| {
            (Some(id), def)
        });
    if of.is_some()
        && (Relayer { hidden: None, faded: None, locked: None, name: None, ..change.clone() }) != Relayer::default()
    {
        return Err("a sketch's layer gives no look: its marks take theirs from `look`".into());
    }
    let shows = change.hidden == Some(false);
    let (own, rest) = match &others {
        Some(others) => set_others(id.as_ref(), others, cx)?,
        None => (None, Vec::new()),
    };
    let def = change.onto(own.as_ref().unwrap_or(&was));
    if cx.book.layer_called(of.as_ref(), &def.name, id.as_ref()).is_some() {
        return Err("another layer has that name".into());
    }
    let hides = def.hidden && !was.hidden;
    let id = match id {
        Some(id) if def == was => id,
        Some(id) => {
            cx.notes.push(told(&def));
            edits.push(Edit::SetLayer { id: id.clone(), def });
            id
        }
        None => {
            let id = cx.ids.layer(cx.book);
            cx.notes.push(told(&def));
            edits.push(Edit::AddLayer { id: id.clone(), def });
            id
        }
    };
    if hides && cx.book.hides_there_alone(cx.sheet) {
        cx.notes.push("hidden in the model and its views; this drawing keeps what it shows".into());
    }
    let all = others.as_deref() == Some("show");
    let told_here = rest.iter().any(|e| matches!(e, Edit::SetAside { .. }));
    edits.extend(rest.into_iter().filter(|e| !matches!(e, Edit::HideLayers { .. })));
    // What is shown is there to see in this drawing too.
    let here = cx.book.hidden_on(cx.sheet);
    let left: Vec<LayerId> = here.iter().filter(|l| if **l == id { !shows } else { !all }).cloned().collect();
    if left != here && !told_here {
        edits.push(Edit::HideLayers { sheet: cx.sheet.clone(), without: left });
    }
    edits.extend(lay(items, Some(&id), cx));
    Ok(edits)
}

/// Hides every layer but this one, as the hand's key does, or shows and unlocks them: what becomes of this one, and the edits of the
/// others. One that is not there yet is none of them.
fn set_others(but: Option<&LayerId>, others: &str, cx: &mut Cx) -> Result<(Option<LayerDef>, Vec<Edit>), String> {
    let of = cx.sketch();
    let rest = || cx.book.layers.iter().filter(|l| l.def.of.as_ref() == of && but != Some(&l.id()));
    let (what, picked, how): (_, Vec<LayerId>, _) = match others {
        "hide" => (Act::Alone(Others::Hidden), but.into_iter().cloned().collect(), "hidden"),
        "show" => (Act::Free, rest().map(Layer::id).collect(), "shown and unlocked"),
        _ => return Err("`others`: \"hide\" or \"show\"".into()),
    };
    let (mut own, mut edits) = (None, Vec::new());
    for edit in cx.book.mend_layers(of, Some(cx.sheet), what, &picked) {
        match edit {
            Edit::SetLayer { id, def } if but == Some(&id) => own = Some(def),
            edit => edits.push(edit),
        }
    }
    let was = cx.book.hidden_on(cx.sheet);
    let count: usize = edits
        .iter()
        .map(|edit| match edit {
            Edit::SetLayer { .. } => 1,
            Edit::SetAside { without, .. } => without.iter().filter(|l| !was.contains(l)).count(),
            _ => 0,
        })
        .sum();
    cx.notes.push(format!("{count} other layers {how}"));
    Ok((own, edits))
}

/// The items on `layer` with all of its look, but for those that are.
fn lay(items: Vec<String>, layer: Option<&LayerId>, cx: &Cx) -> Vec<Edit> {
    let sheet = cx.active();
    let there = |id: &ItemId| {
        let on = sheet.and_then(|s| s.item(id)).map(|i| i.on.as_ref());
        on.is_some_and(|on| on.map(|o| &o.layer) == layer && on.is_none_or(|o| o.own == Own::default()))
    };
    let items = items.into_iter().map(ItemId).filter(|id| !there(id));
    items.map(|id| Edit::Lay { sheet: cx.sheet.clone(), id, layer: layer.cloned(), own: Own::default() }).collect()
}

/// Shows, hides, fades, locks or unlocks every layer of a system: `{"system", "view", "hidden", "faded", "locked"}` without `layer`.
fn whole(system: &str, view: Option<String>, change: &Relayer, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let Relayer { hidden, faded, locked, .. } = *change;
    let change = Relayer { hidden, faded, locked, system: None, ..change.clone() };
    if change == Relayer::default() || change != (Relayer { hidden, faded, locked, ..Relayer::default() }) {
        return Err("a `system` without `layer` takes `hidden`, `faded` and `locked`, for all of its layers".into());
    }
    let inside = |l: &&Layer| l.def.system.as_deref().is_some_and(|s| s.eq_ignore_ascii_case(system));
    let of: Vec<&Layer> = cx.book.live_layers().filter(inside).collect();
    let ids: Vec<LayerId> = of.iter().map(|l| l.id()).collect();
    if ids.is_empty() {
        return Err(format!("no layer is in {system}"));
    }
    if let Some(view) = view {
        return leave_out(&ids, system, view, change, cx);
    }
    let set = |l: &&Layer| {
        let def = change.clone().onto(&l.def);
        (def != l.def).then(|| Edit::SetLayer { id: l.id(), def })
    };
    let mut edits: Vec<Edit> = of.iter().filter_map(set).collect();
    let here = cx.book.hidden_on(cx.sheet);
    let without = leaving(&here, &ids, false);
    if hidden == Some(false) && without != here {
        edits.push(Edit::HideLayers { sheet: cx.sheet.clone(), without });
    }
    let named: Vec<&str> = of.iter().map(|l| l.def.name.as_str()).collect();
    cx.notes.push(format!("all of {system}: {}", named.join(", ")));
    Ok(edits)
}

/// A view, or the drawing in hand, leaves these layers out, which are called so, or shows them.
fn leave_out(layers: &[LayerId], name: &str, view: String, change: Relayer, cx: &mut Cx) -> Result<Vec<Edit>, String> {
    let out = change.hidden.ok_or("`hidden`: true leaves the layer out of the view, false shows it there")?;
    if change != (Relayer { hidden: Some(out), ..Relayer::default() }) {
        return Err("a view changes only whether it shows a layer".into());
    }
    if view == cx.sheet.0 {
        let edits = cx.book.by_eye(cx.sheet, layers, out, false);
        if !edits.is_empty() {
            let own = cx.book.hides_there_alone(cx.sheet);
            let who = if own { "this drawing" } else { "the model, with all its views," };
            cx.notes.push(format!("{who} {} {name}", if out { "hides" } else { "shows" }));
        }
        return Ok(edits);
    }
    let id = ItemId(view);
    let Some(Body::View(v)) = cx.active().and_then(|s| s.item(&id)).map(|i| &i.body) else {
        return Err(format!("`view`: {} is no view on this sheet", id.0));
    };
    let without = leaving(&v.without, layers, out);
    if without == v.without {
        return Ok(Vec::new());
    }
    cx.notes.push(format!("the view {} {name}", if out { "leaves out" } else { "shows" }));
    Ok(vec![Edit::LeaveOut { sheet: cx.sheet.clone(), id, without }])
}

/// `Walls: wall, 0.50 mm, dashed, #a84a2c, locked`.
fn told(def: &LayerDef) -> String {
    let mut said: Vec<String> = def.kind.iter().map(|k| k.name().to_owned()).collect();
    if def.of.is_none() {
        said.push(mm(def.weight));
        said.push(def.dash.said());
    }
    said.extend(def.colour.map(|c| c.to_string()));
    let states = [(def.hidden, "hidden"), (def.faded, "faded"), (def.locked, "locked")];
    said.extend(states.iter().filter(|s| s.0).map(|s| s.1.to_owned()));
    said.extend(def.system.iter().map(|s| format!("in {s}")));
    if said.is_empty() {
        return format!("{}: a layer of the sketch", def.name);
    }
    format!("{}: {}", def.name, said.join(", "))
}

/// The layer of this name. One not there yet is made by `edits`, in the system of what will lie on it.
pub(crate) fn named_or_new(cx: &mut Cx, name: &str, role: Option<Role>, edits: &mut Vec<Edit>) -> LayerId {
    if let Some(layer) = cx.book.layer_named(name, None) {
        return layer.id();
    }
    let id = cx.ids.layer(cx.book);
    let def = LayerDef { system: cx.book.system_for(role), ..LayerDef::new(name.trim().to_owned()) };
    edits.push(Edit::AddLayer { id: id.clone(), def });
    id
}

/// The same for what is drawn on it, where something can be.
pub(crate) fn to_draw_on(
    cx: &mut Cx,
    name: &str,
    role: Option<Role>,
    edits: &mut Vec<Edit>,
) -> Result<LayerId, String> {
    match cx.book.layer_named(name, None).and_then(|layer| layer.closed(cx.drawn_on().left)) {
        Some(why) => Err(why),
        None => Ok(named_or_new(cx, name, role, edits)),
    }
}
