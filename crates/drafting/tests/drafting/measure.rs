//! Measure: the same number by hand, by call and from the formula (V336). A solid's volume needs an engine: `cli/tests/cli/measured.rs`.

use crate::rig::Rig;
use crate::rig::framed::framed;
use crate::rig::p;
use ludwig_book::json;
use ludwig_sketchbook::pad::{PadError, ProposalRefusal, Request};
use ludwig_sketchbook::tool::catalogue::Quantity;

fn read(r: &mut Rig, args: &str) -> Result<Vec<(&'static str, Quantity)>, String> {
    let read = r.pad.measure("measure", &json::parse(args).unwrap()).map_err(|e| e.to_string())?;
    Ok(read.into_iter().map(|m| (m.name, m.value)).collect())
}

fn run(r: &mut Rig, row: &str, args: &str) {
    let ask = Request { id: row.into(), args: json::parse(args).unwrap(), checks: vec![], layer: None };
    r.pad.propose(ask).unwrap();
    let id = r.pad.proposal().unwrap().id.clone();
    r.pad.commit_proposal(r.pad.revision(), &id).unwrap();
}

fn wants(r: &Rig) -> String {
    r.pad.chrome().talk.wants.into_owned()
}

fn notice(r: &Rig) -> String {
    r.pad.chrome().notice.map(|n| n.text).unwrap_or_default()
}

