//! One small line beside the pointer (2.2, V368, V400): how far and at what angle the next place is, or the two sides of a box, and
//! what is being typed in place of the number. A finger has none.

use crate::rig::Rig;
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
