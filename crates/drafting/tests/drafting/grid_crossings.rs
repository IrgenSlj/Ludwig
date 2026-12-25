//! A solid on every crossing of the building's grid, by one call and by one click (A3, V228).

use super::grid_leads::{ask, call, part, solid, stands};
use crate::rig::framed::{framed, sid};
use crate::rig::{Rig, path};
use ludwig_book::Point2;
use std::collections::BTreeSet;

/// Three lines across, 6000 apart, and two up, 5000 apart, with a post of 400 whose middle is at a place.
fn rig([x, y]: [f64; 2]) -> Rig {
    let mut r = framed();
    r.cmd(r#"{"do":"select","sheet":"sill"}"#);
    call(&mut r, "grid", r#"{"steps_across":"2x6000","steps_up":"5000"}"#);
    solid(&mut r, "Post", [x - 200.0, y - 200.0, x + 200.0, y + 200.0]);
    r
}

fn every(r: &Rig) -> String {
    format!(r#"{{"part":"{}","crossings":true}}"#, part(r, "Post").meta.id)
}

/// The middles of the posts, in order.
fn posts(r: &Rig) -> Vec<[i64; 2]> {
    let middle = |at: [f64; 2]| at.map(|n| (n + 200.0).round() as i64);
    let all = stands(r, "Post");
    let set: BTreeSet<[i64; 2]> = all.iter().map(|at| middle(*at)).collect();
    assert_eq!(set.len(), all.len(), "no two at one place");
    set.into_iter().collect()
}

const SIX: [[i64; 2]; 6] = [[0, 0], [0, 5000], [6000, 0], [6000, 5000], [12_000, 0], [12_000, 5000]];

#[test]
fn a_post_stands_on_every_crossing_and_the_one_there_is_stays() {
    let mut r = rig([6000.0, 5000.0]);
    let args = every(&r);
    let said = call(&mut r, "array", &args).join(" ");
    assert_eq!(posts(&r), SIX);
    assert_eq!(stands(&r, "Post")[0], [5800.0, 4800.0]);
    assert!(said.contains("6 places"), "{said}");
    assert!(ask(&mut r, "array", &args).unwrap_err().contains("every crossing"));
    // A line more, and only its crossings are filled.
    call(&mut r, "grid", r#"{"grid_line":"4","row":"across","stands":16000}"#);
    call(&mut r, "array", &args);
    assert_eq!(posts(&r)[6..], [[16_000, 0], [16_000, 5000]]);
    r.cmd(r#"{"do":"undo"}"#);
    r.cmd(r#"{"do":"undo"}"#);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(posts(&r), [[6000, 5000]]);
}

#[test]
fn a_post_drawn_beside_the_grid_goes_to_the_nearest_crossing_with_its_lines() {
    let mut r = rig([1200.0, 1300.0]);
    let args = every(&r);
    call(&mut r, "array", &args);
    assert_eq!(posts(&r), SIX);
    // Its outline is drawn where its first place is.
    let sheet = r.pad.book().sheet(&sid("sill")).unwrap();
    let item = sheet.item(&part(&r, "Post").def.outline).unwrap();
    assert_eq!(item.place.apply(path(item).curves()[0].at(0.0)), Point2::new(-200.0, -200.0));
}

#[test]
fn it_asks_for_a_grid_and_a_solid() {
    let mut r = framed();
    r.cmd(r#"{"do":"select","sheet":"sill"}"#);
    solid(&mut r, "Post", [0.0, 0.0, 400.0, 400.0]);
    let args = every(&r);
    assert!(ask(&mut r, "array", &args).unwrap_err().contains("no grid"));
    let id = part(&r, "Post").def.outline.0.clone();
    assert!(ask(&mut r, "array", &format!(r#"{{"items":["{id}"],"crossings":true}}"#)).unwrap_err().contains("part"));
    let both = args.replace('}', r#","columns":2,"rows":1,"spacing":[500,0]}"#);
    assert!(ask(&mut r, "array", &both).unwrap_err().contains("crossings"));
}

#[test]
fn by_hand_it_is_one_click() {
    let mut r = rig([1200.0, 1300.0]);
    r.cmd(r#"{"do":"home"}"#);
    r.pick(Point2::new(1000.0, 1300.0));
    r.cmd(r#"{"do":"pick","tool":"array"}"#);
    for _ in 0..4 {
        r.cmd(r#"{"do":"cycle"}"#);
    }
    r.pick(Point2::new(3000.0, 3000.0));
    assert_eq!(posts(&r), SIX);
}
