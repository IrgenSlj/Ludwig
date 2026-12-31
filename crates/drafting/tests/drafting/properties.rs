//! The properties window (G6b, V235): what is chosen by hand is told as one thing, and what the window sets goes to all of it
//! as one step.

use crate::rig::Rig;
use crate::rig::framed::{commit, framed, sid};
use crate::rig::line::said;
use crate::rig::p;
use ludwig_book::edit::Edit;
use ludwig_book::json::{self, Value};
use ludwig_book::layer;
use ludwig_book::model::{Body, ItemId, Path};
use ludwig_drafting::refs::TOL;
use ludwig_plane::path::{Path as PlanePath, Span};

/// Three upright lines on the sill, 200 apart.
pub fn rig() -> Rig {
    let mut r = framed();
    let pen = r.pad.style().pen;
    let line = |(i, id): (usize, &str)| {
        let x = 200.0 * i as f64;
        let path = PlanePath::new(p(x, 0.0), &[Span::Line { to: p(x, 500.0) }], TOL).unwrap();
        Edit::Add {
            sheet: sid("sill"),
            id: ItemId(id.into()),
            pen,
            layer: None,
            body: Body::Path(Path::new(path, 1.0)),
        }
    };
    commit(&mut r, ["a", "b", "c"].into_iter().enumerate().map(line).collect());
    r.cmd(r#"{"do":"select","sheet":"sill"}"#);
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.cmd(r#"{"do":"mode","mode":"design"}"#);
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    r.cmd(r#"{"do":"run","id":"zoom_fit"}"#);
    r
}

fn row(r: &Rig, field: &str) -> Value {
    let told = json::parse(&json::to_string(&r.pad.chosen(true, false).unwrap())).unwrap();
    let rows = told.get("rows").and_then(Value::as_array).unwrap();
    rows.iter().find(|row| row.get("field").and_then(Value::as_str) == Some(field)).unwrap().clone()
}

fn weights(r: &Rig) -> Vec<u32> {
    r.drawn()
        .iter()
        .filter(|i| ["a", "b", "c"].contains(&&*i.meta.id))
        .map(|i| layer::weight(r.pad.book().pen(i)))
        .collect()
}

#[test]
fn the_window_opens_and_shuts_by_its_command_and_waits_for_a_choice() {
    let mut r = rig();
    assert!(!r.pad.chrome().properties && r.pad.chosen(true, false).is_none());
    r.cmd(r#"{"do":"run","id":"properties"}"#);
    assert!(r.pad.chrome().properties);
    assert!(r.pad.chrome().notice.unwrap().text.contains("choose something"));

    r.pick(p(0.0, 250.0));
    assert_eq!(row(&r, "layer").get("several"), None);
    said(&mut r, "PR");
    assert!(!r.pad.chrome().properties, "its key again shuts it");
    said(&mut r, "PR");
    assert!(r.pad.chrome().properties);
}

#[test]
fn what_the_window_sets_goes_to_all_that_is_chosen_as_one_step() {
    let mut r = rig();
    let was = weights(&r);
    r.drag(p(450.0, 600.0), p(-50.0, 300.0));
    let row = row(&r, "weight");
    assert_eq!(row.get("run").and_then(Value::as_str), Some("restyle"));
    let to = &row.get("to").and_then(Value::as_array).unwrap()[0];
    let ids = to.get("items").and_then(Value::as_array).unwrap();
    let ids: Vec<_> = ids.iter().map(|id| format!("{:?}", id.as_str().unwrap())).collect();
    let args = format!(r#"{{"items":[{}],"weight":70}}"#, ids.join(","));
    r.cmd(&format!(r#"{{"do":"row","id":"restyle","sheet":"sill","args":[{args}]}}"#));
    let now = weights(&r);
    assert!(now.iter().all(|w| *w == now[0]) && now != was, "{was:?} {now:?}");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(weights(&r), was);
}

#[test]
fn a_list_of_calls_is_one_step_and_one_refused_makes_none() {
    let mut r = rig();
    let was = weights(&r);
    let each = |ids: [&str; 2]| ids.map(|id| format!(r#"{{"items":["{id}"],"weight":100}}"#)).join(",");
    let list = |ids| format!(r#"{{"do":"row","id":"restyle","sheet":"sill","args":[{}]}}"#, each(ids));
    let half = r.pad.command(json::from_str(&list(["a", "gone"])).unwrap());
    assert!(half.unwrap_err().to_string().contains("gone is not on this sheet"));
    assert_eq!(weights(&r), was, "half of it would be a surprise");
    r.cmd(&list(["a", "b"]));
    assert_ne!(weights(&r), was);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(weights(&r), was, "one undo takes both back");
}

/// The owner's wish (V240): the thickness is typed too, and any within the range is kept as it was typed.
#[test]
fn a_thickness_between_those_offered_is_kept_as_it_is_typed() {
    let mut r = rig();
    r.pick(p(0.0, 250.0));
    let row_ = row(&r, "weight");
    let to = &row_.get("to").and_then(Value::as_array).unwrap()[0];
    let id = to.get("items").and_then(Value::as_array).unwrap()[0].as_str().unwrap().to_owned();
    let set = |r: &mut Rig, w: u32| {
        let set = format!(r#"{{"do":"row","id":"restyle","sheet":"sill","args":[{{"items":["{id}"],"weight":{w}}}]}}"#);
        r.pad.command(json::from_str(&set).unwrap()).map_err(|e| e.to_string())
    };
    let said = |r: &Rig| row(r, "weight").get("said").and_then(Value::as_str).unwrap().to_owned();
    for w in 7..=211 {
        set(&mut r, w).unwrap();
        assert_eq!(said(&r), w.to_string());
    }
    for beyond in [0, 1, 6, 212] {
        assert!(set(&mut r, beyond).unwrap_err().contains("0.07 mm to 2.11 mm"), "{beyond}");
        assert_eq!(said(&r), "211", "beyond the range it stays as it was");
    }
}

/// How many of the chosen things are lit on the drawing: each by its own line, with no box round it (V433).
fn lit_now(r: &mut Rig) -> usize {
    let parts = r.take_draft().expect("what is chosen is shown");
    assert!(!parts.iter().any(|p| matches!(p.geom, ludwig_book::paint::Geom::Frame(_))), "no boxes");
    parts.iter().filter(|p| !matches!(p.geom, ludwig_book::paint::Geom::Lit(_))).count()
}

/// DS5: of several kinds one is shown and changed alone; all stay chosen, and only those stay lit.
#[test]
fn one_kind_of_what_is_chosen_is_shown_and_changed_alone() {
    let mut r = rig();
    r.cmd(r#"{"do":"row","id":"circle","sheet":"sill","args":{"center":[100,250],"radius":40}}"#);
    let title = |r: &Rig| {
        let told = json::parse(&json::to_string(&r.pad.chosen(true, false).unwrap())).unwrap();
        told.get("title").and_then(Value::as_str).unwrap().to_owned()
    };
    r.take_draft();
    r.drag(p(450.0, 600.0), p(-50.0, 100.0));
    assert_eq!((title(&r), lit_now(&mut r)), ("4 things".into(), 4));

    r.cmd(r#"{"do":"kind","kind":"circle"}"#);
    assert_eq!((title(&r), lit_now(&mut r)), ("1 of 4".into(), 1));
    assert_eq!(r.pad.chrome().status.selected, 4, "all stay chosen");
    let row = row(&r, "weight");
    let to = &row.get("to").and_then(Value::as_array).unwrap()[0];
    assert_eq!(to.get("items").and_then(Value::as_array).unwrap().len(), 1, "a change goes to the circle alone");
    let id = to.get("items").and_then(Value::as_array).unwrap()[0].as_str().unwrap().to_owned();
    let was = weights(&r);
    r.cmd(&format!(r#"{{"do":"row","id":"restyle","sheet":"sill","args":[{{"items":["{id}"],"weight":100}}]}}"#));
    assert_eq!((weights(&r), title(&r)), (was, "1 of 4".into()), "and it goes on with that kind");

    r.cmd(r#"{"do":"kind"}"#);
    assert_eq!((title(&r), lit_now(&mut r)), ("4 things".into(), 4));

    // Something else chosen is told whole.
    r.cmd(r#"{"do":"kind","kind":"line"}"#);
    assert_eq!(title(&r), "3 of 4");
    r.cmd(r#"{"do":"cancel"}"#);
    r.drag(p(250.0, 600.0), p(-50.0, 100.0));
    assert_eq!((title(&r), lit_now(&mut r)), ("3 things".into(), 3));
}

/// DS5: Match in the window copies the other way round: the thing clicked gives its look to all that is chosen, as one step.
#[test]
fn match_in_the_window_takes_the_look_of_the_next_thing_clicked() {
    let mut r = rig();
    let give = |r: &mut Rig, id: &str, w: u32| {
        let args = format!(r#"{{"items":["{id}"],"weight":{w}}}"#);
        r.cmd(&format!(r#"{{"do":"row","id":"restyle","sheet":"sill","args":[{args}]}}"#));
    };
    give(&mut r, "a", 100);
    give(&mut r, "b", 13);
    let was = weights(&r);
    // The two at the right, then the look of the first.
    r.drag(p(450.0, 600.0), p(150.0, 300.0));
    assert_eq!(r.pad.chrome().status.selected, 2);
    r.cmd(r#"{"do":"like","on":true}"#);
    assert!(r.pad.chrome().status.likens);
    r.pick(p(-600.0, 250.0));
    assert_eq!((weights(&r), r.pad.chrome().status.likens), (was.clone(), true), "beside things it waits on");
    assert!(r.pad.chrome().notice.unwrap().text.contains("nothing lies there"));
    r.pick(p(0.0, 250.0));
    assert_eq!(weights(&r), [100, 100, 100]);
    assert_eq!((r.pad.chrome().status.selected, r.pad.chrome().status.likens), (2, false), "the two stay chosen");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(weights(&r), was, "one undo takes both back");

    // Esc lets go of it, and not of what is chosen.
    r.drag(p(450.0, 600.0), p(150.0, 300.0));
    r.cmd(r#"{"do":"like","on":true}"#);
    r.cmd(r#"{"do":"cancel"}"#);
    assert_eq!((r.pad.chrome().status.selected, r.pad.chrome().status.likens), (2, false));

    // Of several kinds only the one that is shown takes it.
    r.cmd(r#"{"do":"row","id":"circle","sheet":"sill","args":{"center":[300,250],"radius":40}}"#);
    let circle = |r: &Rig| {
        let all = r.drawn();
        let round =
            all.iter().find(|i| !["a", "b", "c"].contains(&&*i.meta.id) && ludwig_book::chosen::kind(i) == "circle");
        layer::weight(r.pad.book().pen(round.unwrap()))
    };
    let round = circle(&r);
    r.cmd(r#"{"do":"cancel"}"#);
    r.drag(p(450.0, 600.0), p(150.0, 300.0));
    r.cmd(r#"{"do":"kind","kind":"line"}"#);
    r.cmd(r#"{"do":"like","on":true}"#);
    r.pick(p(0.0, 250.0));
    assert_eq!((weights(&r), circle(&r)), (vec![100, 100, 100], round));
}
