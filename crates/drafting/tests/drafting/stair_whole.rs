//! V398: a stair is picked in 3D as one thing, though its steps are one part in many places: a click takes the whole flight, with the
//! landing between two of them. One more click on it takes the step alone.

use crate::rig::Rig;
use crate::rig::framed::framed;
use ludwig_book::hit::Shape;
use ludwig_book::json;
use ludwig_book::model::Part;
use ludwig_book::{Point2, Point3};

fn call(r: &mut Rig, row: &str, args: &str) {
    let proposal = r.pad.call(row, &json::parse(args).unwrap(), vec![]).unwrap_or_else(|e| panic!("{args}: {e}"));
    let (base, id) = (proposal.base, proposal.id.clone());
    r.pad.commit_proposal(base, &id).unwrap();
}

fn stand(args: &str) -> Rig {
    let mut r = framed();
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    call(&mut r, "stair", args);
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.cmd(r#"{"do":"mode","mode":"3d"}"#);
    r
}

fn stairs(r: &Rig) -> Vec<&Part> {
    r.pad.book().parts.iter().filter(|p| !p.meta.deleted && p.def.name.starts_with("Stair")).collect()
}

/// Where the middle of each step stands, the parts one after another.
fn stands(r: &Rig) -> Vec<Point3> {
    let mut all = Vec::new();
    for part in stairs(r) {
        let round = r.pad.book().sheet(&part.def.of).unwrap().item(&part.def.outline).unwrap();
        let round = Shape::of(r.pad.book(), round).bounds().unwrap();
        let middle = round.min + (round.max - round.min) * 0.5;
        all.extend(part.def.places.iter().map(|p| p.frame.to_world(middle).unwrap()));
    }
    all
}

fn pick(r: &mut Rig, part: usize, nth: usize, more: bool) {
    let of = stairs(r)[part];
    let (id, place) = (of.id().0, of.def.places.iter().nth(nth).unwrap().id.0);
    r.cmd(&format!(r#"{{"do":"part","part":"{id}","place":{place},"more":{more}}}"#));
}

fn run(r: &mut Rig, id: &str) {
    r.cmd(&format!(r#"{{"do":"run","id":"{id}"}}"#));
}

fn up(r: &mut Rig) {
    r.pick(Point2::new(5000.0, 5000.0));
    r.pick(Point2::new(5000.0, 5500.0));
}

/// How many steps went from where they were.
fn went(was: &[Point3], now: &[Point3]) -> usize {
    was.iter().zip(now).filter(|(a, b)| (**a - **b).length() > 1.0).count()
}

const STRAIGHT: &str = r#"{"from":[5000,0],"to":[6000,0],"storey":2800}"#;

#[test]
fn a_click_on_a_step_takes_the_whole_stair_before_the_command_and_in_it() {
    for first in [true, false] {
        let mut r = stand(STRAIGHT);
        let was = stands(&r);
        assert!(was.len() > 10);
        if first {
            pick(&mut r, 0, 7, false);
            run(&mut r, "move");
        } else {
            run(&mut r, "move");
            pick(&mut r, 0, 7, false);
            r.cmd(r#"{"do":"finish"}"#);
        }
        up(&mut r);
        assert_eq!(went(&was, &stands(&r)), was.len(), "picked first: {first}");
    }
}

#[test]
fn a_second_click_at_rest_takes_the_step_alone() {
    let mut r = stand(STRAIGHT);
    let was = stands(&r);
    pick(&mut r, 0, 7, false);
    pick(&mut r, 0, 7, false);
    run(&mut r, "move");
    up(&mut r);
    assert_eq!(went(&was, &stands(&r)), 1);
}

#[test]
fn a_copy_of_a_stair_is_a_stair_beside_it() {
    let mut r = stand(STRAIGHT);
    let was = stands(&r);
    pick(&mut r, 0, 3, false);
    run(&mut r, "copy");
    up(&mut r);
    r.cmd(r#"{"do":"cancel"}"#);
    r.cmd(r#"{"do":"cancel"}"#);
    let both = stands(&r);
    assert_eq!(both.len(), 2 * was.len());
    pick(&mut r, 0, was.len() + 2, false);
    run(&mut r, "delete");
    assert_eq!(stands(&r), was, "the copy went, the first stays");
}

#[test]
fn a_landing_goes_with_its_flights() {
    let mut r = stand(r#"{"from":[5000,0],"to":[6000,0],"storey":2800,"turn":180}"#);
    assert_eq!(stairs(&r).len(), 2);
    let was = stands(&r);
    for (part, nth) in [(0, 2), (1, 0)] {
        pick(&mut r, part, nth, false);
        run(&mut r, "move");
        let before = stands(&r);
        up(&mut r);
        assert_eq!(went(&before, &stands(&r)), was.len());
        r.cmd(r#"{"do":"cancel"}"#);
    }
}

#[test]
fn in_a_command_one_more_click_lets_the_stair_go() {
    let mut r = stand(STRAIGHT);
    call(&mut r, "box", r#"{"corners":[[0,9000],[500,9500]],"height":500}"#);
    let was = stands(&r);
    let chest = r.pad.book().parts.last().unwrap().id().0;
    run(&mut r, "move");
    pick(&mut r, 0, 7, false);
    r.cmd(&format!(r#"{{"do":"part","part":"{chest}","place":0}}"#));
    pick(&mut r, 0, 2, false);
    r.cmd(r#"{"do":"finish"}"#);
    up(&mut r);
    assert_eq!(went(&was, &stands(&r)), 0);
}
