//! The values at the pointer (C7): a secondary click, or a two-finger tap on glass, brings the tool's value keys
//! beside the pointer. A press on the sheet, Esc, another tool or full screen sends them back to the rail, and that
//! press draws nothing.

mod rig;

use ludwig_sketchbook::gesture::Phase;
use ludwig_sketchbook::taps::Pointer;
use rig::Rig;

fn at(r: &Rig) -> Option<[f64; 2]> {
    r.pad.chrome().values_at
}

#[test]
fn a_secondary_click_brings_the_values_and_draws_nothing() {
    let mut r = Rig::new();
    r.secondary(300.0, 200.0);
    r.settle();
    assert_eq!(at(&r), Some([300.0, 200.0]));
    assert_eq!(r.items(), 0);
    r.secondary(420.0, 260.0);
    assert_eq!(at(&r), Some([420.0, 260.0]), "a second one moves them");
}

#[test]
fn a_press_on_the_sheet_sends_them_home_and_draws_nothing() {
    let mut r = Rig::new();
    r.secondary(300.0, 200.0);
    r.drag((100.0, 100.0), (200.0, 100.0));
    r.settle();
    assert_eq!((at(&r), r.items()), (None, 0));
    r.drag((100.0, 100.0), (200.0, 100.0));
    assert_eq!(r.items(), 1, "the next press draws");
}

#[test]
fn a_double_tap_that_sends_them_home_does_not_put_the_pen_down() {
    let mut r = Rig::new();
    r.secondary(300.0, 200.0);
    r.click(100.0, 100.0);
    r.down(100.0, 100.0);
    assert!(!r.pad.chrome().latched);
    for x in [120.0, 160.0, 200.0] {
        r.mv(x, 100.0);
    }
    r.up(200.0, 100.0);
    r.settle();
    assert_eq!((at(&r), r.items()), (None, 0), "the series it begins draws nothing, dragged or not");
    r.click(100.0, 100.0);
    r.down(100.0, 100.0);
    assert!(r.pad.chrome().latched, "the next double tap does");
}

#[test]
fn escape_sends_them_home_before_it_puts_the_tool_down() {
    let mut r = Rig::new();
    r.secondary(300.0, 200.0);
    r.cmd(r#"{"do":"cancel"}"#);
    assert_eq!((at(&r), r.pad.chrome().tool), (None, "pencil"));
    r.cmd(r#"{"do":"cancel"}"#);
    assert_eq!(r.pad.chrome().tool, "select");
}

#[test]
fn another_tool_or_full_screen_sends_them_home() {
    let mut r = Rig::new();
    r.secondary(300.0, 200.0);
    r.cmd(r#"{"do":"pick","tool":"line"}"#);
    assert_eq!(at(&r), None);
    r.secondary(300.0, 200.0);
    r.cmd(r#"{"do":"run","id":"full_screen"}"#);
    assert_eq!(at(&r), None);
    r.secondary(300.0, 200.0);
    assert_eq!(at(&r), None, "nothing shows in full screen");
}

#[test]
fn a_tool_without_values_brings_none() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"pick","tool":"pan"}"#);
    r.secondary(300.0, 200.0);
    assert_eq!(at(&r), None);
}

fn two_fingers(r: &mut Rig, hold_ms: f64, spread: f64) {
    r.pointer = Pointer::Touch;
    r.ev(Phase::Down, 1, 300.0, 300.0);
    r.ev(Phase::Down, 2, 340.0, 300.0);
    r.t += hold_ms;
    r.ev(Phase::Move, 2, 340.0 + spread, 300.0);
    r.ev(Phase::Up, 2, 340.0 + spread, 300.0);
    r.ev(Phase::Up, 1, 300.0, 300.0);
    r.pointer = Pointer::Mouse;
}

#[test]
fn a_quick_two_finger_tap_on_glass_brings_them_between_the_fingers() {
    let mut r = Rig::new();
    two_fingers(&mut r, 100.0, 0.0);
    assert_eq!(at(&r), Some([320.0, 300.0]));
    assert_eq!(r.items(), 0);
}

#[test]
fn a_slow_or_spread_two_finger_touch_is_no_tap() {
    let mut r = Rig::new();
    two_fingers(&mut r, 500.0, 0.0);
    assert_eq!(at(&r), None, "held too long");
    two_fingers(&mut r, 100.0, 60.0);
    assert_eq!(at(&r), None, "a pinch");
    r.settle();
    assert_eq!(r.items(), 0);
}
