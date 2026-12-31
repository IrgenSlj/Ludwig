//! One small line beside the pointer (2.2, V368, V400): how far and at what angle the next place is, or the two sides of a box, and
//! what is being typed in place of the number. A finger has none.

use crate::rig::line::said;
use crate::rig::{Rig, path};
use ludwig_drafting::ENTRIES;
use ludwig_sketchbook::gesture::Phase;
use ludwig_sketchbook::tool::catalogue::Catalogue;
use ludwig_sketchbook::{Point2, Vec2};

/// A drawing with one tool in hand, its first place taken in open ground, and the pointer so far from it.
fn drawing(tool: &str, by: Vec2) -> (Rig, Point2) {
    let mut r = Rig::new(Catalogue::with(&ENTRIES));
    r.cmd(r#"{"do":"assist","osnap":false,"polar":false}"#);
    assert_eq!(r.pad.values(), "", "nothing is in hand");
    r.cmd(&format!(r#"{{"do":"pick","tool":"{tool}"}}"#));
    let at = r.at(-120.0, -90.0);
    r.hover(at);
    assert_eq!(r.pad.values(), "", "the first place is measured from nowhere");
    r.tap(at);
    r.hover(at + by);
    (r, at)
}

fn types(r: &mut Rig, text: &str) -> String {
    r.cmd(&format!(r#"{{"do":"typing","text":"{text}"}}"#));
    r.pad.values()
}

/// The path drawn last.
fn last(r: &Rig) -> ludwig_plane::path::Path {
    path(r.drawn().last().expect("a path")).clone()
}

fn last_end(r: &Rig) -> Point2 {
    last(r).end()
}

/// The two sides of the box drawn last, without its ink.
fn sides(r: &Rig) -> Vec2 {
    let path = last(r);
    let far = |a: f64, b: f64| if a.abs() > b.abs() { a } else { b };
    path.spans().map(|s| s.to() - path.start()).fold(Vec2::ZERO, |m, by| Vec2::new(far(m.x, by.x), far(m.y, by.y)))
}

#[test]
fn a_line_says_its_length_and_its_angle() {
    let (mut r, at) = drawing("line", Vec2::new(30.0, 40.0));
    assert_eq!(r.pad.values(), "50  53.1°");
    r.hover(at + Vec2::new(0.0, -20.04));
    assert_eq!(
        r.pad.values(),
        "20  270°",
        "to a tenth, and the angle as it is typed: from the x axis, against the clock"
    );
    r.hover(at);
    assert_eq!(r.pad.values(), "0", "no way, so no angle");
}

#[test]
fn what_is_typed_stands_in_place_of_the_number() {
    let (mut r, _) = drawing("line", Vec2::new(30.0, 40.0));
    assert_eq!(types(&mut r, "35"), "35  53.1°");
    assert_eq!(types(&mut r, "35<45"), "35<45", "with an angle of its own it says all there is");
    assert_eq!(types(&mut r, "hor"), "hor", "a word too");
    assert_eq!(types(&mut r, ""), "50  53.1°");
}

#[test]
fn a_box_says_its_two_sides() {
    let (mut r, _) = drawing("rectangle", Vec2::new(-30.0, 40.0));
    assert_eq!(r.pad.values(), "30 × 40");
    assert_eq!(types(&mut r, "25"), "25 × 40", "the first is typed, the pointer has the second");
    assert_eq!(types(&mut r, "25,"), "25 × 40");
    assert_eq!(types(&mut r, "25,60"), "25 × 60");
}

#[test]
fn a_finger_and_a_switch_leave_it_out() {
    let (mut r, at) = drawing("line", Vec2::new(30.0, 40.0));
    r.cmd(r#"{"do":"run","id":"at_pointer"}"#);
    assert_eq!(r.pad.values(), "");
    r.cmd(r#"{"do":"run","id":"at_pointer"}"#);
    assert_eq!(r.pad.values(), "50  53.1°");
    r.pointer = ludwig_sketchbook::taps::Pointer::Touch;
    r.ev(Phase::Down, r.pad.viewport().to_screen(at));
    assert_eq!(r.pad.values(), "", "a finger would lie on it");
}

/// `<45` alone holds the next place to that angle, by hand and by number, and only that one (2.2).
#[test]
fn an_angle_typed_alone_holds_the_line_to_it() {
    let (mut r, at) = drawing("line", Vec2::new(30.0, 40.0));
    assert_eq!(said(&mut r, "<45"), "");
    assert_eq!(r.pad.values(), "49.5  45°", "the pointer says how far along it");
    assert_eq!(types(&mut r, "60"), "60  45°");
    types(&mut r, "");
    r.tap(at + Vec2::new(30.0, 40.0));
    let end = last_end(&r);
    assert!((end - (at + Vec2::new(35.0, 35.0))).length() < 1e-9, "a click lies on it: {end:?}");
    r.hover(end + Vec2::new(30.0, 0.0));
    assert_eq!(r.pad.values(), "30  0°", "the next piece is free again");

    said(&mut r, "<90");
    said(&mut r, "250");
    assert_eq!(last_end(&r), Point2::new(end.x, end.y + 250.0), "a number goes along it, as 250<90 does, to the bit");
    said(&mut r, "<30");
    r.cmd(r#"{"do":"cancel"}"#);
    r.hover(last_end(&r) + Vec2::new(0.0, 20.0));
    assert_eq!(r.pad.values(), "20  90°", "Escape lets the angle go first, and the line goes on");
}

#[test]
fn an_angle_needs_a_place_and_a_length_to_hold() {
    let mut r = Rig::new(Catalogue::with(&ENTRIES));
    r.cmd(r#"{"do":"pick","tool":"line"}"#);
    let why = "An angle alone holds a line from its first place: pick or type that one first.";
    assert_eq!(said(&mut r, "<45"), why);
    let (mut r, _) = drawing("rectangle", Vec2::new(30.0, 40.0));
    assert_eq!(said(&mut r, "<45"), why, "two sides have none");
}

/// The first side that is typed stands while the pointer has the second one, and a click takes both (V398).
#[test]
fn a_first_side_typed_stands_and_the_second_follows() {
    for finger in [false, true] {
        let (mut r, at) = drawing("rectangle", Vec2::new(30.0, 40.0));
        assert_eq!(said(&mut r, "25"), "");
        assert_eq!(r.pad.values(), "25 × 40");
        r.hover(at + Vec2::new(70.0, -55.0));
        assert_eq!(r.pad.values(), "25 × 55", "only the second one follows");
        assert_eq!(types(&mut r, "60"), "25 × 60", "what is typed now is the second");
        types(&mut r, "");
        if finger {
            r.pointer = ludwig_sketchbook::taps::Pointer::Touch;
        }
        r.tap(at + Vec2::new(70.0, -55.0));
        let size = sides(&r);
        assert!((size - Vec2::new(25.0, -55.0)).length() < 1e-9, "finger {finger}: {size:?}");
    }
    // The frame of Stretch looks at nothing, and stands all the same.
    let (mut r, _) = drawing("stretch", Vec2::new(30.0, 40.0));
    said(&mut r, "25");
    assert_eq!(r.pad.values(), "25 × 40");
    let (mut r, at) = drawing("line", Vec2::new(30.0, 40.0));
    said(&mut r, "@12,");
    r.hover(at + Vec2::new(50.0, 8.0));
    r.tap(at + Vec2::new(50.0, 8.0));
    assert!((last_end(&r) - (at + Vec2::new(12.0, 8.0))).length() < 1e-9, "a line has it too");
}
