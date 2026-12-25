//! Floors in the grid (LC3, V236): a level that moves takes along what stands on it, as a line of the grid does.

use crate::grid_leads::{ask, call, part, stands};
use crate::rig::Rig;
use crate::rig::framed::framed;
use ludwig_book::extent::heights;

/// Foot and top of a solid at each of its places.
fn spans(r: &Rig, name: &str) -> Vec<[f64; 2]> {
    let part = part(r, name);
    part.def.places.iter().map(|p| heights(r.pad.book(), part, &p.frame).unwrap()).collect()
}

/// A solid from one height to another over a rectangle of the plan, as what it is said to be.
fn stand(r: &mut Rig, name: &str, role: Option<&str>, [x, y, to_x, to_y]: [f64; 4], [foot, top]: [f64; 2]) {
    call(r, "rectangle", &format!(r#"{{"corners":[[{x},{y}],[{to_x},{to_y}]]}}"#));
    let outline = r.drawn().last().unwrap().meta.id.clone();
    let deep = top - foot;
    let made =
        format!(r#"{{"outline":"{outline}","holes":[],"depth":{deep},"name":"{name}","origins":[[0,0,{foot}]]}}"#);
    call(r, "extrude", &made);
    let id = part(r, name).meta.id.clone();
    if let Some(role) = role {
        call(r, "describe", &format!(r#"{{"part":"{id}","role":"{role}"}}"#));
    }
    assert_eq!(spans(r, name), [[foot, top]], "{name}");
}

/// Two floors of a small house: a wall and a post on each, a slab between them, a beam under it, a roof, and a box without a role.
fn house() -> Rig {
    let mut r = framed();
    r.cmd(r#"{"do":"select","sheet":"sill"}"#);
    for (name, at) in [("Ground", 0), ("First", 2800), ("Eaves", 5600)] {
        call(&mut r, "level", &format!(r#"{{"name":"{name}","level":{at}}}"#));
    }
    stand(&mut r, "Wall 0", Some("wall"), [0.0, 0.0, 6000.0, 200.0], [0.0, 2600.0]);
    stand(&mut r, "Post 0", Some("column"), [0.0, 4800.0, 200.0, 5000.0], [0.0, 2400.0]);
    stand(&mut r, "Beam", Some("beam"), [0.0, 4800.0, 6000.0, 5000.0], [2400.0, 2600.0]);
    stand(&mut r, "Slab", Some("slab"), [0.0, 0.0, 6000.0, 5000.0], [2600.0, 2800.0]);
    stand(&mut r, "Wall 1", Some("wall"), [0.0, 0.0, 6000.0, 200.0], [2800.0, 5600.0]);
    stand(&mut r, "Window", Some("window"), [1000.0, 0.0, 2000.0, 200.0], [3700.0, 5000.0]);
    stand(&mut r, "Roof", Some("roof"), [-500.0, -500.0, 6500.0, 5500.0], [5400.0, 7000.0]);
    stand(&mut r, "Box", None, [3000.0, 3000.0, 3500.0, 3500.0], [2800.0, 3300.0]);
    r
}

#[test]
fn a_level_that_rises_takes_its_walls_posts_and_slab_and_leaves_what_has_no_role() {
    let mut r = house();
    let said = call(&mut r, "level", r#"{"name":"First","level":3100}"#).join(" ");
    let now = |name: &str| spans(&r, name)[0];
    assert_eq!((now("Slab"), now("Beam")), ([2900.0, 3100.0], [2700.0, 2900.0]));
    assert_eq!((now("Wall 0"), now("Wall 1")), ([0.0, 2900.0], [3100.0, 5600.0]), "one grows, one shrinks");
    assert_eq!((now("Window"), now("Roof"), now("Box")), ([4000.0, 5300.0], [5400.0, 7000.0], [2800.0, 3300.0]));
    assert!(said.contains("Slab") && said.contains("nothing binds it") && said.contains("Box"), "{said}");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!((spans(&r, "Slab"), spans(&r, "Wall 0")), (vec![[2600.0, 2800.0]], vec![[0.0, 2600.0]]));
    assert_eq!(r.pad.book().level_named("First", None).unwrap().def.height, 2800.0);
}

#[test]
fn a_higher_floor_takes_all_over_it_along() {
    let mut r = house();
    call(&mut r, "level", r#"{"name":"Ground","storey":3100}"#);
    let heights: Vec<f64> = r.pad.book().live_levels().map(|l| l.def.height).collect();
    assert_eq!(heights, [0.0, 3100.0, 5900.0]);
    let now = |name: &str| spans(&r, name)[0];
    assert_eq!((now("Wall 0"), now("Wall 1"), now("Roof")), ([0.0, 2900.0], [3100.0, 5900.0], [5700.0, 7300.0]));
    // By as much as the floor was high: no two levels lie at one height on the way.
    call(&mut r, "level", r#"{"name":"Ground","storey":5900}"#);
    call(&mut r, "level", r#"{"name":"Ground","storey":3100}"#);
    assert_eq!(spans(&r, "Roof"), [[5700.0, 7300.0]]);
}

#[test]
fn one_thing_let_loose_stays_and_the_level_goes_alone_when_asked() {
    let mut r = house();
    let id = part(&r, "Wall 1").meta.id.clone();
    call(&mut r, "describe", &format!(r#"{{"part":"{id}","loose":true}}"#));
    call(&mut r, "level", r#"{"name":"First","level":3100}"#);
    assert_eq!((spans(&r, "Wall 1"), spans(&r, "Slab")), (vec![[2800.0, 5600.0]], vec![[2900.0, 3100.0]]));
    call(&mut r, "level", r#"{"name":"First","level":2800,"alone":true}"#);
    assert_eq!(spans(&r, "Slab"), [[2900.0, 3100.0]]);
}

#[test]
fn a_level_does_not_pass_another_and_no_wall_is_left_without_height() {
    let mut r = house();
    let why = ask(&mut r, "level", r#"{"name":"First","level":6000}"#).unwrap_err();
    assert!(why.contains("First would no longer lie under Eaves"), "{why}");
    let why = ask(&mut r, "level", r#"{"name":"First","level":150}"#).unwrap_err();
    assert!(why.contains("no height left"), "{why}");
}

#[test]
fn what_cuts_a_wall_right_through_does_so_when_it_has_grown_and_a_window_keeps_its_size() {
    let mut r = house();
    stand(&mut r, "Slot", None, [4000.0, 0.0, 4500.0, 200.0], [0.0, 3000.0]);
    stand(&mut r, "Hole", None, [1000.0, 0.0, 2000.0, 200.0], [900.0, 2100.0]);
    let id = |name: &str| part(&r, name).meta.id.clone();
    let (wall, slot, hole) = (id("Wall 0"), id("Slot"), id("Hole"));
    call(&mut r, "subtract", &format!(r#"{{"part":"{wall}","with":["{slot}","{hole}"]}}"#));
    call(&mut r, "level", r#"{"name":"First","level":3100}"#);
    assert_eq!(spans(&r, "Wall 0"), [[0.0, 2900.0]]);
    assert_eq!((spans(&r, "Slot"), spans(&r, "Hole")), (vec![[0.0, 3300.0]], vec![[900.0, 2100.0]]));
}

#[test]
fn a_line_of_the_grid_too_takes_what_has_a_role_and_leaves_the_rest() {
    let mut r = house();
    call(&mut r, "grid", r#"{"steps_across":"6000","steps_up":"4900"}"#);
    stand(&mut r, "Bare", None, [5900.0, 4800.0, 6100.0, 5000.0], [0.0, 2600.0]);
    stand(&mut r, "Post", Some("column"), [5900.0, 4800.0, 6100.0, 5000.0], [0.0, 2600.0]);
    call(&mut r, "grid", r#"{"grid_line":"2","stands":6500}"#);
    assert_eq!((stands(&r, "Post"), stands(&r, "Bare")), (vec![[6400.0, 4800.0]], vec![[5900.0, 4800.0]]));
    call(&mut r, "grid", r#"{"binds":"none"}"#);
    call(&mut r, "grid", r#"{"grid_line":"2","stands":6000}"#);
    assert_eq!(stands(&r, "Post"), [[6400.0, 4800.0]]);
}
