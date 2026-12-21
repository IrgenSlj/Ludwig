//! M10.3: array by pick and by call, one row and one result.

use crate::rig::{Rig, path};
use ludwig_drafting::ENTRIES;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::gesture::Phase;
use ludwig_sketchbook::json;
use ludwig_sketchbook::tool::catalogue::Catalogue;

/// The rig with its wall selected, for the hand.
fn rig() -> Rig {
    let mut r = Rig::new(Catalogue::with(&ENTRIES));
    let wall = r.at(-130.0, 0.0);
    r.pick(wall);
    assert_eq!(r.pad.chrome().status.selected, 1);
    r
}

fn call(r: &mut Rig, args: &str) {
    let proposal = r.pad.call("array", &json::parse(args).unwrap(), vec![]).unwrap();
    let (base, id) = (proposal.base, proposal.id.clone());
    r.pad.commit_proposal(base, &id).unwrap();
}

fn refused(r: &mut Rig, args: &str) -> String {
    let before = r.pad.book().to_json();
    let why = r.pad.call("array", &json::parse(args).unwrap(), vec![]).unwrap_err().to_string();
    assert_eq!(r.pad.book().to_json(), before);
    why
}

/// Where every copy starts, the rig's own three items aside.
fn starts(r: &Rig) -> Vec<Point2> {
    r.drawn().iter().map(|i| path(i).start()).collect()
}

/// Points at a place, and says how many parts the preview shows.
fn hover(r: &mut Rig, at: Point2) -> usize {
    r.ev(Phase::Move, r.pad.viewport().to_screen(at));
    r.pad.take_scene().draft.map_or(0, |d| d.parts.len())
}

#[test]
fn rows_and_columns_by_hand_and_by_call_are_the_same_copies_and_one_undo() {
    let (mut typed, mut hand) = (rig(), rig());
    // From the wall's start to the beam's end is one cell.
    let (o, next) = (typed.at(-200.0, 0.0), typed.at(-50.0, 150.0));
    let cell = next - o;
    call(&mut typed, &format!(r#"{{"items":["wall"],"columns":4,"rows":2,"spacing":[{:?},{:?}]}}"#, cell.x, cell.y));
    let made = starts(&typed);
    let want = [(1.0, 0.0), (2.0, 0.0), (3.0, 0.0), (0.0, 1.0), (1.0, 1.0), (2.0, 1.0), (3.0, 1.0)];
    assert_eq!(made, want.map(|(c, r)| Point2::new(o.x + cell.x * c, o.y + cell.y * r)));

    hand.cmd(r#"{"do":"pick","tool":"array"}"#);
    hand.cmd(r#"{"do":"text","text":"[4,2]"}"#);
    hand.pick(o);
    assert!(hand.drawn().is_empty(), "the first pick is the base point");
    assert!(hover(&mut hand, next) >= 7, "every copy shows");
    hand.pick(next);
    assert_eq!(starts(&hand), made);
    hand.cmd(r#"{"do":"undo"}"#);
    assert!(hand.drawn().is_empty(), "one undo takes them all back");
}

#[test]
fn round_a_centre_by_hand_and_by_call_are_the_same_copies() {
    let (mut typed, mut hand) = (rig(), rig());
    let c = typed.at(-50.0, 150.0);
    call(&mut typed, r#"{"items":["wall"],"base":{"on":"end","curve":{"item":"beam"},"t":1},"count":4}"#);
    let (made, o) = (starts(&typed), typed.at(-200.0, 0.0) - c);
    let turned = |x: f64, y: f64| Point2::new(c.x + x, c.y + y);
    assert_eq!(made, [turned(-o.y, o.x), turned(-o.x, -o.y), turned(o.y, -o.x)], "quarter turns are exact");

    hand.cmd(r#"{"do":"pick","tool":"array"}"#);
    hand.cmd(r#"{"do":"cycle"}"#);
    hand.cmd(r#"{"do":"text","text":"[4,360]"}"#);
    assert!(hover(&mut hand, c) >= 3);
    hand.pick(c);
    assert_eq!(starts(&hand), made);
}

#[test]
fn a_batch_goes_together_and_a_part_turn_ends_at_its_angle() {
    let mut r = rig();
    call(&mut r, r#"{"items":["wall","arc"],"base":[0,0],"count":3,"degrees":-90}"#);
    let made = starts(&r);
    assert_eq!(made.len(), 4);
    let o = r.at(-200.0, 0.0);
    assert_eq!(made[2], Point2::new(o.y, -o.x), "the last copy of the wall stands a quarter turn clockwise");
}

#[test]
fn what_makes_no_array_is_refused_and_changes_nothing() {
    let mut r = rig();
    for (args, why) in [
        (r#"{"items":["wall"],"columns":1,"rows":1,"spacing":[10,10]}"#, "two places or more"),
        (r#"{"items":["wall"],"columns":2,"rows":2,"spacing":[10,0]}"#, "lie on each other"),
        (r#"{"items":["wall"],"columns":101,"rows":100,"spacing":[1,1]}"#, "at most 10,000"),
        (r#"{"items":["wall","beam"],"columns":80,"rows":80,"spacing":[1,1]}"#, "at most 10,000"),
        (r#"{"items":["wall"],"base":[0,0],"count":3,"degrees":400}"#, "at most 360"),
        (r#"{"items":["wall"],"columns":3,"rows":1,"spacing":[9000000,0]}"#, "leaves model space"),
        (r#"{"items":["gone"],"columns":3,"rows":1,"spacing":[9,0]}"#, "not on the sheet"),
        (r#"{"items":["wall"],"columns":3,"rows":1,"spacing":[9,0],"count":3}"#, "or base and count"),
        (r#"{"items":["wall"]}"#, "or base and count"),
        (r#"{"items":["wall"],"columns":2.5,"rows":1,"spacing":[9,0]}"#, "columns"),
        (r#"{"items":["wall"],"base":{"item":"gone"},"count":3}"#, "base"),
    ] {
        let said = refused(&mut r, args);
        assert!(said.contains(why), "{args}: {said}");
    }
    // By hand: rows with no spacing up or down, then numbers that are none.
    r.cmd(r#"{"do":"pick","tool":"array"}"#);
    let (start, level, up) = (r.at(-200.0, 0.0), r.at(100.0, 0.0), r.at(-50.0, 150.0));
    r.pick(start);
    r.pick(level);
    r.cmd(r#"{"do":"text","text":"[3,"}"#);
    r.pick(up);
    assert!(r.drawn().is_empty());
    r.cmd(r#"{"do":"text","text":"[2,2]"}"#);
    r.pick(up);
    assert_eq!(r.drawn().len(), 3, "a refused pick keeps the base point");
}
