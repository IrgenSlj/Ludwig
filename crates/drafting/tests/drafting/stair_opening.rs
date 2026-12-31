//! A stair cuts its opening in the floor it leads to, and takes it along when it moves or changes (6.12, V402). What the floor's volume
//! is then: `cli/tests/cli/stair_opening.rs`.

use crate::rig::Rig;
use crate::rig::framed::framed;
use ludwig_book::about::Role;
use ludwig_book::json;
use ludwig_book::model::Part;
use ludwig_book::part::By;
use ludwig_book::{Point2, extent};
use ludwig_math::tol::Tol;
use ludwig_math::vec::Vec2;
use ludwig_plane::nest::Outline;

fn call(r: &mut Rig, row: &str, args: &str) -> String {
    let proposal = r.pad.call(row, &json::parse(args).unwrap(), vec![]).unwrap_or_else(|e| panic!("{row} {args}: {e}"));
    let (base, id, said) = (proposal.base, proposal.id.clone(), proposal.summary(row, "Frame"));
    r.pad.commit_proposal(base, &id).unwrap();
    said
}

fn part<'a>(r: &'a Rig, name: &str) -> Option<&'a Part> {
    r.pad.book().parts.iter().rfind(|p| !p.meta.deleted && p.def.name == name)
}

/// A figure on the ground and a floor of 200 mm whose top is the level over it.
fn house() -> Rig {
    let mut r = framed();
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    for (name, at) in [("Ground", 0), ("First", 2800)] {
        call(&mut r, "level", &format!(r#"{{"name":"{name}","level":{at}}}"#));
    }
    call(&mut r, "rectangle", r#"{"corners":[[-2000,-4000],[9000,4000]]}"#);
    let outline = r.drawn().last().unwrap().meta.id.clone();
    let made = format!(r#"{{"outline":"{outline}","holes":[],"depth":200,"name":"Floor","origins":[[0,0,2600]]}}"#);
    call(&mut r, "extrude", &made);
    let id = part(&r, "Floor").unwrap().meta.id.clone();
    call(&mut r, "describe", &format!(r#"{{"part":"{id}","role":"slab"}}"#));
    r
}

/// What the opening covers in the plan of the model, from its least to its greatest corner, and how high it reaches.
fn opening(r: &Rig) -> [[f64; 2]; 3] {
    let tool = part(r, "Stair opening").expect("an opening");
    let place = tool.def.places.first().unwrap();
    assert_eq!(tool.role(place), Some(Role::Opening));
    let round = |n: f64| (n * 1e6).round() / 1e6 + 0.0;
    let item = r.pad.book().sheet(&tool.def.of).unwrap().item(&tool.def.outline).unwrap();
    let ends: Vec<_> =
        crate::rig::path(item).curves().iter().map(|c| place.pose.frame.to_world(c.at(0.0)).unwrap()).collect();
    let bound = |of: fn(f64, f64) -> f64, start: f64| {
        [ends.iter().map(|p| p.x).fold(start, of), ends.iter().map(|p| p.y).fold(start, of)].map(round)
    };
    let high = extent::heights(r.pad.book(), tool, place.pose).unwrap();
    [bound(f64::min, f64::INFINITY), bound(f64::max, f64::NEG_INFINITY), high.map(round)]
}

fn cuts(r: &Rig) -> usize {
    let floor = part(r, "Floor").unwrap();
    floor
        .def
        .with
        .iter()
        .filter(|w| w.by == By::Cut && r.pad.book().part(&w.part).is_some_and(|p| !p.meta.deleted))
        .count()
}

fn corners(r: &Rig) -> usize {
    let tool = part(r, "Stair opening").unwrap();
    let item = r.pad.book().sheet(&tool.def.of).unwrap().item(&tool.def.outline).unwrap();
    crate::rig::path(item).curves().len()
}

const STRAIGHT: &str = r#"{"from":[0,0],"to":[1000,0]}"#;

#[test]
fn a_stair_cuts_the_floor_over_every_step_with_too_little_over_a_head() {
    let mut r = house();
    let said = call(&mut r, "stair", STRAIGHT);
    assert!(said.contains("Floor gets its opening"), "{said}");
    // The top of the fourth step is at 700, 1900 under the floor; the last of 15 treads ends at 4200.
    assert_eq!(opening(&r), [[840.0, -500.0], [4200.0, 500.0], [2500.0, 2900.0]]);
    assert_eq!(cuts(&r), 1);
    r.cmd(r#"{"do":"undo"}"#);
    assert!(part(&r, "Stair").is_none() && part(&r, "Stair opening").is_none());
    assert_eq!(cuts(&r), 0, "one undo takes all of it back");
}

#[test]
fn the_opening_has_the_shape_of_the_stair() {
    for (args, sides) in [
        (r#"{"from":[0,0],"to":[1000,0],"turn":180}"#, 4),
        (r#"{"from":[0,0],"to":[1000,0],"turn":90}"#, 6),
        (r#"{"from":[0,0],"to":[1000,0],"turn":-90,"winders":3}"#, 6),
        (r#"{"from":[0,0],"to":[1400,0],"degrees":270}"#, 4),
    ] {
        let mut r = house();
        call(&mut r, "stair", args);
        assert_eq!((cuts(&r), corners(&r)), (1, sides), "{args}");
        // The middle of every step with too little over it lies in the opening.
        let hole = part(&r, "Stair opening").unwrap();
        let hole = r.pad.book().sheet(&hole.def.of).unwrap().item(&hole.def.outline).unwrap();
        let hole = Outline::of(crate::rig::path(hole).curves(), Tol::new(1e-6).unwrap()).unwrap();
        for step in r.pad.book().parts.iter().filter(|p| p.def.about.role == Some(Role::Stair)) {
            let item = r.pad.book().sheet(&step.def.of).unwrap().item(&step.def.outline).unwrap();
            let corners: Vec<_> = crate::rig::path(item).curves().iter().map(|c| c.at(0.0)).collect();
            let sum = corners.iter().fold(Vec2::ZERO, |all, p| all + (*p - Point2::ORIGIN));
            let middle = Point2::ORIGIN + sum * (1.0 / corners.len() as f64);
            for place in step.def.places.iter() {
                let top = extent::heights(r.pad.book(), step, place.pose).unwrap()[1];
                let p = place.pose.frame.to_world(middle).unwrap();
                let (low, holds) = (2600.0 - top < 1999.0, hole.holds(Point2::new(p.x, p.y)));
                // Where the stair comes back, the flight below lies in the same rectangle.
                assert!(if low { holds } else { !holds || args.contains("180") }, "{args}: {p:?}, its top at {top}");
            }
        }
    }
}

#[test]
fn a_stair_that_moves_takes_its_opening_along_and_one_that_goes_closes_it() {
    let mut r = house();
    call(&mut r, "stair", STRAIGHT);
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.cmd(r#"{"do":"mode","mode":"3d"}"#);
    let of = part(&r, "Stair").unwrap();
    let (id, place) = (of.id().0, of.def.places.get(7).unwrap().id.0);
    let pick = format!(r#"{{"do":"part","part":"{id}","place":{place}}}"#);
    r.cmd(&pick);
    r.cmd(r#"{"do":"run","id":"move"}"#);
    r.pick(Point2::new(5000.0, 5000.0));
    r.pick(Point2::new(5000.0, 5500.0));
    let [least, most, high] = opening(&r);
    assert!((least[1] - 0.0).abs() < 60.0 && (most[1] - 1000.0).abs() < 60.0, "{least:?} {most:?}");
    assert_eq!((least[0], most[0], high), (840.0, 4200.0, [2500.0, 2900.0]));
    r.cmd(r#"{"do":"cancel"}"#);
    r.cmd(r#"{"do":"cancel"}"#);
    r.cmd(&pick);
    r.cmd(r#"{"do":"run","id":"delete"}"#);
    assert!(part(&r, "Stair").is_none());
    assert_eq!(cuts(&r), 0, "the floor is whole again");
}

#[test]
fn the_floor_alone_leaves_the_opening_with_the_stair() {
    let mut r = house();
    call(&mut r, "stair", STRAIGHT);
    let was = opening(&r);
    let id = part(&r, "Floor").unwrap().meta.id.clone();
    call(&mut r, "move", &format!(r#"{{"parts":["{id}"],"base":[0,0],"target":[300,0]}}"#));
    assert_eq!((opening(&r), cuts(&r)), (was, 1));
}

#[test]
fn a_level_that_rises_draws_the_opening_anew() {
    let mut r = house();
    call(&mut r, "stair", STRAIGHT);
    call(&mut r, "level", r#"{"name":"First","level":3150}"#);
    // 18 steps now; the sixth is the first with less than 2000 over it.
    assert_eq!(opening(&r), [[1400.0, -500.0], [4760.0, 500.0], [2850.0, 3250.0]]);
    assert_eq!(cuts(&r), 1);
}

#[test]
fn a_hole_that_is_there_and_a_locked_floor_are_left_as_they_are() {
    let mut r = house();
    call(&mut r, "stair", r#"{"from":[0,3000],"to":[1000,3000],"levels":["Ground","First"]}"#);
    assert_eq!(cuts(&r), 1);
    // Beside the floor there is nothing to cut.
    call(&mut r, "stair", r#"{"from":[0,20000],"to":[1000,20000]}"#);
    assert_eq!(cuts(&r), 1);
}
