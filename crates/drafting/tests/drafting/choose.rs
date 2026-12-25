//! Choosing by what things are (G7b, V234): a window whose steps narrow the choice, on the sheet and in 3D.

use crate::properties::{p, rig};
use crate::rig::Rig;
use crate::rig::framed::{commit, sid};
use crate::rig::line::said;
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
fn it_goes_to_another_sheet_and_gives_a_command_what_it_asks_for() {
    let mut r = three();
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    r.cmd(r#"{"do":"run","id":"choose"}"#);
    r.cmd(r##"{"do":"sift","sheet":"sill","steps":{"colour":"#A84A2C"}}"##);
    assert_eq!((r.pad.active_sheet().clone(), chosen(&r)), (sid("sill"), 2));

    r.cmd(r#"{"do":"cancel"}"#);
    said(&mut r, "M");
    assert_eq!(chosen(&r), 0);
    sift(&mut r, r##"{"colour":"#A84A2C","dash":"dashed"}"##);
    assert_eq!(chosen(&r), 1);
    assert_eq!(r.pad.chrome().tool, "move", "it still asks what to move");
}