/// The figure to draw on, with Measure in hand in this one of its ways.
fn measuring(r: &mut Rig, way: usize) {
    r.cmd(r#"{"do":"run","id":"measure"}"#);
    for _ in 0..way {
        r.cmd(r#"{"do":"cycle"}"#);
    }
}

fn figure() -> Rig {
    let mut r = framed();
    r.cmd(r#"{"do":"select","sheet":"sill"}"#);
    r
}

#[test]
fn a_length_and_its_way_along_both_axes() {
    let mut r = figure();
    let (revision, items) = (r.pad.revision(), r.drawn().len());
    let told = read(&mut r, r#"{"refs":[[1000,500],[4000,4500]]}"#).unwrap();
    let [length, x, y, direction] = told[..] else { panic!("{told:?}") };
    assert_eq!(length, ("length", Quantity::Length(5000.0)));
    assert_eq!((x, y), (("x", Quantity::Length(3000.0)), ("y", Quantity::Length(4000.0))));
    let ("direction", Quantity::Degrees(at)) = direction else { panic!("{direction:?}") };
    assert!((at - 53.130_102_354_155_98).abs() < 1e-12, "{at}");

    measuring(&mut r, 0);
    assert_eq!(wants(&r), "Pick two places to read the length between them");
    r.pick(p(1000.0, 500.0));
    assert!(wants(&r).starts_with("Pick the second place"), "{}", wants(&r));
    r.pick(p(4000.0, 4500.0));
    let said = "Length 5\u{2009}000 mm · x 3\u{2009}000 mm · y 4\u{2009}000 mm · direction 53.13° · Pick two places";
    assert!(wants(&r).starts_with(said), "{}", wants(&r));
    assert_eq!((r.pad.revision(), r.drawn().len()), (revision, items), "a reading keeps nothing");
    // It goes on: the next pick is the first of two again.
    r.pick(p(0.0, 0.0));
    assert!(wants(&r).starts_with("Pick the second place"), "{}", wants(&r));
}

#[test]
fn an_angle_at_the_middle_place() {
    let mut r = figure();
    let angle = |r: &mut Rig, args: &str| {
        let told = read(r, args).unwrap();
        let [("angle", Quantity::Degrees(at))] = told[..] else { panic!("{told:?}") };
        at
    };
    assert_eq!(angle(&mut r, r#"{"refs":[[1000,0],[0,0],[0,700]]}"#), 90.0);
    assert_eq!(angle(&mut r, r#"{"refs":[[0,700],[0,0],[1000,0]]}"#), 90.0, "the same from the other side");
    assert_eq!(angle(&mut r, r#"{"refs":[[-500,0],[0,0],[1000,0]]}"#), 180.0);
    // Between two edges of a cube's face and its diagonal in space: the cosine is one over the root of three.
    let in_space = angle(&mut r, r#"{"positions":[[1000,0,0],[0,0,0],[1000,1000,1000]]}"#);
    assert!((in_space - 54.735_610_317_245_35).abs() < 1e-12, "{in_space}");

    measuring(&mut r, 1);
    for at in [p(1000.0, 0.0), p(0.0, 0.0), p(1000.0, 1000.0)] {
        r.pick(at);
    }
    assert!(wants(&r).starts_with("Angle 45° · Pick a place on one side"), "{}", wants(&r));
}

#[test]
fn a_length_in_space_by_call_and_from_corner_to_corner_in_3d() {
    let mut r = figure();
    let told = read(&mut r, r#"{"positions":[[0,0,0],[2000,3000,6000]]}"#).unwrap();
    let real = |n: f64| Quantity::Real(n, 1);
    assert_eq!(told, [("length", real(7000.0)), ("x", real(2000.0)), ("y", real(3000.0)), ("z", real(6000.0))]);

    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.cmd(r#"{"do":"mode","mode":"3d"}"#);
    measuring(&mut r, 0);
    assert!(r.pad.chrome().aims);
    for [x, y, z] in [[0, 0, 0], [2000, 3000, 6000]] {
        r.cmd(&format!(
            r#"{{"do":"sight","through":[{x},{y},{z}],"eye":[0,-0.6,0.8],"away":9000,"mm_per_px":2,"at":[{x},{y},{z}],"take":true}}"#
        ));
    }
    let said = "Length 7\u{2009}000 mm · x 2\u{2009}000 mm · y 3\u{2009}000 mm · z 6\u{2009}000 mm · ";
    assert!(wants(&r).starts_with(said), "{}", wants(&r));
}

/// The length of a line and, where it is closed, what it goes round less its holes.
#[test]
fn whole_lines_by_a_pick_by_what_was_selected_and_by_call() {
    let mut r = figure();
    run(&mut r, "rectangle", r#"{"corners":[[0,0],[4000,2000]]}"#);
    run(&mut r, "circle", r#"{"center":[2000,1000],"radius":500}"#);
    run(&mut r, "line", r#"{"refs":[[0,5000],[300,5400]]}"#);
    let ids: Vec<String> = r.drawn().iter().map(|i| i.meta.id.clone()).collect();
    let [room, hole, line] = &ids[..] else { panic!("{ids:?}") };
    let near = |is: Quantity, area: bool, to: f64| match is {
        Quantity::Length(n) if !area => (n - to).abs() < 1e-9 * to,
        Quantity::Area(n) if area => (n - to).abs() < 1e-9 * to,
        _ => false,
    };
    let pi = std::f64::consts::PI;
    assert_eq!(read(&mut r, &format!(r#"{{"items":["{line}"]}}"#)).unwrap(), [("length", Quantity::Length(500.0))]);
    let told = read(&mut r, &format!(r#"{{"items":["{room}"]}}"#)).unwrap();
    let [("length", length), ("area", area)] = told[..] else { panic!("{told:?}") };
    assert!(near(length, false, 12_000.0) && near(area, true, 8e6 - pi * 250_000.0), "{told:?}");
    let told = read(&mut r, &format!(r#"{{"items":["{hole}"]}}"#)).unwrap();
    assert!(near(told[0].1, false, 1000.0 * pi) && near(told[1].1, true, 250_000.0 * pi), "{told:?}");

    measuring(&mut r, 2);
    r.pick(p(1000.0, 0.0));
    assert!(wants(&r).starts_with("Length 12\u{2009}000 mm · area 7.21 m² · "), "{}", wants(&r));
    // What was selected before is read at once.
    r.cmd(r#"{"do":"run","id":"select"}"#);
    r.pick(p(150.0, 5200.0));
    measuring(&mut r, 0);
    assert!(wants(&r).starts_with("What was selected: length 500 mm · "), "{}", wants(&r));
}

#[test]
fn what_cannot_be_measured_says_why() {
    let mut r = figure();
    run(&mut r, "text", r#"{"text":"Room","start":[0,0],"height":100}"#);
    let note = r.drawn()[0].meta.id.clone();
    let mut no = |args: &str, why: &str| {
        let said = read(&mut r, args).expect_err(args);
        assert!(said.contains(why), "{args}: {said}");
    };
    no("{}", "one of");
    no(r#"{"refs":[[0,0],[1,0]],"positions":[[0,0,0],[1,0,0]]}"#, "one of");
    no(r#"{"refs":[[0,0]]}"#, "two places");
    no(r#"{"positions":[[0,0,0],[1,0,0],[2,0,0],[3,0,0]]}"#, "two places");
    no(r#"{"refs":[[0,0],[0,0]]}"#, "the same place");
    no(r#"{"refs":[[0,0],[0,0],[5,0]]}"#, "the same place");
    no(r#"{"items":["nothing"]}"#, "nothing");
    no(&format!(r#"{{"items":["{note}"]}}"#), "no exact line");
    no(r#"{"part":"nothing"}"#, "nothing");

    measuring(&mut r, 0);
    r.pick(p(700.0, 700.0));
    r.pick(p(700.0, 700.0));
    assert!(notice(&r).contains("the same place"), "{}", notice(&r));
    let ask = Request {
        id: "measure".into(),
        args: json::parse(r#"{"refs":[[0,0],[1,0]]}"#).unwrap(),
        checks: vec![],
        layer: None,
    };
    assert!(matches!(r.pad.propose(ask), Err(PadError::Proposal(ProposalRefusal::Reads))));
}
