//! The layer commands by hand (V222, V226): layer alone and back, hide, lock, work on and put on a layer by picking what lies there,
//! and all of them shown again.

use crate::rig::Rig;
use crate::rig::framed::{commit, framed, sid};
use crate::rig::line::{said, talk};
use crate::rig::p;
use ludwig_book::edit::Edit;
use ludwig_book::json;
use ludwig_book::layer::{LayerDef, LayerId, Own};
use ludwig_book::model::{Body, ItemId, Path};
use ludwig_drafting::refs::TOL;
use ludwig_plane::path::{Path as PlanePath, Span};
use ludwig_sketchbook::pad::Request;

/// Five upright lines 200 apart on the sill: a and b on Walls, c on Doors, d on Grid, which is locked, and e on none; Old is
/// hidden and empty.
fn rig() -> Rig {
    let mut r = framed();
    let pen = r.pad.style().pen;
    let layer = |id: &str| LayerId(id.into());
    let def = |name: &str| LayerDef::new(name.into());
    let mut edits: Vec<Edit> =
        ["Walls", "Doors", "Grid", "Old"].map(|name| Edit::AddLayer { id: layer(name), def: def(name) }).into();
    let lines = [("a", "Walls"), ("b", "Walls"), ("c", "Doors"), ("d", "Grid"), ("e", "")];
    for (i, (id, on)) in lines.into_iter().enumerate() {
        let x = 200.0 * i as f64;
        let path = PlanePath::new(p(x, 0.0), &[Span::Line { to: p(x, 500.0) }], TOL).unwrap();
        let body = Body::Path(Path::new(path, 1.0));
        let id = ItemId(id.into());
        edits.push(Edit::Add { sheet: sid("sill"), id: id.clone(), pen, layer: None, body });
        if !on.is_empty() {
            edits.push(Edit::Lay { sheet: sid("sill"), id, layer: Some(layer(on)), own: Own::default() });
        }
    }
    commit(&mut r, edits);
    commit(
        &mut r,
        vec![
            Edit::SetLayer { id: layer("Grid"), def: LayerDef { locked: true, ..def("Grid") } },
            Edit::SetLayer { id: layer("Old"), def: LayerDef { hidden: true, ..def("Old") } },
        ],
    );
    r.cmd(r#"{"do":"select","sheet":"sill"}"#);
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.cmd(r#"{"do":"mode","mode":"design"}"#);
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    r.cmd(r#"{"do":"run","id":"zoom_fit"}"#);
    r
}

/// Each layer that is not as any new one: `Old hidden, Grid locked`, in the order of the list.
fn odd(r: &Rig) -> String {
    let of = |l: &ludwig_book::layer::Layer| {
        let states = [(l.def.hidden, "hidden"), (l.def.faded, "faded"), (l.def.locked, "locked")];
        let said: Vec<&str> = states.iter().filter(|(is, _)| *is).map(|(_, said)| *said).collect();
        (!said.is_empty()).then(|| format!("{} {}", l.def.name, said.join(" and ")))
    };
    r.pad.book().live_layers().filter_map(of).collect::<Vec<_>>().join(", ")
}

fn run(r: &mut Rig, id: &str) {
    r.cmd(&format!(r#"{{"do":"run","id":"{id}"}}"#));
}

fn enter(r: &mut Rig) {
    r.cmd(r#"{"do":"finish"}"#);
}

fn notice(r: &Rig) -> String {
    r.pad.chrome().notice.map(|n| n.text).unwrap_or_default()
}

fn on(r: &Rig, item: &str) -> Option<String> {
    r.sheet().item(&ItemId(item.into())).unwrap().on.as_ref().map(|on| on.layer.0.clone())
}

const AT_FIRST: &str = "Grid locked, Old hidden";

#[test]
fn alone_hides_the_other_layers_and_the_same_key_brings_back_what_was() {
    let mut r = rig();
    assert_eq!(odd(&r), AT_FIRST);
    r.pick(p(0.0, 250.0));
    run(&mut r, "layer_alone");
    assert_eq!(odd(&r), "Doors hidden, Grid hidden and locked, Old hidden");
    assert_eq!(notice(&r), "Walls alone: 2 more are hidden");
    run(&mut r, "layer_alone");
    assert_eq!((odd(&r).as_str(), notice(&r).as_str()), (AT_FIRST, "The layers are as they were"));
    r.cmd(r#"{"do":"undo"}"#);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(odd(&r), AT_FIRST, "each is one step");
}

#[test]
fn with_nothing_picked_it_asks_and_takes_several_layers_by_a_window() {
    let mut r = rig();
    run(&mut r, "layer_alone");
    assert_eq!(talk(&r).wants, "Pick what is on the layers to keep, or type a name · Enter goes on · Esc cancels");
    enter(&mut r);
    assert_eq!((odd(&r).as_str(), notice(&r).as_str()), (AT_FIRST, "nothing is picked"), "and it still waits");
    r.drag(p(150.0, 600.0), p(450.0, -100.0));
    enter(&mut r);
    assert_eq!(odd(&r), "Grid hidden and locked, Old hidden", "b is on Walls and c on Doors");
    assert!(!talk(&r).wants.starts_with("Pick what is on"), "it is done");
}

#[test]
fn what_was_changed_meanwhile_stays_and_a_new_layer_too() {
    let mut r = rig();
    r.pick(p(0.0, 250.0));
    run(&mut r, "layer_alone");
    r.cmd(r#"{"do":"set_layer","layer":"Doors","hidden":false,"locked":true}"#);
    r.cmd(r#"{"do":"new_layer","name":"New"}"#);
    r.cmd(r#"{"do":"set_layer","layer":"Walls","weight":70}"#);
    run(&mut r, "layer_alone");
    assert_eq!(odd(&r), "Doors locked, Grid locked, Old hidden");
    assert_eq!(r.pad.book().layer(&LayerId("Walls".into())).unwrap().def.weight, 70);
}

#[test]
fn after_an_undo_the_key_starts_anew() {
    let mut r = rig();
    r.pick(p(0.0, 250.0));
    run(&mut r, "layer_alone");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(odd(&r), AT_FIRST);
    r.pick(p(400.0, 250.0));
    run(&mut r, "layer_alone");
    assert_eq!(odd(&r), "Walls hidden, Grid hidden and locked, Old hidden", "Doors is alone now");
}

#[test]
fn one_alone_inside_another_goes_back_one_at_a_time_and_a_saved_book_remembers() {
    let mut r = rig();
    r.drag(p(150.0, 600.0), p(450.0, -100.0));
    run(&mut r, "layer_alone");
    let two = "Grid hidden and locked, Old hidden";
    assert_eq!(odd(&r), two, "Walls and Doors");
    r.pick(p(0.0, 250.0));
    run(&mut r, "layer_alone");
    let one = "Doors hidden, Grid hidden and locked, Old hidden";
    assert_eq!((odd(&r).as_str(), notice(&r).as_str()), (one, "Walls alone: 1 more is hidden"));
    let saved = r.pad.book().to_json();
    let again = ludwig_book::model::Book::from_json(&saved).unwrap();
    assert_eq!((again.layers_deep(None, Some(r.pad.active_sheet())), again.to_json() == saved), (2, true));
    r.cmd(r#"{"do":"cancel"}"#);
    for was in [two, AT_FIRST] {
        run(&mut r, "layer_alone");
        assert_eq!(odd(&r), was);
    }
    assert!(!r.pad.book().to_json().contains(r#""was""#), "nothing is left of it");
    for was in [two, one] {
        r.cmd(r#"{"do":"undo"}"#);
        assert_eq!(odd(&r), was);
    }
    run(&mut r, "layer_alone");
    assert_eq!(odd(&r), two, "after an undo it goes back as before it");
}

#[test]
fn what_a_program_set_alone_the_hand_brings_back() {
    let mut r = rig();
    let args = json::parse(r#"{"layer":"Old","others":"hide"}"#).unwrap();
    r.pad.propose(Request { id: "layer".into(), args, checks: vec![], layer: None }).unwrap();
    let id = r.pad.proposal().unwrap().id.clone();
    r.pad.commit_proposal(r.pad.revision(), &id).unwrap();
    assert_eq!(odd(&r), "Walls hidden, Doors hidden, Grid hidden and locked", "one that was hidden is shown");
    run(&mut r, "layer_alone");
    assert_eq!(odd(&r), AT_FIRST);
}

#[test]
fn faded_the_others_are_seen_and_nothing_takes_them() {
    let mut r = rig();
    run(&mut r, "layer_alone");
    r.pick(p(400.0, 250.0));
    run(&mut r, "layer_fade");
    assert_eq!(odd(&r), "Walls faded, Grid faded and locked, Old hidden");
    assert_eq!(notice(&r), "Doors alone: 2 more are faded");
    let faint = |r: &Rig| -> Vec<String> {
        let list = r.pad.chrome().layers.unwrap().list;
        list.into_iter().filter(|l| l.def.faded).map(|l| l.def.name).collect()
    };
    assert_eq!(faint(&r), ["Walls", "Grid"]);
    run(&mut r, "layer_fade");
    assert_eq!((odd(&r).as_str(), faint(&r).len()), (AT_FIRST, 0));
}

#[test]
fn hide_and_lock_take_the_layer_of_what_is_picked() {
    let mut r = rig();
    r.pick(p(0.0, 250.0));
    run(&mut r, "hide_layer");
    assert_eq!((odd(&r).as_str(), notice(&r).as_str()), ("Walls hidden, Grid locked, Old hidden", "Walls is hidden"));
    r.cmd(r#"{"do":"undo"}"#);
    run(&mut r, "lock_layer");
    r.pick(p(400.0, 250.0));
    enter(&mut r);
    assert_eq!((odd(&r).as_str(), notice(&r).as_str()), ("Doors locked, Grid locked, Old hidden", "Doors is locked"));
    r.cmd(r#"{"do":"cancel"}"#);
    r.pick(p(800.0, 250.0));
    run(&mut r, "hide_layer");
    assert_eq!(notice(&r), "what is picked is on no layer");
}

#[test]
fn all_layers_are_shown_and_unlocked_at_once() {
    let mut r = rig();
    r.pick(p(0.0, 250.0));
    run(&mut r, "layer_alone");
    run(&mut r, "show_layers");
    assert_eq!((odd(&r).as_str(), notice(&r).as_str()), ("", "All layers are shown and free"));
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(odd(&r), "Doors hidden, Grid hidden and locked, Old hidden", "one step");
}

#[test]
fn work_on_a_layer_by_picking_what_lies_there() {
    let mut r = rig();
    r.pick(p(400.0, 250.0));
    run(&mut r, "work_on_layer");
    assert_eq!(r.pad.chrome().layers.unwrap().picked.as_deref(), Some("Doors"));
    assert_eq!(on(&r, "a").as_deref(), Some("Walls"), "nothing is laid elsewhere");
    r.cmd(r#"{"do":"cancel"}"#);
    r.pick(p(800.0, 250.0));
    run(&mut r, "work_on_layer");
    assert_eq!(r.pad.chrome().layers.unwrap().picked, None, "on none, as what was picked");
}

#[test]
fn what_is_picked_is_put_on_the_layer_of_another() {
    let mut r = rig();
    r.pick(p(800.0, 250.0));
    run(&mut r, "put_on_layer");
    assert_eq!(
        talk(&r).wants,
        "Pick one thing on the layer it goes to, or type its name · Enter goes on · Esc cancels"
    );
    r.pick(p(400.0, 250.0));
    enter(&mut r);
    assert_eq!((on(&r, "e").as_deref(), on(&r, "c").as_deref()), (Some("Doors"), Some("Doors")));
    assert_eq!(notice(&r), "1 is on Doors now");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(on(&r, "e"), None);
}

#[test]
fn a_layer_can_be_typed_by_its_name() {
    let mut r = rig();
    r.cmd(r#"{"do":"line","open":true}"#);
    said(&mut r, "li");
    assert_eq!(said(&mut r, "walls"), "Layer alone: Walls alone: 2 more are hidden");
    assert_eq!(odd(&r), "Doors hidden, Grid hidden and locked, Old hidden");
    said(&mut r, "ls");
    assert_eq!(odd(&r), "");
    r.pick(p(800.0, 250.0));
    said(&mut r, "lp");
    said(&mut r, "doors");
    assert_eq!(on(&r, "e").as_deref(), Some("Doors"));
}

#[test]
fn another_command_or_escape_ends_the_asking() {
    let mut r = rig();
    for end in [r#"{"do":"cancel"}"#, r#"{"do":"pick","tool":"line"}"#] {
        run(&mut r, "hide_layer");
        r.cmd(end);
        r.cmd(r#"{"do":"pick","tool":"select"}"#);
        r.pick(p(0.0, 250.0));
        enter(&mut r);
        assert_eq!(odd(&r), AT_FIRST, "{end}");
    }
}

#[test]
fn in_3d_the_layer_of_a_solid_is_meant_and_its_lines_go_with_it() {
    let mut r = crate::rig::line::ludwig(ludwig_ops::modes::Mode::Solid);
    let new = |id: &str| Edit::AddLayer { id: LayerId(id.into()), def: LayerDef::new(id.into()) };
    let lay = |id: &str, on: &str| Edit::Lay {
        sheet: sid("frame"),
        id: ItemId(id.into()),
        layer: Some(LayerId(on.into())),
        own: Own::default(),
    };
    commit(&mut r, vec![new("Frames"), new("Rest")]);
    commit(&mut r, vec![lay("outline", "Frames")]);
    let solid = r#"{"do":"part","part":"frame","place":0}"#;
    r.cmd(solid);
    run(&mut r, "layer_alone");
    assert_eq!(odd(&r), "Rest hidden");
    run(&mut r, "layer_alone");
    r.cmd(solid);
    run(&mut r, "put_on_layer");
    said(&mut r, "rest");
    let outline = r.pad.book().sheet(&sid("frame")).unwrap().item(&ItemId("outline".into())).unwrap().clone();
    assert_eq!(outline.on.unwrap().layer.0, "Rest");
    r.cmd(solid);
    run(&mut r, "hide_layer");
    assert_eq!(odd(&r), "Rest hidden");
}

#[test]
fn a_program_says_it_of_the_others() {
    let mut r = rig();
    let mut call = |args: &str| {
        let args = json::parse(args).unwrap();
        r.pad.propose(Request { id: "layer".into(), args, checks: vec![], layer: None }).map_err(|e| e.to_string())?;
        let id = r.pad.proposal().unwrap().id.clone();
        r.pad.commit_proposal(r.pad.revision(), &id).unwrap();
        Ok::<_, String>(odd(&r))
    };
    assert_eq!(
        call(r#"{"layer":"Walls","others":"hide"}"#).unwrap(),
        "Doors hidden, Grid hidden and locked, Old hidden"
    );
    assert_eq!(call(r#"{"layer":"Walls","others":"show"}"#).unwrap(), "");
    assert!(call(r#"{"layer":"Walls","others":"fade"}"#).unwrap_err().contains("`others`"));
}

/// The key of a layer in the list.
#[test]
fn the_list_has_a_layer_alone_and_brings_the_others_back() {
    let mut r = rig();
    r.cmd(r#"{"do":"layer_alone","layer":"Doors"}"#);
    assert_eq!(odd(&r), "Walls hidden, Grid hidden and locked, Old hidden");
    r.cmd(r#"{"do":"layer_alone","layer":"Doors"}"#);
    assert_eq!(odd(&r), AT_FIRST);
    r.cmd(r#"{"do":"layer_alone","layer":"Old"}"#);
    assert_eq!(odd(&r), "Walls hidden, Doors hidden, Grid hidden and locked", "a hidden one is shown to be alone");
    r.cmd(r#"{"do":"layer_alone","layer":"Old"}"#);
    assert_eq!(odd(&r), AT_FIRST);
}

fn layers(r: &Rig) -> Vec<(String, Option<String>)> {
    r.pad.book().live_layers().map(|l| (l.def.name.clone(), l.def.system.clone())).collect()
}

#[test]
fn a_hand_goes_past_what_is_faded_and_a_lock_does_not_hide_it() {
    let mut r = rig();
    r.cmd(r#"{"do":"set_layer","layer":"Walls","faded":true}"#);
    r.pick(p(0.0, 250.0));
    assert_eq!(r.pad.chrome().status.selected, 0);
    r.drag(p(-50.0, 600.0), p(450.0, -100.0));
    assert_eq!(r.pad.chrome().status.selected, 1, "c on Doors alone");
    r.cmd(r#"{"do":"set_layer","layer":"Walls","faded":false}"#);
    r.pick(p(0.0, 250.0));
    assert_eq!(r.pad.chrome().status.selected, 1);
}

#[test]
fn a_layer_taken_in_hand_is_shown() {
    let mut r = rig();
    r.cmd(r#"{"do":"set_layer","layers":["Walls","Old"],"faded":true}"#);
    r.cmd(r#"{"do":"pick_layer","layer":"Old"}"#);
    assert_eq!(odd(&r), "Walls faded, Grid locked");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(odd(&r), "Walls faded, Grid locked, Old hidden and faded");
}

#[test]
fn a_system_is_there_while_a_layer_is_in_it() {
    let mut r = rig();
    r.cmd(r#"{"do":"set_layer","layers":["Walls","Doors"],"system":"Structure"}"#);
    let of = |name: &str, system: Option<&str>| (name.to_owned(), system.map(str::to_owned));
    let kept = [of("Walls", Some("Structure")), of("Doors", Some("Structure")), of("Grid", None), of("Old", None)];
    assert_eq!(layers(&r), kept);
    r.cmd(r#"{"do":"undo"}"#);
    assert!(layers(&r).iter().all(|(_, system)| system.is_none()), "one step");
    r.cmd(r#"{"do":"set_layer","layer":"Walls","system":" Structure "}"#);
    r.cmd(r#"{"do":"pick_layer","layer":"Walls"}"#);
    r.cmd(r#"{"do":"new_layer","name":"Beams"}"#);
    assert_eq!(layers(&r)[4], of("Beams", Some("Structure")), "a new one goes with the one in hand");
    r.cmd(r#"{"do":"set_layer","layer":"Walls","system":""}"#);
    assert_eq!(layers(&r)[0], of("Walls", None));
}

#[test]
fn all_that_lies_on_layers_is_chosen_but_for_what_is_locked() {
    let mut r = rig();
    r.pick(p(800.0, 250.0));
    r.cmd(r#"{"do":"choose_on","layers":["Walls","Doors","Grid"]}"#);
    assert_eq!(r.pad.chrome().status.selected, 3, "a, b and c; not d, which is locked, nor e, which was chosen before");
    let on = json::to_string(&r.pad.held_by_layers());
    assert!(on.starts_with(r#"[{"id":"Walls","items":2,"sheets":1,"solids":0},{"id":"Doors","items":1,"#), "{on}");
    assert!(on.contains(r#"{"id":"Old","items":0,"sheets":0,"solids":0},{"id":null,"items":"#), "{on}");
}

#[test]
fn what_lies_on_a_layer_goes_with_it_and_one_undo_brings_all_back() {
    let mut r = rig();
    let there = |r: &Rig| r.sheet().live().filter(|i| ["a", "b", "c", "d", "e"].contains(&&*i.meta.id)).count();
    r.cmd(r#"{"do":"delete_layer","layers":["Walls","Doors"]}"#);
    assert_eq!((there(&r), layers(&r).len()), (2, 2));
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!((there(&r), layers(&r).len()), (5, 4));
    let refused = r.pad.command(json::from_str(r#"{"do":"delete_layer","layer":"Grid"}"#).unwrap()).unwrap_err();
    assert!(refused.to_string().contains("Grid"), "a locked one keeps what lies on it: {refused}");
    assert_eq!((there(&r), layers(&r).len()), (5, 4));
}
