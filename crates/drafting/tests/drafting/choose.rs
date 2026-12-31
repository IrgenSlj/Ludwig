//! Choosing by what things are (G7b, V234): a window whose steps narrow the choice, on the sheet and in 3D.

use crate::properties::rig;
use crate::rig::Rig;
use crate::rig::framed::{commit, sid};
use crate::rig::line::said;
use crate::rig::p;
use ludwig_book::edit::Edit;
use ludwig_book::json::{self, Value};
use ludwig_book::model::ItemId;
use ludwig_book::pen::{Colour, Dash};

/// Upright `a`, `b` and `c`; `b` and `c` are red, `c` is dashed too.
fn three() -> Rig {
    let mut r = rig();
    let look = |r: &Rig, id: &str, dash| {
        let was = r.pad.book().pen(r.pad.book().sheet(&sid("sill")).unwrap().item(&ItemId(id.into())).unwrap());
        let pen = ludwig_book::model::Pen { colour: Some(Colour(0xa8_4a2c)), dash, ..was };
        Edit::Restyle { sheet: sid("sill"), id: ItemId(id.into()), pen }
    };
    let edits = vec![look(&r, "b", Dash::Solid), look(&r, "c", Dash::Dashed)];
    commit(&mut r, edits);
    r
}

fn sift(r: &mut Rig, steps: &str) {
    r.cmd(&format!(r#"{{"do":"sift","steps":{steps}}}"#));
}

fn chosen(r: &Rig) -> usize {
    r.pad.chrome().status.selected
}

fn window(r: &Rig) -> Value {
    json::parse(&json::to_string(&r.pad.chrome().choose.expect("the window is open"))).unwrap()
}

/// How many the last step left, and all it started from.
fn told(r: &Rig) -> (Vec<u64>, u64) {
    let w = window(r);
    let n = |v: Option<&Value>| match v {
        Some(Value::Uint(n)) => *n,
        other => panic!("{other:?}"),
    };
    let steps = w.get("steps").and_then(Value::as_array).unwrap();
    (steps.iter().map(|s| n(s.get("left"))).collect(), n(w.get("whole")))
}

#[test]
fn three_steps_narrow_the_lines_to_the_red_and_to_the_dashed() {
    let mut r = three();
    assert!(r.pad.chrome().choose.is_none());
    said(&mut r, "QS");
    let whole = told(&r).1;
    assert_eq!((chosen(&r), told(&r).0.len()), (0, 0), "opening it chooses nothing");

    sift(&mut r, r#"{"kind":"line"}"#);
    let lines = chosen(&r);
    assert!(lines >= 3 && lines as u64 <= whole);
    sift(&mut r, r##"{"kind":"line","colour":"#A84A2C"}"##);
    assert_eq!(chosen(&r), 2);
    sift(&mut r, r##"{"kind":"line","colour":"#A84A2C","dash":"dashed"}"##);
    assert_eq!((chosen(&r), told(&r).0), (1, vec![lines as u64, 2, 1]));

    // The one in the middle taken away widens it again.
    sift(&mut r, r#"{"kind":"line","dash":"dashed"}"#);
    assert_eq!(told(&r).0, [lines as u64, 1]);
    sift(&mut r, "{}");
    assert_eq!((chosen(&r), told(&r).0.len(), told(&r).1), (0, 0, whole));
    said(&mut r, "QS");
    assert!(r.pad.chrome().choose.is_none(), "its key again shuts it");
}

#[test]
fn it_narrows_what_is_chosen_and_gives_that_back() {
    let mut r = three();
    r.cmd(r#"{"do":"run","id":"choose"}"#);
    r.pick(p(0.0, 250.0));
    assert!(told(&r).1 >= 3, "one thing alone is nothing to narrow");
    r.mods.shift = true;
    r.pick(p(200.0, 250.0));
    r.mods.shift = false;
    assert_eq!((chosen(&r), told(&r).1), (2, 2));
    assert_eq!(window(&r).get("chosen"), Some(&Value::Bool(true)));

    sift(&mut r, r##"{"colour":"#A84A2C"}"##);
    assert_eq!((chosen(&r), told(&r)), (1, (vec![1], 2)));
    sift(&mut r, "{}");
    assert_eq!(chosen(&r), 2, "the choice it started from is back");

    // Another click starts it anew.
    sift(&mut r, r##"{"colour":"#A84A2C"}"##);
    r.pick(p(400.0, 250.0));
    assert!(told(&r).0.is_empty());
}

#[test]
fn it_gives_a_command_what_it_asks_for() {
    let mut r = three();
    r.cmd(r#"{"do":"run","id":"choose"}"#);
    said(&mut r, "M");
    assert_eq!(chosen(&r), 0);
    sift(&mut r, r##"{"colour":"#A84A2C","dash":"dashed"}"##);
    assert_eq!(chosen(&r), 1);
    assert_eq!(r.pad.chrome().tool, "move", "it still asks what to move");
}

#[test]
fn what_lies_on_a_locked_layer_is_told_and_not_chosen() {
    let mut r = three();
    r.cmd(r#"{"do":"run","id":"choose"}"#);
    sift(&mut r, r#"{"kind":"line"}"#);
    r.cmd(r#"{"do":"new_layer","name":"Kept"}"#);
    let layer = r.pad.book().layers.iter().find(|l| l.def.name == "Kept").unwrap().meta.id.clone();
    r.cmd(&format!(r#"{{"do":"pick_layer","layer":"{layer}"}}"#));
    r.cmd(r#"{"do":"cancel"}"#);
    r.cmd(&format!(r#"{{"do":"set_layer","layer":"{layer}","locked":true}}"#));
    let now = window(&r);
    let locked = |v: &Value| matches!(v.get("locked"), Some(Value::Uint(n)) if *n >= 3);
    assert!(locked(&now), "{now:?}");
    assert_eq!(told(&r).1, 0);
    sift(&mut r, r#"{"kind":"line"}"#);
    assert_eq!(chosen(&r), 0);
    assert!(locked(&window(&r)), "of the lines too");
}

#[test]
fn a_step_that_is_looked_at_lights_its_things_and_chooses_nothing() {
    let mut r = three();
    r.cmd(r#"{"do":"run","id":"choose"}"#);
    let lines = |r: &mut Rig| {
        let draft = r.pad.take_scene().draft.map(|d| d.parts).unwrap_or_default();
        draft
            .iter()
            .map(|p| if let ludwig_book::paint::Geom::Lines { segs, .. } = &p.geom { segs.len() } else { 0 })
            .sum::<usize>()
    };
    r.cmd(r##"{"do":"preview","steps":{"colour":"#A84A2C"}}"##);
    assert_eq!((chosen(&r), lines(&mut r)), (0, 8), "a box of four sides round each");
    r.cmd(r#"{"do":"preview"}"#);
    assert_eq!(lines(&mut r), 0);

    // How many there would be without a step, before it is taken away.
    sift(&mut r, r##"{"kind":"line","colour":"#A84A2C","dash":"dashed"}"##);
    let w = window(&r);
    let steps = w.get("steps").and_then(Value::as_array).unwrap();
    assert!(
        matches!(steps[2].get("without"), Some(Value::Uint(2)))
            && matches!(steps[1].get("without"), Some(Value::Uint(1)))
    );
}

/// One thing that is chosen gives the steps: what is like it is chosen by one word, and each step can go again (2.3).
#[test]
fn like_this_one_makes_the_steps_that_it_says() {
    let mut r = three();
    said(&mut r, "QS");
    assert!(window(&r).get("one").is_none(), "nothing is chosen");
    r.pick(p(200.0, 250.0));
    let w = window(&r);
    assert_eq!(w.get("one").and_then(Value::as_str), Some("b"));
    assert_eq!(w.get("like").and_then(Value::as_str), Some("line"));

    r.cmd(r#"{"do":"preview","steps":{"as":"b"}}"#);
    assert_eq!(chosen(&r), 1, "a look chooses nothing");
    sift(&mut r, r#"{"as":"b"}"#);
    assert_eq!(chosen(&r), 1, "c is dashed");
    let steps = window(&r).get("steps").and_then(Value::as_array).unwrap().len();
    assert_eq!(steps, 5, "kind, layer, colour, line and size");
    sift(&mut r, r#"{"as":"b","dash":["solid","dashed"]}"#);
    assert_eq!(chosen(&r), 2, "b and c");

    let was = chosen(&r);
    let cmd = json::from_str(r#"{"do":"sift","steps":{"as":"nobody"}}"#).unwrap();
    assert!(r.pad.command(cmd).unwrap_err().to_string().contains("nobody"));
    assert_eq!(chosen(&r), was, "a refused one changes nothing");
}
