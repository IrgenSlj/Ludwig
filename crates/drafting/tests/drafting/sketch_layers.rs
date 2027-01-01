//! Layers of a sketch's own (2.7, V284): while a sketch is in hand the list is its, a mark goes on the one picked there, and the
//! layers of the project stay as they were.

use crate::rig::Rig;
use crate::rig::line::typed;
use ludwig_book::json;
use ludwig_book::layer::LayerId;
use ludwig_book::model::SheetId;
use ludwig_drafting::ENTRIES;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::pad::{Config, LayerView, LayersView, Pad};
use ludwig_sketchbook::tool::catalogue::Catalogue;

/// Ludwig in 2D, its project with a layer Walls that is picked, then a sketch over the drawing with a mark on no layer.
fn sketched() -> Rig {
    let mut r = Rig::new(Catalogue::with(&ENTRIES));
    r.pad =
        Pad::new(Config { project: "test".into(), seed: 7, epoch_ms: 1.0e12, catalogue: Catalogue::with(&ENTRIES) });
    r.cmd(r#"{"do":"resize","width":800,"height":600}"#);
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.cmd(r#"{"do":"mode","mode":"design"}"#);
    r.cmd(r#"{"do":"new_layer","name":"Walls"}"#);
    r.cmd(r#"{"do":"mode","mode":"sketch"}"#);
    stroke(&mut r, 0.3);
    r
}

fn stroke(r: &mut Rig, y: f64) {
    let at = |x: f64| r.pad.viewport().to_sheet(Point2::new(800.0 * x, 600.0 * y));
    let (a, b) = (at(0.3), at(0.7));
    r.drag(a, b);
}

fn listed(r: &Rig) -> Option<LayersView> {
    let chrome = r.pad.chrome();
    chrome.in_sketch.or(chrome.layers)
}

/// The list: each layer with how many marks lie on it, a star at the picked one; `-` where there is no list.
fn list(r: &Rig) -> String {
    let Some(view) = listed(r) else { return "-".into() };
    let held = r.pad.held_by_layers();
    let on = |id: &str| held.iter().find(|h| h.id.as_ref().is_some_and(|l| l.0 == id)).map_or(0, |h| h.items);
    let star = |id: &String| if view.picked.as_ref() == Some(id) { "*" } else { "" };
    let one = |l: &LayerView| format!("{} {}{}", l.def.name, on(&l.id), star(&l.id));
    view.list.iter().map(one).collect::<Vec<_>>().join(", ")
}

fn id(r: &Rig, name: &str) -> String {
    listed(r).unwrap().list.iter().find(|l| l.def.name == name).unwrap().id.clone()
}

fn mode(r: &mut Rig, mode: &str) {
    r.cmd(&format!(r#"{{"do":"mode","mode":"{mode}"}}"#));
}

#[test]
fn a_sketch_lists_its_own_layers_and_the_drawing_those_of_the_project() {
    let mut r = sketched();
    assert_eq!(list(&r), "", "the sketch has none yet, and shows none of the project");
    r.cmd(r#"{"do":"new_layer","name":"Shadows"}"#);
    stroke(&mut r, 0.5);
    assert_eq!(list(&r), "Shadows 1*", "what is drawn goes on the one in hand");
    mode(&mut r, "design");
    assert_eq!(list(&r), "Walls 0*", "the project's own pick is as it was");
    mode(&mut r, "sketch");
    stroke(&mut r, 0.6);
    assert_eq!(list(&r), "Shadows 2*");
}

#[test]
fn a_mark_looks_the_same_on_a_layer_of_its_sketch() {
    let mut r = sketched();
    let pen = |r: &Rig| {
        let book = r.pad.book();
        book.pen(book.sheet(r.pad.active_sheet()).unwrap().live().last().unwrap())
    };
    let was = pen(&r);
    r.cmd(r#"{"do":"new_layer","name":"Shadows"}"#);
    stroke(&mut r, 0.5);
    assert_eq!(pen(&r), was);
}

#[test]
fn names_are_free_in_another_sketch_and_in_the_project() {
    let mut r = sketched();
    r.cmd(r#"{"do":"new_layer","name":"Walls"}"#);
    let again = json::from_str(r#"{"do":"new_layer","name":"walls"}"#).unwrap();
    assert!(r.pad.command(again).is_err(), "within one sketch a name is there once");
    r.cmd(r#"{"do":"new_sheet","kind":"trace","name":"Other"}"#);
    assert_eq!(list(&r), "", "the other sketch has its own, and the pick does not go along");
    r.cmd(r#"{"do":"new_layer","name":"Walls"}"#);
    assert_eq!(list(&r), "Walls 0*");
}

#[test]
fn a_layer_is_hidden_alone_and_deleted_with_its_marks_each_in_one_step() {
    let mut r = sketched();
    let sketch = r.pad.active_sheet().0.clone();
    r.cmd(r#"{"do":"new_layer","name":"Shadows"}"#);
    stroke(&mut r, 0.5);
    r.cmd(r#"{"do":"new_layer","name":"People"}"#);
    stroke(&mut r, 0.6);
    let shown = |r: &Rig| {
        let layers = listed(r).unwrap().list;
        layers.iter().filter(|l| !l.def.hidden).map(|l| l.def.name.clone()).collect::<Vec<_>>().join(", ")
    };
    let shadows = id(&r, "Shadows");
    r.cmd(&format!(r#"{{"do":"layer_alone","layer":"{shadows}"}}"#));
    assert_eq!(shown(&r), "Shadows");
    mode(&mut r, "design");
    assert_eq!(shown(&r), "Walls", "the project's are not touched");
    mode(&mut r, "sketch");
    assert_eq!(shown(&r), "Walls", "with the drawing in hand, none of a sketch");
    r.cmd(&format!(r#"{{"do":"select","sheet":"{sketch}"}}"#));
    assert_eq!(shown(&r), "Shadows");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(shown(&r), "Shadows, People");
    r.cmd(&format!(r#"{{"do":"delete_layer","layers":["{shadows}"]}}"#));
    assert_eq!(list(&r), "People 1*");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(list(&r), "Shadows 1, People 1*");
}

/// By hand: what lies on a layer is picked, or its name is typed, as on a drawing.
#[test]
fn the_layer_commands_work_on_a_sketch_by_its_own_layers() {
    let mut r = sketched();
    r.cmd(r#"{"do":"new_layer","name":"Walls"}"#);
    stroke(&mut r, 0.5);
    r.cmd(r#"{"do":"new_layer","name":"People"}"#);
    stroke(&mut r, 0.6);
    let hidden = |r: &Rig, name: &str| listed(r).unwrap().list.iter().find(|l| l.def.name == name).unwrap().def.hidden;
    r.cmd(r#"{"do":"run","id":"hide_layer"}"#);
    typed(&mut r, "walls");
    assert!(hidden(&r, "Walls") && !hidden(&r, "People"));
    mode(&mut r, "design");
    assert!(!hidden(&r, "Walls"), "the project's own of that name is as it was");
}

#[test]
fn a_sketch_is_deleted_with_all_its_layers_in_one_step() {
    let mut r = sketched();
    let on: SheetId = r.pad.active_sheet().clone();
    for name in ["Shadows", "People"] {
        r.cmd(&format!(r#"{{"do":"new_layer","name":"{name}"}}"#));
    }
    stroke(&mut r, 0.5);
    let hash = "a".repeat(64);
    let place = json::to_string(&r.pad.viewport().lay(Point2::new(40.0, 30.0), 720.0, 400));
    let sheet = &on.0;
    r.cmd(&format!(r#"{{"do":"keep_behind","sheet":"{sheet}","hash":"{hash}","w":400,"h":300,"place":{place}}}"#));
    let own = |r: &Rig| r.pad.book().layers_of(&on).count();
    assert_eq!(own(&r), 3, "the background is one of its layers");
    r.cmd(&format!(r#"{{"do":"delete_sheet","sheet":"{sheet}"}}"#));
    let live = |r: &Rig| r.pad.book().layers.iter().filter(|l| !l.meta.deleted).count();
    assert_eq!((own(&r), live(&r)), (0, 1), "only the project's is left");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!((own(&r), live(&r)), (3, 4));
}

#[test]
fn a_layer_of_the_project_is_not_picked_for_a_sketch() {
    let mut r = sketched();
    let walls = r.pad.book().live_layers().next().unwrap().id();
    let LayerId(walls) = walls;
    let pick = json::from_str(&format!(r#"{{"do":"pick_layer","layer":"{walls}"}}"#)).unwrap();
    assert!(r.pad.command(pick).is_err());
    assert_eq!(list(&r), "");
}

#[test]
fn a_sketch_is_copied_with_its_layers_in_one_step_and_the_copy_is_in_hand() {
    let mut r = sketched();
    r.cmd(r#"{"do":"new_layer","name":"Shadows"}"#);
    stroke(&mut r, 0.5);
    let sketches = |r: &Rig| {
        let all = r.pad.chrome().sheets.into_iter().filter(|s| s.name.starts_with("Sketch"));
        all.map(|s| s.name).collect::<Vec<_>>()
    };
    let copy = |r: &mut Rig| r.cmd(&format!(r#"{{"do":"copy_sketch","sheet":"{}"}}"#, r.pad.active_sheet().0));
    copy(&mut r);
    assert_eq!(sketches(&r), ["Sketch 1", "Sketch 1 copy"]);
    assert_eq!(list(&r), "Shadows 1*", "the copy has a layer of its own, with what lay on it, and it is in hand");
    stroke(&mut r, 0.6);
    assert_eq!(list(&r), "Shadows 2*");
    copy(&mut r);
    assert_eq!(
        sketches(&r),
        ["Sketch 1", "Sketch 1 copy", "Sketch 1 copy 2"],
        "a copy of a copy is called after the first"
    );
    for left in [vec!["Sketch 1", "Sketch 1 copy"], vec!["Sketch 1", "Sketch 1 copy"], vec!["Sketch 1"]] {
        r.cmd(r#"{"do":"undo"}"#);
        assert_eq!(sketches(&r), left);
    }
    r.cmd(r#"{"do":"mode","mode":"sketch"}"#);
    assert_eq!(list(&r), "Shadows 1", "the first is as it was");
}
