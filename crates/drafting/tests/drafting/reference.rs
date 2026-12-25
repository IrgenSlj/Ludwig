//! R in Rotate and Scale (PLAN OC18c, V219): without it a click says where the things' x goes and a number is the turn or the
//! factor; with it, first a place of what is there and then what that has to match.

use crate::rig::{Rig, path};
use ludwig_book::model::ItemId;
use ludwig_drafting::ENTRIES;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::catalogue::Catalogue;

fn rig() -> Rig {
    Rig::new(Catalogue::with(&ENTRIES))
}

/// The wall selected, and `tool` in hand at the wall's start.
fn at_start(tool: &str) -> Rig {
    let mut r = rig();
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    r.pick(r.at(-130.0, 0.0));
    r.cmd(&format!(r#"{{"do":"pick","tool":"{tool}"}}"#));
    let start = ends(&r)[0];
    r.pick(start);
    r
}

fn ends(r: &Rig) -> [Point2; 2] {
    let wall = path(r.sheet().item(&ItemId("wall".into())).unwrap());
    [wall.start(), wall.end()]
}

fn reference(r: &mut Rig) {
    r.cmd(r#"{"do":"run","id":"reference"}"#);
}

fn typed(r: &mut Rig, text: &str) {
    r.cmd(&format!(r#"{{"do":"typed","text":"{text}"}}"#));
}

fn wants(r: &Rig) -> String {
    r.pad.chrome().talk.wants.to_string()
}

/// How far the wall's end is from its start, along x and y, in lengths that it had.
fn way(r: &Rig) -> [f64; 2] {
    let ([a, b], [c, d]) = (ends(r), ends(&rig()));
    let (now, was) = (b - a, (d - c).length());
    [now.x / was, now.y / was]
}

fn is(r: &Rig, to: [f64; 2]) {
    let way = way(r);
    assert!(way.iter().zip(to).all(|(a, b)| (a - b).abs() < 1e-6), "{way:?}, not {to:?}; {}", wants(r));
}

#[test]
fn a_click_after_the_origin_turns_x_towards_it() {
    let mut r = at_start("rotate");
    let start = ends(&r)[0];
    r.pick(Point2::new(start.x, start.y + 2000.0));
    is(&r, [0.0, 1.0]);
}

#[test]
fn r_turns_a_place_of_it_onto_another() {
    let mut r = at_start("rotate");
    let start = ends(&r)[0];
    reference(&mut r);
    r.pick(Point2::new(start.x, start.y + 2000.0));
    is(&r, [1.0, 0.0]);
    r.pick(Point2::new(start.x - 2000.0, start.y));
    is(&r, [0.0, 1.0]);
}

#[test]
fn after_r_a_number_is_the_new_angle_and_the_reference_can_be_typed() {
    let mut r = at_start("rotate");
    reference(&mut r);
    typed(&mut r, "30");
    is(&r, [1.0, 0.0]);
    typed(&mut r, "120");
    is(&r, [0.0, 1.0]);
    let mut r = at_start("rotate");
    typed(&mut r, "90");
    is(&r, [0.0, 1.0]);
}

#[test]
fn a_click_scales_nothing_until_r_and_says_so() {
    let mut r = at_start("scale");
    let [start, end] = ends(&r);
    let half = start + (end - start) * 0.5;
    r.pick(half);
    r.pick(end);
    is(&r, [1.0, 0.0]);
    let said = r.pad.chrome().notice.map(|n| n.text).unwrap_or_default();
    assert!(said.contains("R"), "{said}");
    reference(&mut r);
    r.pick(half);
    r.pick(end);
    is(&r, [2.0, 0.0]);
}

#[test]
fn a_scale_takes_a_factor_or_a_length_that_another_becomes() {
    let mut r = at_start("scale");
    typed(&mut r, "3");
    is(&r, [3.0, 0.0]);
    let mut r = at_start("scale");
    reference(&mut r);
    typed(&mut r, "2000");
    typed(&mut r, "5000");
    is(&r, [2.5, 0.0]);
    let mut r = at_start("scale");
    reference(&mut r);
    typed(&mut r, "0");
    typed(&mut r, "2");
    is(&r, [1.0, 0.0]);
}

#[test]
fn r_is_the_references_only_after_the_origin_and_the_hint_names_it() {
    let key = |r: &Rig| r.pad.chrome().keys.iter().find(|k| k.chord == "r").map(|k| k.id);
    for tool in ["rotate", "scale"] {
        let mut r = rig();
        r.cmd(r#"{"do":"pick","tool":"select"}"#);
        r.pick(r.at(-130.0, 0.0));
        r.cmd(&format!(r#"{{"do":"pick","tool":"{tool}"}}"#));
        assert_ne!(key(&r), Some("reference"), "{tool}: no origin yet");
        let mut r = at_start(tool);
        assert_eq!(key(&r), Some("reference"), "{tool}");
        assert!(wants(&r).contains("R "), "{}", wants(&r));
        typed(&mut r, "r");
        assert!(wants(&r).contains("reference"), "{}", wants(&r));
        assert_ne!(key(&r), Some("reference"), "{tool}: it is taken");
    }
    assert_ne!(key(&at_start("move")), Some("reference"));
}

#[test]
fn a_drag_after_the_origin_is_a_reference_and_its_match_at_once() {
    let mut r = at_start("scale");
    let [start, end] = ends(&r);
    r.drag(start + (end - start) * 0.5, end);
    is(&r, [2.0, 0.0]);
}
