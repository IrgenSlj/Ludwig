//! The building's grid leads (A3, V228): what stands on a line goes along when the line does.

use crate::rig::framed::{framed, sid};
use crate::rig::{Rig, path};
use ludwig_book::Point2;
use ludwig_book::frame::Frame;
use ludwig_book::json;
use ludwig_book::model::Part;
use ludwig_book::paint::Geom;
use ludwig_sketchbook::gesture::Phase;
use ludwig_sketchbook::pad::Request;

pub(super) fn ask(r: &mut Rig, row: &str, args: &str) -> Result<Vec<String>, String> {
    let ask = Request { id: row.into(), args: json::parse(args).unwrap(), checks: vec![], layer: None };
    let made = r.pad.propose(ask).map_err(|e| e.to_string())?;
    let (id, notes) = (made.id.clone(), made.notes.clone());
    r.pad.commit_proposal(r.pad.revision(), &id).unwrap();
    Ok(notes)
}

pub(super) fn call(r: &mut Rig, row: &str, args: &str) -> Vec<String> {
    ask(r, row, args).unwrap()
}

/// A solid 3000 high over a rectangle of the plan in hand.
pub(super) fn solid(r: &mut Rig, name: &str, [x, y, to_x, to_y]: [f64; 4]) {
    call(r, "rectangle", &format!(r#"{{"corners":[[{x},{y}],[{to_x},{to_y}]]}}"#));
    let outline = r.drawn().last().unwrap().meta.id.clone();
    call(r, "extrude", &format!(r#"{{"outline":"{outline}","depth":3000,"name":"{name}"}}"#));
}

/// Three lines across, 6000 apart, and two up, 5000 apart; a post where 2 and B cross, a slab over all and a wall along A.
/// All of it is bound.
fn rig() -> Rig {
    let mut r = framed();
    r.cmd(r#"{"do":"select","sheet":"sill"}"#);
    call(&mut r, "grid", r#"{"steps_across":"2x6000","steps_up":"5000","binds":"all"}"#);
    solid(&mut r, "Post", [5800.0, 4800.0, 6200.0, 5200.0]);
    solid(&mut r, "Slab", [0.0, 0.0, 12_000.0, 5000.0]);
    solid(&mut r, "Wall", [0.0, -100.0, 12_000.0, 100.0]);
    r
}

pub(super) fn part<'a>(r: &'a Rig, name: &str) -> &'a Part {
    r.pad.book().parts.iter().find(|p| p.def.name == name && !p.meta.deleted).unwrap()
}

/// Where the first corner of its outline stands in the model, at each of its places.
pub(super) fn stands(r: &Rig, name: &str) -> Vec<[f64; 2]> {
    let part = part(r, name);
    let sheet = r.pad.book().sheet(&sid("sill")).unwrap();
    let item = sheet.item(&part.def.outline).unwrap();
    let corner = item.place.apply(path(item).curves()[0].at(0.0));
    let at = |frame: &Frame| frame.to_world(corner).map(|p| [p.x, p.y]).unwrap();
    part.def.places.iter().map(|p| at(&p.frame)).collect()
}

#[test]
fn a_line_that_moves_takes_along_what_stands_on_it_and_nothing_else() {
    let mut r = rig();
    let said = call(&mut r, "grid", r#"{"grid_line":"2","stands":6500}"#).join(" ");
    assert_eq!(stands(&r, "Post"), [[6300.0, 4800.0]]);
    // What is centred on it only for it reaches over the lines beside it, and what runs along another.
    assert_eq!((stands(&r, "Slab"), stands(&r, "Wall")), (vec![[0.0, 0.0]], vec![[0.0, -100.0]]));
    assert!(said.contains("Post") && !said.contains("Slab"), "{said}");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(stands(&r, "Post"), [[5800.0, 4800.0]]);
    assert_eq!(r.pad.book().live_grid().unwrap().def.across[1].place, 6000.0);
    call(&mut r, "grid", r#"{"grid_line":"A","stands":-300}"#);
    assert_eq!((stands(&r, "Post"), stands(&r, "Wall")), (vec![[5800.0, 4800.0]], vec![[0.0, -400.0]]));
}

#[test]
fn new_steps_move_each_line_and_what_stands_on_both_goes_both_ways() {
    let mut r = rig();
    call(&mut r, "grid", r#"{"steps_across":"7000 6000","steps_up":"4000"}"#);
    assert_eq!(stands(&r, "Post"), [[6800.0, 3800.0]]);
}

#[test]
fn of_a_solid_in_many_places_those_on_the_line_go() {
    let mut r = rig();
    let id = part(&r, "Post").meta.id.clone();
    call(&mut r, "array", &format!(r#"{{"part":"{id}","columns":2,"rows":1,"spacing":[6000,0]}}"#));
    let was = stands(&r, "Post");
    assert_eq!(was, [[5800.0, 4800.0], [11_800.0, 4800.0]]);
    call(&mut r, "grid", r#"{"grid_line":"3","stands":12500}"#);
    assert_eq!(stands(&r, "Post"), [[5800.0, 4800.0], [12_300.0, 4800.0]]);
}

#[test]
fn the_lines_move_alone_when_asked_and_a_locked_layer_stays() {
    let mut r = rig();
    call(&mut r, "grid", r#"{"grid_line":"2","stands":6500,"alone":true}"#);
    assert_eq!(stands(&r, "Post"), [[5800.0, 4800.0]]);
    r.cmd(r#"{"do":"undo"}"#);
    let outline = part(&r, "Post").def.outline.0.clone();
    call(&mut r, "layer", r#"{"layer":"Posts"}"#);
    call(&mut r, "layer", &format!(r#"{{"layer":"Posts","items":["{outline}"]}}"#));
    call(&mut r, "layer", r#"{"layer":"Posts","locked":true}"#);
    let said = call(&mut r, "grid", r#"{"grid_line":"2","stands":6500}"#).join(" ");
    assert_eq!(stands(&r, "Post"), [[5800.0, 4800.0]]);
    assert!(said.contains("locked"), "{said}");
}

#[test]
fn the_whole_grid_moved_or_turned_takes_all_that_stands_on_it_and_a_held_line_does_not_go() {
    let mut r = rig();
    call(&mut r, "grid", r#"{"corner":[1000,500]}"#);
    assert_eq!((stands(&r, "Post"), stands(&r, "Wall")), (vec![[6800.0, 5300.0]], vec![[1000.0, 400.0]]));
    assert_eq!(stands(&r, "Slab"), [[0.0, 0.0]]);
    r.cmd(r#"{"do":"undo"}"#);
    call(&mut r, "grid", r#"{"turned":90}"#);
    let [[x, y]] = stands(&r, "Post")[..] else { panic!("one place") };
    assert!((x + 4800.0).abs() < 1e-6 && (y - 5800.0).abs() < 1e-6, "{x} {y}");
    r.cmd(r#"{"do":"undo"}"#);
    call(&mut r, "grid", r#"{"grid_line":"2","held":true}"#);
    assert!(ask(&mut r, "grid", r#"{"corner":[1000,500]}"#).unwrap_err().contains("held"));
}

/// The hand's tool on that plan, with the whole grid in sight.
fn hand() -> Rig {
    let mut r = rig();
    r.cmd(r#"{"do":"home"}"#);
    r.cmd(r#"{"do":"run","id":"grid"}"#);
    r
}

fn typed(r: &mut Rig, text: &str) {
    r.cmd(&format!(r#"{{"do":"typed","text":"{text}"}}"#));
}

#[test]
fn a_click_takes_a_line_and_a_number_or_a_click_says_where_it_goes() {
    let mut r = hand();
    r.pick(Point2::new(6000.0, 2500.0));
    r.ev(Phase::Move, r.pad.viewport().to_screen(Point2::new(8000.0, 2500.0)));
    let seen = |p: &ludwig_book::paint::Part| if let Geom::Lines { segs, .. } = &p.geom { segs.len() } else { 0 };
    let seen = r.pad.take_scene().draft.unwrap().parts.iter().map(seen).max();
    assert_eq!(seen, Some(5 + 4), "the lines, and the post that goes along");
    typed(&mut r, "500");
    assert_eq!(stands(&r, "Post"), [[6300.0, 4800.0]]);
    // To the other side, by the pointer.
    r.pick(Point2::new(6500.0, 2500.0));
    r.ev(Phase::Move, r.pad.viewport().to_screen(Point2::new(4000.0, 2500.0)));
    typed(&mut r, "1500");
    assert_eq!(stands(&r, "Post"), [[4800.0, 4800.0]]);
    r.pick(Point2::new(5000.0, 2500.0));
    r.pick(Point2::new(8000.0, 2500.0));
    let at = r.pad.book().live_grid().unwrap().def.across[1].place;
    assert!((at - 8000.0).abs() < 200.0 && stands(&r, "Post")[0][0] == at - 200.0, "{at}");
}

#[test]
fn the_hand_moves_a_line_alone_or_deletes_it_and_leaves_a_held_one() {
    let mut r = hand();
    typed(&mut r, "alone");
    r.pick(Point2::new(6000.0, 2500.0));
    r.ev(Phase::Move, r.pad.viewport().to_screen(Point2::new(8000.0, 2500.0)));
    typed(&mut r, "500");
    assert_eq!(stands(&r, "Post"), [[5800.0, 4800.0]]);
    r.pick(Point2::new(6500.0, 2500.0));
    r.cmd(r#"{"do":"delete"}"#);
    let names =
        |r: &Rig| r.pad.book().live_grid().unwrap().def.across.iter().map(|l| l.name.clone()).collect::<Vec<_>>();
    assert_eq!(names(&r), ["1", "3"]);
    call(&mut r, "grid", r#"{"grid_line":"3","held":true}"#);
    r.pick(Point2::new(12_000.0, 2500.0));
    r.pick(Point2::new(9000.0, 2500.0));
    assert_eq!(r.pad.book().live_grid().unwrap().def.across.last().unwrap().place, 12_000.0);
}
