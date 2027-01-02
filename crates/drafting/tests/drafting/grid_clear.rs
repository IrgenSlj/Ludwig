//! The names of the building's grid stand clear of what is built (V477): its lines end past the roof and the terrace, not past the
//! last line they cross.

use super::grid_leads::{ask, call, solid};
use crate::rig::Rig;
use crate::rig::framed::{commit, framed, sid};
use ludwig_book::edit::Edit;
use ludwig_book::grid::shown::{self, End};
use ludwig_book::grid::table::Table;
use ludwig_book::model::{Body, ItemId, SheetKind, View};
use ludwig_book::{json, placed};

/// Two lines across, 6000 apart, and two up, 5000 apart; a roof over them that goes past the last ones, and a terrace beside it.
fn rig() -> Rig {
    let mut r = framed();
    r.cmd(r#"{"do":"select","sheet":"sill"}"#);
    call(&mut r, "grid", r#"{"steps_across":"6000","steps_up":"5000"}"#);
    solid(&mut r, "Roof", [-1000.0, -2000.0, 9000.0, 6000.0]);
    solid(&mut r, "Terrace", [9000.0, 0.0, 13_000.0, 5000.0]);
    r
}

/// Where the lines end on the left, on the right, below and above.
fn sides(ends: &[End]) -> [f64; 4] {
    let of = |name: &str| ends.iter().find(|e| e.line.name == name).unwrap();
    [of("A").to.x, of("A").from.x, of("1").from.y, of("1").to.y].map(f64::round)
}

fn plan(r: &Rig) -> [f64; 4] {
    sides(&shown::ends(r.pad.book(), r.pad.book().sheet(&sid("sill")).unwrap()))
}

fn ground(r: &Rig) -> [f64; 4] {
    sides(&shown::on_ground(r.pad.book(), None))
}

#[test]
fn the_lines_end_past_a_roof_and_a_terrace() {
    let mut r = rig();
    // 10 mm on paper past it at 1:50, and half of that where no name is.
    assert_eq!(plan(&r), [-1500.0, 13_250.0, -2250.0, 6500.0]);
    assert_eq!(ground(&r), [-1500.0, 13_500.0, -2500.0, 6500.0], "in 3D either end may have the name");
    // What stands apart makes no line longer, and what is not seen neither.
    solid(&mut r, "Other house", [40_000.0, 0.0, 45_000.0, 5000.0]);
    assert_eq!(ground(&r)[1], 13_500.0);
    call(&mut r, "layer", r#"{"layer":"Outside","make":true}"#);
    let of = r.pad.book().parts.iter().find(|p| p.def.name == "Terrace").unwrap().meta.id.clone();
    call(&mut r, "describe", &format!(r#"{{"part":"{of}","layer":"Outside"}}"#));
    call(&mut r, "layer", r#"{"layer":"Outside","hidden":true}"#);
    assert_eq!(ground(&r), [-1500.0, 9500.0, -2500.0, 6500.0]);
}

#[test]
fn a_turned_grid_clears_it_along_its_own_lines() {
    let mut r = rig();
    call(&mut r, "grid", r#"{"turned":90}"#);
    let ends = shown::on_ground(r.pad.book(), None);
    let of = |name: &str| ends.iter().find(|e| e.line.name == name).unwrap();
    // 1 runs along -x now, and A along y.
    assert_eq!([of("1").to.x, of("1").from.x].map(f64::round), [-5500.0, 13_500.0]);
    assert_eq!([of("A").to.y, of("A").from.y].map(f64::round), [-2500.0, 6500.0]);
}

#[test]
fn how_far_is_said_for_all_sides_or_for_each() {
    let mut r = rig();
    call(&mut r, "grid", r#"{"run_clear":2000}"#);
    assert_eq!(plan(&r), [-3000.0, 15_000.0, -4000.0, 8000.0]);
    call(&mut r, "grid", r#"{"run_clear":[0,1000,2000,3000]}"#);
    assert_eq!((plan(&r), ground(&r)), ([-1000.0, 14_000.0, -4000.0, 9000.0], [-1000.0, 14_000.0, -4000.0, 9000.0]));
    let table = json::to_string(&Table::of(r.pad.book(), None));
    assert!(table.contains(r#""past":null,"clear":[0,1000,2000,3000]"#), "{table}");
    assert!(ask(&mut r, "grid", r#"{"run_clear":[1,2]}"#).unwrap_err().contains("four of them"));
    assert!(ask(&mut r, "grid", r#"{"run_clear":-1}"#).unwrap_err().contains("0 to 1000 m"));
    assert!(ask(&mut r, "grid", r#"{"run_clear":1,"run_past":1}"#).unwrap_err().contains("not both"));
    call(&mut r, "grid", r#"{"run_clear":"auto"}"#);
    assert_eq!(plan(&r), [-1500.0, 13_250.0, -2250.0, 6500.0]);
}

#[test]
fn an_older_grid_keeps_its_own_length() {
    let mut r = rig();
    call(&mut r, "grid", r#"{"run_past":20}"#);
    assert_eq!((plan(&r), ground(&r)), ([-1000.0, 6500.0, -500.0, 6000.0], [-1000.0, 6500.0, -500.0, 6000.0]));
    call(&mut r, "grid", r#"{"run_clear":1000}"#);
    assert_eq!(plan(&r)[1], 14_000.0, "one takes the place of the other");
}

#[test]
fn a_page_is_drawn_anew_when_what_is_built_grows() {
    let mut r = rig();
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.cmd(r#"{"do":"new_sheet","kind":"paper","name":"Sheet 1"}"#);
    let page = r.pad.active_sheet().clone();
    let (pen, id) = (r.pad.style().pen, ItemId("view".into()));
    let body = Body::View(View::whole(sid("frame"), 50.0));
    commit(&mut r, vec![Edit::Add { sheet: page.clone(), id: id.clone(), pen, layer: None, body }]);
    assert_eq!(r.pad.book().sheet(&page).unwrap().head.kind, SheetKind::Paper);
    let seen =
        |r: &Rig| placed::seen(r.pad.book(), Default::default(), r.pad.book().sheet(&page).unwrap().item(&id).unwrap());
    let was = seen(&r);
    r.cmd(r#"{"do":"select","sheet":"sill"}"#);
    assert_eq!(seen(&r), was);
    // It is drawn on another figure than the one that the page shows.
    solid(&mut r, "Steps", [13_000.0, 0.0, 14_000.0, 2000.0]);
    assert_ne!(seen(&r), was);
}
