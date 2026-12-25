//! What is on a locked layer stays as it is, and never keeps the rest from changing: a command works on what is free and says how
//! many it left (V226).

use crate::rig::Rig;
use crate::rig::framed::{commit, framed, sid};
use ludwig_book::edit::Edit;
use ludwig_book::json;
use ludwig_book::layer::{LayerDef, LayerId, Own};
use ludwig_book::model::{Body, ItemId, Path};
use ludwig_drafting::refs::TOL;
use ludwig_plane::path::{Path as PlanePath, Span};
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::pad::Request;

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

/// Four upright lines 200 apart on the sill, a, b, c and d; b is on Walls, which is locked.
fn rig() -> Rig {
    let mut r = framed();
    let pen = r.pad.style().pen;
    let walls = LayerId("walls".into());
    let mut edits = vec![Edit::AddLayer { id: walls.clone(), def: LayerDef::new("Walls".into()) }];
    for (i, id) in ["a", "b", "c", "d"].into_iter().enumerate() {
        let x = 200.0 * i as f64;
        let path = PlanePath::new(p(x, 0.0), &[Span::Line { to: p(x, 500.0) }], TOL).unwrap();
        let body = Body::Path(Path::new(path, 1.0));
        edits.push(Edit::Add { sheet: sid("sill"), id: ItemId(id.into()), pen, layer: None, body });
    }
    let of = |id: &str| ItemId(id.into());
    edits.push(Edit::Lay { sheet: sid("sill"), id: of("b"), layer: Some(walls.clone()), own: Own::default() });
    commit(&mut r, edits);
    let def = LayerDef { locked: true, ..LayerDef::new("Walls".into()) };
    commit(&mut r, vec![Edit::SetLayer { id: walls, def }]);
    r.cmd(r#"{"do":"select","sheet":"sill"}"#);
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.cmd(r#"{"do":"mode","mode":"design"}"#);
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    r.cmd(r#"{"do":"run","id":"zoom_fit"}"#);
    r
}

/// Where each line starts, whole mm.
fn starts(r: &Rig) -> Vec<(String, i64, i64)> {
    let at = |i: &ludwig_book::model::Item| {
        let q = i.place.apply(crate::rig::path(i).start());
        (i.meta.id.clone(), q.x.round() as i64, q.y.round() as i64)
    };
    r.drawn().iter().map(at).collect()
}

fn names(r: &Rig) -> Vec<String> {
    r.drawn().iter().map(|i| i.meta.id.clone()).collect()
}

fn run(r: &mut Rig, id: &str) {
    r.cmd(&format!(r#"{{"do":"run","id":"{id}"}}"#));
}

fn notice(r: &Rig) -> String {
    r.pad.chrome().notice.map(|n| n.text).unwrap_or_default()
}

fn all(r: &mut Rig) {
    r.drag(p(-100.0, 600.0), p(700.0, -100.0));
    assert_eq!(r.pad.chrome().status.selected, 4, "a window takes what is locked too: it can be looked at");
}

const LEFT: &str = "1 stays as it is: Walls is locked";

#[test]
fn delete_takes_what_is_free() {
    let mut r = rig();
    all(&mut r);
    r.cmd(r#"{"do":"delete"}"#);
    assert_eq!((names(&r), notice(&r).as_str()), (vec!["b".to_owned()], LEFT));
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(names(&r).len(), 4);
}

#[test]
fn a_drag_and_the_move_command_carry_what_is_free() {
    let moved = |r: &Rig, dy: i64| {
        let at: Vec<_> = starts(r).into_iter().map(|(id, _, y)| (id, y)).collect();
        assert_eq!(at, [("a", dy), ("b", 0), ("c", dy), ("d", dy)].map(|(id, y)| (id.to_owned(), y)));
        assert_eq!(notice(r), LEFT);
    };
    let mut r = rig();
    all(&mut r);
    r.drag(p(0.0, 250.0), p(0.0, 350.0));
    moved(&r, 100);

    // Selected before the command, and picked for it.
    let mut r = rig();
    all(&mut r);
    run(&mut r, "move");
    assert_eq!((r.pad.chrome().status.selected, notice(&r).as_str()), (3, LEFT));
    let mut r = rig();
    run(&mut r, "move");
    r.drag(p(-100.0, 600.0), p(700.0, -100.0));
    r.cmd(r#"{"do":"finish"}"#);
    assert_eq!((r.pad.chrome().status.selected, notice(&r).as_str()), (3, LEFT));
}

#[test]
fn with_nothing_free_a_command_says_so_and_asks_for_other_things() {
    let mut r = rig();
    r.tap(p(200.0, 250.0));
    assert_eq!(r.pad.chrome().status.selected, 1);
    run(&mut r, "move");
    assert_eq!((r.pad.chrome().status.selected, notice(&r).as_str()), (0, "Walls is locked"));
    r.tap(p(200.0, 250.0));
    r.cmd(r#"{"do":"finish"}"#);
    assert_eq!((r.pad.chrome().status.selected, notice(&r).as_str()), (0, "Walls is locked"));
    r.tap(p(400.0, 250.0));
    r.cmd(r#"{"do":"finish"}"#);
    assert_eq!((r.pad.chrome().status.selected, r.pad.chrome().picks), (1, false), "it goes on with the free one");

    let mut r = rig();
    r.tap(p(200.0, 250.0));
    r.cmd(r#"{"do":"delete"}"#);
    assert_eq!((names(&r).len(), notice(&r).as_str()), (4, "Walls is locked"));
}

#[test]
fn stretch_equal_parts_and_group_leave_it_too() {
    let mut r = rig();
    run(&mut r, "stretch");
    r.drag(p(700.0, 600.0), p(-100.0, 400.0));
    r.tap(p(300.0, -50.0));
    r.tap(p(300.0, -150.0));
    let ends: Vec<i64> = r.drawn().iter().map(|i| crate::rig::path(i).end().y.round() as i64).collect();
    assert!(ends[1] == 500 && [0, 2, 3].iter().all(|i| ends[*i] < 420), "{ends:?}");
    assert_eq!(notice(&r), LEFT);

    let mut r = rig();
    all(&mut r);
    run(&mut r, "equal_parts");
    r.cmd(r#"{"do":"finish"}"#);
    let parts: Vec<usize> = r.drawn().iter().map(|i| crate::rig::path(i).spans().count()).collect();
    assert_eq!((parts, notice(&r).as_str()), (vec![2, 1, 2, 2], LEFT));

    let mut r = rig();
    all(&mut r);
    run(&mut r, "group");
    let tied: Vec<bool> = r.drawn().iter().map(|i| i.tied.is_some()).collect();
    assert_eq!((tied, notice(&r).as_str()), (vec![true, false, true, true], LEFT));
}

#[test]
fn a_group_with_one_that_is_locked_stays_whole() {
    let mut r = rig();
    let args = json::parse(r#"{"layer":"Walls","locked":false}"#).unwrap();
    call(&mut r, "layer", args);
    call(&mut r, "group", json::parse(r#"{"items":["a","b"]}"#).unwrap());
    call(&mut r, "layer", json::parse(r#"{"layer":"Walls","locked":true}"#).unwrap());
    all(&mut r);
    r.cmd(r#"{"do":"delete"}"#);
    assert_eq!((names(&r), notice(&r).as_str()), (vec!["a".into(), "b".into()], "2 stay as they are: Walls is locked"));
}

fn call(r: &mut Rig, id: &str, args: json::Value) {
    r.pad.propose(Request { id: id.into(), args, checks: vec![], layer: None }).unwrap();
    let id = r.pad.proposal().unwrap().id.clone();
    r.pad.commit_proposal(r.pad.revision(), &id).unwrap();
}
