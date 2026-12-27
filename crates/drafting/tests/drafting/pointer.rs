//! What the page's own pointer needs to know (OC19): whether a click selects now, for the hand or for the command that waits, and
//! whether something lies under it that the click would take.

use crate::rig::Rig;
use crate::rig::framed::framed;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::instrument::On;
use ludwig_sketchbook::pad::Takes;

/// Whether a click right on this place of the sheet would select something.
fn takes(r: &mut Rig, at: Point2) -> bool {
    let at = r.pad.viewport().to_screen(at);
    r.pad.takes_at(at) != Takes::Nothing
}

/// A line across the middle of the sheet, seen in Ludwig.
fn drawn() -> (Rig, Point2, Point2) {
    let mut r = framed();
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    let (from, to) = (r.at(-150.0, 0.0), r.at(150.0, 0.0));
    r.cmd(r#"{"do":"run","id":"line"}"#);
    r.pick(from);
    r.pick(to);
    r.cmd(r#"{"do":"cancel"}"#);
    r.cmd(r#"{"do":"cancel"}"#);
    let (on, beside) = (r.at(0.0, 0.0), r.at(0.0, 120.0));
    (r, on, beside)
}

#[test]
fn at_rest_a_line_under_the_pointer_can_be_taken() {
    let (mut r, on, beside) = drawn();
    assert!(r.pad.chrome().picks);
    assert!(takes(&mut r, on));
    assert!(!takes(&mut r, beside));
}

#[test]
fn a_command_that_waits_for_its_things_takes_them_and_then_takes_places() {
    let (mut r, on, _) = drawn();
    r.cmd(r#"{"do":"run","id":"move"}"#);
    let c = r.pad.chrome();
    assert_eq!((c.current, c.picks), ("move", true));
    assert!(takes(&mut r, on));
    r.pick(on);
    r.cmd(r#"{"do":"finish"}"#);
    let c = r.pad.chrome();
    assert_eq!((c.current, c.picks), ("move", false));
    assert!(!takes(&mut r, on), "a place is asked for");
}

#[test]
fn with_a_command_that_draws_nothing_is_selected() {
    let (mut r, on, _) = drawn();
    r.cmd(r#"{"do":"run","id":"line"}"#);
    assert!(!r.pad.chrome().picks);
    assert!(!takes(&mut r, on));
}

/// Over an instrument it says what a press there would do, and near an edge that draws along it, nothing.
#[test]
fn over_an_instrument_the_pointer_says_what_a_press_holds() {
    let mut r = framed();
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.cmd(r#"{"do":"mode","mode":"sketch"}"#);
    r.cmd(r#"{"do":"pick","tool":"pen"}"#);
    r.cmd(r#"{"do":"pick","tool":"rule"}"#);
    let mut said = Vec::new();
    for x in 0..200 {
        for y in 0..200 {
            let what = r.pad.takes_at(Point2::new(f64::from(x) * 4.0, f64::from(y) * 3.0));
            if !said.contains(&what) {
                said.push(what);
            }
        }
    }
    for on in [On::Body, On::Grip, On::Knob, On::Centre] {
        assert!(said.contains(&Takes::Held(on)), "{on:?}: {said:?}");
    }
    assert!(said.contains(&Takes::Nothing), "beside it and along its edge the pen draws");
}
