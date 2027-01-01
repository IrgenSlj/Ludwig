//! The mouse over a drawing (V287, V288, V318): its wheel zooms at the pointer, and with Shift or Alt it scrolls; pressed, it drags the
//! sheet. The right button held scrolls it, straight up and down or sideways, and with Shift it zooms (V518). A trackpad's scroll, a pen and fingers stay as they were.

use crate::rig::Rig;
use crate::rig::framed::framed;
use ludwig_book::view::Viewport;
use ludwig_sketchbook::gesture::{Button, Mods, Phase};
use ludwig_sketchbook::pad::Pane;
use ludwig_sketchbook::taps::Pointer;
use ludwig_sketchbook::{Point2, Vec2};

const AT: Point2 = Point2 { x: 300.0, y: 200.0 };
const SHIFT: Mods = Mods { shift: true, alt: false, ctrl: false };
const ALT: Mods = Mods { shift: false, alt: true, ctrl: false };
const COMMAND: Mods = Mods { shift: false, alt: false, ctrl: true };

fn ludwig(mode: &str) -> Rig {
    let mut r = framed();
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.cmd(&format!(r#"{{"do":"mode","mode":"{mode}"}}"#));
    r
}

fn view(r: &Rig) -> Viewport {
    *r.pad.viewport()
}

/// How far the sheet went on the screen since `was`, px.
fn went(was: &Viewport, now: &Viewport) -> Vec2 {
    now.to_screen(was.to_sheet(AT)) - AT
}

/// A drag with the right button from [`AT`] by `by` px, begun `wait` ms after the press.
fn dragged(r: &mut Rig, by: Vec2, wait: f64) {
    dragged_by(r, Button::Secondary, by, wait);
}

fn dragged_by(r: &mut Rig, button: Button, by: Vec2, wait: f64) {
    r.button = button;
    r.ev(Phase::Down, AT);
    r.t += wait;
    r.pad.tick(r.t);
    for i in 1..=5 {
        r.ev(Phase::Move, AT + by * (f64::from(i) / 5.0));
    }
    r.ev(Phase::Up, AT + by);
    r.button = Button::Primary;
}

#[test]
fn a_notch_of_the_wheel_zooms_at_the_pointer() {
    for mode in ["sketch", "design"] {
        let mut r = ludwig(mode);
        let was = view(&r);
        r.pad.notch(AT, Point2::new(0.0, -60.0), Mods::default(), r.t);
        let near = view(&r);
        let k = near.px_per_unit / was.px_per_unit;
        assert!((1.08..1.1).contains(&k), "{mode}: a step one sees and can stop at, {k}");
        assert!(went(&was, &near).length() < 1e-9, "{mode}: what is under the pointer stays there");
        r.pad.notch(AT, Point2::new(0.0, 60.0), COMMAND, r.t);
        assert!(
            (view(&r).px_per_unit / was.px_per_unit - 1.0).abs() < 1e-12,
            "{mode}: and back, with a key as without"
        );
    }
}

#[test]
fn with_shift_the_wheel_scrolls_as_before_and_with_alt_sideways() {
    let mut r = ludwig("design");
    for (delta, mods, goes) in [
        ((0.0, 60.0), SHIFT, (0.0, -60.0)),
        ((60.0, 0.0), SHIFT, (0.0, -60.0)), // a system that turns it sideways itself
        ((0.0, 60.0), ALT, (-60.0, 0.0)),
        ((60.0, 0.0), Mods::default(), (-60.0, 0.0)), // a wheel that can be pushed to a side
    ] {
        let was = view(&r);
        r.pad.notch(AT, Point2::new(delta.0, delta.1), mods, r.t);
        let now = view(&r);
        assert_eq!(now.px_per_unit, was.px_per_unit);
        assert!((went(&was, &now) - Vec2::new(goes.0, goes.1)).length() < 1e-9, "{delta:?} {mods:?}");
    }
}

#[test]
fn a_drawing_beside_the_one_in_hand_zooms_on_its_own() {
    let r = ludwig("design");
    let mut other = Pane::default();
    other.resize(300.0, 200.0);
    assert!(other.show(&r.pad, "frame"));
    let (theirs, mine) = (other.view()[0], view(&r));
    other.notch(Point2::new(150.0, 100.0), Point2::new(0.0, -60.0), Mods::default());
    assert!(other.view()[0] > theirs * 1.08);
    assert_eq!(view(&r), mine);
}

#[test]
fn the_wheel_pressed_drags_the_sheet_any_way() {
    for mode in ["sketch", "design"] {
        let mut r = ludwig(mode);
        let was = view(&r);
        dragged_by(&mut r, Button::Middle, Vec2::new(80.0, -40.0), 0.0);
        assert!((went(&was, &view(&r)) - Vec2::new(80.0, -40.0)).length() < 1e-9, "{mode}");
    }
}

/// As scroll bars do: a long drawing is gone along without leaving the line one reads.
#[test]
fn held_the_right_button_scrolls_straight_and_turns_with_the_hand() {
    let mut r = ludwig("design");
    let was = view(&r);
    r.button = Button::Secondary;
    r.ev(Phase::Down, AT);
    // Across, with a hand that drifts; then down, a little askew; then back up.
    let mut at = AT;
    for (by, times) in [(Vec2::new(10.0, 1.5), 20), (Vec2::new(-1.0, 10.0), 20), (Vec2::new(0.5, -10.0), 5)] {
        for _ in 0..times {
            at = at + by;
            r.ev(Phase::Move, at);
        }
    }
    r.ev(Phase::Up, at);
    let to = went(&was, &view(&r));
    // The hand turns within a few px, and what it drifted never shows.
    assert!((170.0..=200.0).contains(&to.x) && (110.0..=150.0).contains(&to.y), "{to:?}");
}

/// The wheel rolled while the right button is held scrolls too, and the release is no click then.
#[test]
fn rolled_with_the_right_button_held_the_wheel_scrolls() {
    let mut r = ludwig("design");
    r.cmd(r#"{"do":"pick","tool":"line"}"#);
    let was = view(&r);
    r.button = Button::Secondary;
    r.ev(Phase::Down, AT);
    r.pad.notch(AT, Point2::new(0.0, 60.0), Mods::default(), r.t);
    r.ev(Phase::Up, AT);
    let now = view(&r);
    assert_eq!(now.px_per_unit, was.px_per_unit);
    assert!((went(&was, &now) - Vec2::new(0.0, -60.0)).length() < 1e-9);
    assert_eq!(r.pad.chrome().tool, "line", "it neither finishes nor opens anything");
}

#[test]
fn a_drag_with_the_right_button_scrolls_the_sheet_and_does_no_more() {
    for mode in ["sketch", "design"] {
        let mut r = ludwig(mode);
        r.cmd(r#"{"do":"pick","tool":"line"}"#);
        let first = r.at(-190.0, -240.0);
        r.pick(first);
        let (was, drawn) = (view(&r), r.drawn().len());
        dragged(&mut r, Vec2::new(80.0, -40.0), 0.0);
        let now = view(&r);
        assert!((went(&was, &now) - Vec2::new(80.0, 0.0)).length() < 1e-9, "{mode}: from where the button went down");
        assert_eq!(now.px_per_unit, was.px_per_unit);
        let c = r.pad.chrome();
        assert_eq!((c.tool, c.values_at, c.fits.is_some()), ("line", None, false), "{mode}: no click, no hold");
        let next = r.at(-150.0, -200.0);
        r.pick(next);
        r.cmd(r#"{"do":"finish"}"#);
        assert_eq!(r.drawn().len(), drawn + 1, "{mode}: the line that was begun goes on");
    }
}

/// Up comes closer and down goes back, about the place where the button went down, however far the hand strays sideways (V518).
#[test]
fn with_shift_the_right_button_zooms_about_where_it_went_down() {
    for mode in ["sketch", "design"] {
        let mut r = ludwig(mode);
        r.cmd(r#"{"do":"pick","tool":"line"}"#);
        let was = view(&r);
        r.mods = SHIFT;
        dragged(&mut r, Vec2::new(30.0, -80.0), 0.0);
        let near = view(&r);
        let k = near.px_per_unit / was.px_per_unit;
        assert!((1.55..1.7).contains(&k), "{mode}: as fast as on the zoom key, {k}");
        assert!(went(&was, &near).length() < 1e-9, "{mode}: what was under the press stays there");
        dragged(&mut r, Vec2::new(-20.0, 80.0), 600.0);
        assert!(
            (view(&r).px_per_unit / was.px_per_unit - 1.0).abs() < 1e-9,
            "{mode}: and back, also by a hand that waits"
        );
        assert_eq!(r.pad.chrome().tool, "line", "{mode}: no click");
        dragged(&mut r, Vec2::new(2.0, 1.0), 0.0);
        assert_eq!(r.pad.chrome().tool, "select", "{mode}: a click is one with Shift too");
    }
}

#[test]
fn a_right_click_that_strays_a_little_is_a_click() {
    let mut r = ludwig("design");
    r.cmd(r#"{"do":"pick","tool":"line"}"#);
    let was = view(&r);
    dragged(&mut r, Vec2::new(4.0, 3.0), 0.0);
    assert_eq!((r.pad.chrome().tool, view(&r)), ("select", was));
}

#[test]
fn a_hand_that_waits_before_it_drags_moves_the_sheet_too() {
    let mut r = ludwig("design");
    r.cmd(r#"{"do":"pick","tool":"line"}"#);
    let was = view(&r);
    dragged(&mut r, Vec2::new(0.0, 50.0), 600.0);
    let c = r.pad.chrome();
    assert_eq!((c.values_at, c.tool), (None, "line"), "the values that came when it was held are gone again");
    assert!((went(&was, &view(&r)) - Vec2::new(0.0, 50.0)).length() < 1e-9);
}

#[test]
fn the_button_of_a_pen_moves_nothing() {
    let mut r = ludwig("design");
    r.cmd(r#"{"do":"pick","tool":"line"}"#);
    r.pointer = Pointer::Pen;
    let was = view(&r);
    dragged(&mut r, Vec2::new(80.0, 0.0), 0.0);
    assert_eq!((r.pad.chrome().tool, view(&r)), ("select", was), "it finishes, as ever");
}
