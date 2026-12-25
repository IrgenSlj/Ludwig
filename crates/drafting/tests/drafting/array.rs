//! M10.3: array by pick and by call, one row and one result.

use crate::rig::framed::{framed, sid};
use crate::rig::{Rig, path};
use ludwig_book::frame::Frame;
use ludwig_book::json;
use ludwig_drafting::ENTRIES;
use ludwig_sketchbook::gesture::Phase;
use ludwig_sketchbook::tool::catalogue::Catalogue;
use ludwig_sketchbook::{Point2, Point3};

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

/// The frame's figure with a leaf 90 deep on it, and the leaf's id.
fn leaf() -> (Rig, String) {
    let mut r = framed();
    r.cmd(r#"{"do":"sheet_state","sheet":"sill","hidden":true}"#);
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    let args = json::parse(r#"{"outline":"outline","depth":90,"holes":[],"name":"Leaf"}"#).unwrap();
    let proposal = r.pad.call("extrude", &args, vec![]).unwrap();
    let (base, id) = (proposal.base, proposal.id.clone());
    r.pad.commit_proposal(base, &id).unwrap();
    let part = r.pad.book().parts.last().unwrap().meta.id.clone();
    (r, part)
}

/// Where the leaf's corner and a point along its foot stand, in each of its places.
fn stands(r: &Rig) -> Vec<[Point3; 2]> {
    let places = &r.pad.book().parts.last().unwrap().def.places;
    let at = |f: &Frame| [Point2::new(0.0, 0.0), Point2::new(1200.0, 0.0)].map(|p| f.to_world(p).unwrap());
    places.iter().map(|p| at(&p.frame)).collect()
}

#[test]
fn a_solid_stands_again_in_a_grid_by_hand_and_by_call_and_no_line_is_copied() {
    let ((mut typed, id), (mut hand, _)) = (leaf(), leaf());
    let lines = |r: &Rig| r.pad.book().sheet(&sid("frame")).unwrap().live().count();
    let before = lines(&typed);
    call(&mut typed, &format!(r#"{{"part":"{id}","columns":3,"rows":2,"spacing":[1500,2000]}}"#));
    let made = stands(&typed);
    assert_eq!(made.len(), 6);
    assert_eq!(made[0][0], Point3::new(0.0, 0.0, 0.0), "the first stays the first");
    assert_eq!(made[5], [Point3::new(3000.0, 2000.0, 0.0), Point3::new(4200.0, 2000.0, 0.0)]);
    assert_eq!(lines(&typed), before);

    hand.pick(Point2::new(600.0, 0.0));
    hand.cmd(r#"{"do":"pick","tool":"array"}"#);
    for _ in 0..2 {
        hand.cmd(r#"{"do":"cycle"}"#);
    }
    hand.pick(Point2::new(3000.0, 3000.0));
    hand.pick(Point2::new(4500.0, 5000.0));
    assert_eq!((stands(&hand), lines(&hand)), (made, before));
    hand.cmd(r#"{"do":"undo"}"#);
    assert_eq!(stands(&hand).len(), 1);
}

#[test]
fn every_place_of_a_solid_turns_about_the_centre_that_was_given() {
    let (mut r, id) = leaf();
    call(&mut r, &format!(r#"{{"part":"{id}","columns":2,"rows":1,"spacing":[2000,0]}}"#));
    call(&mut r, &format!(r#"{{"part":"{id}","base":[0,0],"count":2,"degrees":90}}"#));
    let want = [
        [(0.0, 0.0), (1200.0, 0.0)],
        [(2000.0, 0.0), (3200.0, 0.0)],
        [(0.0, 0.0), (0.0, 1200.0)],
        [(0.0, 2000.0), (0.0, 3200.0)],
    ];
    let made = stands(&r);
    assert_eq!(made.len(), 4);
    for (got, want) in made.iter().flatten().zip(want.iter().flatten()) {
        assert!(got.distance(Point3::new(want.0, want.1, 0.0)) < 1e-9, "{got:?} {want:?}");
    }
}

/// How high each place of the leaf stands, and how far round it has turned, in degrees from 0 to 360.
fn climbs(r: &Rig) -> Vec<[f64; 2]> {
    let turn = |[a, b]: [Point3; 2]| (b.y - a.y).atan2(b.x - a.x).to_degrees().rem_euclid(360.0);
    stands(r).into_iter().map(|at| [at[0].z, turn(at)].map(|n| (n * 1e6).round() / 1e6)).collect()
}

#[test]
fn the_treads_of_a_spiral_stair_are_one_part_in_many_places() {
    let ((mut typed, id), (mut hand, _)) = (leaf(), leaf());
    call(&mut typed, &format!(r#"{{"part":"{id}","base":[0,0],"count":16,"rise":175}}"#));
    let want: Vec<[f64; 2]> = (0..16).map(|k| [175.0 * f64::from(k), 22.5 * f64::from(k)]).collect();
    assert_eq!(climbs(&typed), want, "a full turn is shared evenly, as without a rise");
    assert_eq!(typed.pad.book().parts.len(), 1);

    hand.pick(Point2::new(600.0, 0.0));
    hand.cmd(r#"{"do":"pick","tool":"array"}"#);
    for _ in 0..3 {
        hand.cmd(r#"{"do":"cycle"}"#);
    }
    hand.cmd(r#"{"do":"text","text":"[16,360,175]"}"#);
    hand.pick(Point2::new(0.0, 0.0));
    assert_eq!(climbs(&hand), want);
    hand.cmd(r#"{"do":"undo"}"#);
    assert_eq!(stands(&hand).len(), 1);
}

#[test]
fn a_rise_goes_on_past_a_full_turn_along_a_row_and_straight_up() {
    for (more, want) in [
        // Two turns shared by eight; a turn and a half that ends there; a row; a floor above the other, going down.
        (r#""base":[0,0],"count":8,"degrees":720,"rise":300"#, [2100.0, 270.0]),
        (r#""base":[0,0],"count":7,"degrees":540,"rise":300"#, [1800.0, 180.0]),
        (r#""columns":1,"rows":12,"spacing":[0,280],"rise":170"#, [1870.0, 0.0]),
        (r#""columns":5,"rows":1,"spacing":[0,0],"rise":-3000"#, [-12_000.0, 0.0]),
    ] {
        let (mut r, id) = leaf();
        call(&mut r, &format!(r#"{{"part":"{id}",{more}}}"#));
        assert_eq!(climbs(&r).last(), Some(&want), "{more}");
    }
    let (mut r, id) = leaf();
    for (args, why) in [
        (format!(r#"{{"part":"{id}","columns":3,"rows":2,"spacing":[2000,2000],"rise":100}}"#), "one row"),
        (format!(r#"{{"part":"{id}","columns":3,"rows":1,"spacing":[0,0],"rise":0}}"#), "lie on each other"),
        (format!(r#"{{"part":"{id}","base":[0,0],"count":8,"degrees":720}}"#), "at most 360"),
        (format!(r#"{{"part":"{id}","base":[0,0],"count":8,"rise":9000000}}"#), "leaves model space"),
        (r#"{"items":["outline"],"base":[0,0],"count":8,"rise":100}"#.into(), "`rise` goes with `part`"),
    ] {
        let said = refused(&mut r, &args);
        assert!(said.contains(why), "{args}: {said}");
    }
}

#[test]
fn a_paved_floor_is_one_call_and_its_record_counts_the_stones() {
    let (mut r, id) = leaf();
    let args = |more: &str| json::parse(&format!(r#"{{"part":"{id}",{more}}}"#)).unwrap();
    let p = r.pad.call("array", &args(r#""columns":28,"rows":14,"spacing":[1500,2000]"#), vec![]).unwrap();
    let (record, said) = (json::to_string(p), p.summary("Array", "Frame"));
    assert!(record.contains(r#""place_count":392"#) && !record.contains(r#""places":[{"#), "{record}");
    assert!(record.len() < 2_000, "{} bytes", record.len());
    assert!(said.contains("stands Leaf in 392 places"), "{said}");
    let few =
        json::to_string(r.pad.call("array", &args(r#""columns":4,"rows":2,"spacing":[1500,2000]"#), vec![]).unwrap());
    assert!(few.contains(r#""places":[{"#) && !few.contains("place_count"), "eight are still named: {few}");
    for (more, why) in [
        (r#""items":["outline"],"columns":2,"rows":1,"spacing":[1500,0]"#, "`part` for a solid"),
        (r#""columns":101,"rows":100,"spacing":[1500,2000]"#, "10,000"),
    ] {
        assert!(r.pad.call("array", &args(more), vec![]).unwrap_err().to_string().contains(why), "{why}");
    }
    r.cmd(r#"{"do":"select","sheet":"sill"}"#);
    let away = r.pad.call("array", &args(r#""columns":2,"rows":1,"spacing":[1500,0]"#), vec![]);
    assert!(away.unwrap_err().to_string().contains("on its own figure"));
}
