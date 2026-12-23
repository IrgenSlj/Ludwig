//! The pad replayed from recorded input: what reaches the book and the scene.

use crate::rig::Rig;
use ludwig_book::model::{Body, Medium};
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::gesture::{Mods, Phase, Resting};
use ludwig_sketchbook::pad::Command;
use ludwig_sketchbook::taps::{LiftOn, Pointer};

#[test]
fn a_drag_is_a_stroke_and_the_scene_shows_it() {
    let mut r = Rig::new();
    r.drag((100.0, 100.0), (300.0, 200.0));
    assert_eq!(r.items(), 1);
    let delta = r.pad.take_scene();
    assert_eq!(delta.upserts.len(), 1);
    assert_eq!(delta.orders.len(), 1);
    assert!(delta.draft.as_ref().is_some_and(|d| d.parts.is_empty()), "the draft clears with the commit");
    assert!(r.pad.take_scene().is_empty(), "taken once");
    let chrome = r.pad.chrome();
    assert!(chrome.can_undo && !chrome.latched);
}

#[test]
fn sheet_units_come_from_the_viewport() {
    let mut r = Rig::new();
    r.drag((400.0, 300.0), (500.0, 300.0));
    let sheet = r.pad.book().sheet(r.pad.active_sheet()).unwrap();
    let Body::Stroke(s) = &sheet.live().next().unwrap().body else { panic!() };
    // The canvas centre is the sheet origin; paper mm at 96 px per inch; y up.
    let first = s.samples.first().unwrap().at;
    let last = s.samples.last().unwrap().at;
    assert!(first.x.abs() < 1e-9 && first.y.abs() < 1e-9);
    assert!((last.x - 100.0 * 25.4 / 96.0).abs() < 1e-9 && last.y.abs() < 1e-9);
    assert!((s.scale - 25.4 / 96.0).abs() < 1e-12, "the zoom it was drawn at");
}

#[test]
fn a_single_click_becomes_a_dot_only_when_the_series_settles() {
    let mut r = Rig::new();
    r.click(200.0, 200.0);
    assert_eq!(r.items(), 0);
    let fx = r.wait(100.0);
    assert!(fx.tick, "still waiting");
    assert_eq!(r.items(), 0);
    let fx = r.settle();
    assert!(!fx.tick && fx.scene);
    assert_eq!(r.items(), 1);
}

#[test]
fn double_click_latches_and_the_next_click_stops_the_pen() {
    let mut r = Rig::new();
    r.click(200.0, 200.0);
    r.down(201.0, 200.0);
    assert!(r.pad.chrome().latched, "the second press puts the pen down");
    r.up(201.0, 200.0);
    for i in 1..=20 {
        r.mv(201.0 + f64::from(i) * 5.0, 200.0 + f64::from(i) * 2.0); // hovering
    }
    assert_eq!(r.items(), 0, "still drawing");
    let draft = r.pad.take_scene().draft.unwrap();
    assert!(!draft.parts.is_empty(), "the hover line shows");
    r.click(301.0, 240.0);
    assert!(!r.pad.chrome().latched);
    assert_eq!(r.items(), 1, "one stroke, no dot from either click");
    r.wait(1000.0);
    assert_eq!(r.items(), 1, "the lifting click leaves nothing behind");
}

#[test]
fn a_slow_double_click_latches_however_long_each_click_is_held() {
    let mut r = Rig::new();
    r.down(200.0, 200.0);
    r.wait(300.0); // held
    r.up(200.0, 200.0);
    r.wait(420.0); // paused: about 750 ms press to press
    r.down(200.0, 200.0);
    assert!(r.pad.chrome().latched);
    r.up(200.0, 200.0);
    r.mv(260.0, 230.0);
    r.click(260.0, 230.0);
    assert_eq!(r.items(), 1, "one stroke and no dot from the first click");
}

#[test]
fn the_double_tap_gap_is_a_setting_the_pad_keeps() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"tap_gap","ms":900}"#);
    assert_eq!(r.pad.chrome().tap_gap_ms, 900.0);
    r.click(200.0, 200.0);
    r.wait(800.0);
    assert_eq!(r.items(), 0, "no dot yet: the series may still grow");
    r.down(200.0, 200.0);
    assert!(r.pad.chrome().latched, "a pause of 800 ms pairs at 900");
    assert!(r.pad.command(ludwig_book::json::from_str(r#"{"do":"tap_gap","ms":5000}"#).unwrap()).is_err());
    let kept = r.pad.chrome();
    assert_eq!(kept.tap_gap_ms, 900.0);
}

#[test]
fn the_display_settings_are_one_record_the_pad_keeps_and_hands_back() {
    let mut r = Rig::new();
    let d = r.pad.chrome().display;
    let rest = (d.rest.idle_s, d.rest.group_s, d.rest.plain_s, d.rest.near);
    assert_eq!(rest, (20.0, 12.0, 10.0, 1.0), "a calm default: the plain keys under the tools go first");
    r.cmd(r#"{"do":"display","display":{"look":"mono","rest":{"idle_s":0,"group_s":2}}}"#);
    let c = r.pad.chrome();
    assert_eq!((c.display.rest.idle_s, c.display.rest.group_s), (0.0, 2.0), "0: the file key never rests");
    assert_eq!(c.display.look, ludwig_ops::display::Look::Mono);
    assert_eq!(c.prefs.display, c.display, "kept with the settings");
    let odd = r#"{"do":"display","display":{"scale":{"all":4}}}"#;
    assert!(r.pad.command(ludwig_book::json::from_str(odd).unwrap()).is_err(), "a size out of range");
    let json = ludwig_book::json::to_string(&c.prefs);
    let mut next = Rig::new();
    next.cmd(&format!(r#"{{"do":"prefs","prefs":{json}}}"#));
    assert_eq!(next.pad.chrome().display, c.display, "the next visit takes it back");
    next.cmd(r#"{"do":"prefs","prefs":{"display":{"rest":{"near":40}}}}"#);
    assert_eq!(next.pad.chrome().display.rest.near, 1.0, "a stored value out of range takes its default");
    next.cmd(r#"{"do":"prefs","prefs":{"display":{"rest":{"idle_s":0,"group_s":0,"plain_s":5}}}}"#);
    assert_eq!(next.pad.chrome().display.rest.plain_s, 0.0, "never, as it was chosen before V129, is every key's");
}

#[test]
fn the_system_click_count_latches_a_double_click_the_pad_timed_out() {
    let mut r = Rig::new();
    r.click(200.0, 200.0);
    r.wait(700.0); // longer than the pad's gap; the first click has settled into a dot
    r.clicks = 2;
    r.down(200.0, 200.0);
    assert!(r.pad.chrome().latched, "the system counted a double click");
}

#[test]
fn a_second_click_late_to_arrive_still_pairs() {
    // The page's frame clock passes the gap before a queued press carrying an earlier time is handled.
    let mut r = Rig::new();
    r.click(200.0, 200.0);
    let up = r.t;
    r.pad.tick(up + 530.0);
    r.t = up + 480.0;
    r.down(200.0, 200.0);
    assert!(r.pad.chrome().latched);
}

#[test]
fn a_double_click_to_stop_is_a_stop() {
    let mut r = Rig::new();
    r.click(200.0, 200.0);
    r.click(200.0, 200.0);
    r.mv(260.0, 220.0);
    r.click(260.0, 220.0);
    assert!(!r.pad.chrome().latched, "the first click lifts the pen");
    r.click(260.0, 220.0);
    assert!(!r.pad.chrome().latched, "the second click does not put it down again");
    r.wait(1000.0);
    assert_eq!(r.items(), 1, "and leaves no dot");
    // After a pause a double click starts a new line; straight after a stop, so does one somewhere else.
    r.click(300.0, 300.0);
    r.down(300.0, 300.0);
    assert!(r.pad.chrome().latched);
    r.up(300.0, 300.0);
    r.mv(340.0, 300.0);
    r.click(340.0, 300.0);
    r.click(500.0, 100.0);
    r.down(500.0, 100.0);
    assert!(r.pad.chrome().latched, "a double click away from the stop latches at once");
}

#[test]
fn on_double_tap_lift_a_single_press_keeps_drawing() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"lift","on":"double_tap"}"#);
    r.click(200.0, 200.0);
    r.click(200.0, 200.0);
    r.mv(260.0, 220.0);
    r.click(260.0, 220.0);
    assert!(r.pad.chrome().latched);
    r.mv(320.0, 220.0);
    r.click(320.0, 220.0);
    r.click(320.0, 220.0);
    assert!(!r.pad.chrome().latched);
    assert_eq!(r.items(), 1);
    assert_eq!(r.pad.chrome().lift, LiftOn::DoubleTap);
}

#[test]
fn eraser_deletes_what_it_crosses_as_one_step() {
    let mut r = Rig::new();
    r.drag((100.0, 100.0), (300.0, 100.0));
    r.drag((100.0, 200.0), (300.0, 200.0));
    r.drag((100.0, 400.0), (300.0, 400.0));
    r.cmd(r#"{"do":"pick","tool":"eraser"}"#);
    r.pad.take_scene();
    r.down(200.0, 50.0);
    r.mv(200.0, 150.0);
    let hidden = r.pad.take_scene().draft.unwrap().hidden;
    assert_eq!(hidden.len(), 1, "hidden while erasing");
    r.mv(200.0, 250.0);
    r.up(200.0, 250.0);
    assert_eq!(r.items(), 1);
    let delta = r.pad.take_scene();
    assert_eq!(
        (delta.removes.len(), delta.upserts.len()),
        (2, 0),
        "the erased leave the scene, the kept is not resent"
    );
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(r.items(), 3, "one undo brings both back");
    let delta = r.pad.take_scene();
    assert_eq!((delta.removes.len(), delta.upserts.len()), (0, 2), "only what came back is sent");
}

#[test]
fn a_second_touch_turns_a_tap_into_a_pinch() {
    let mut r = Rig::new();
    r.pointer = Pointer::Touch;
    r.ev(Phase::Down, 1, 300.0, 300.0);
    r.ev(Phase::Down, 2, 500.0, 300.0);
    let before = r.pad.viewport().px_per_unit;
    let fx = r.ev(Phase::Move, 2, 700.0, 300.0);
    assert!(fx.view);
    let after = r.pad.viewport().px_per_unit;
    assert!((after / before - 2.0).abs() < 1e-9, "spread doubles the zoom");
    r.ev(Phase::Up, 2, 700.0, 300.0);
    r.ev(Phase::Move, 1, 320.0, 300.0);
    r.ev(Phase::Up, 1, 320.0, 300.0);
    r.wait(1000.0);
    assert_eq!(r.items(), 0, "a pinch draws nothing");
}

#[test]
fn a_drawn_line_survives_a_late_second_touch() {
    let mut r = Rig::new();
    r.pointer = Pointer::Touch;
    r.ev(Phase::Down, 1, 100.0, 100.0);
    r.ev(Phase::Move, 1, 200.0, 100.0);
    r.ev(Phase::Down, 2, 500.0, 300.0);
    assert_eq!(r.items(), 1, "kept, not dropped");
}

#[test]
fn the_palm_is_ignored_while_the_pen_draws() {
    let mut r = Rig::new();
    r.pointer = Pointer::Pen;
    r.ev(Phase::Down, 1, 100.0, 100.0);
    r.ev(Phase::Move, 1, 150.0, 100.0);
    r.pointer = Pointer::Touch;
    r.ev(Phase::Down, 9, 400.0, 400.0);
    r.ev(Phase::Move, 9, 420.0, 400.0);
    r.pointer = Pointer::Pen;
    r.ev(Phase::Move, 1, 200.0, 100.0);
    r.ev(Phase::Up, 1, 200.0, 100.0);
    assert_eq!(r.items(), 1);
    assert!((r.pad.viewport().px_per_unit - 96.0 / 25.4).abs() < 1e-12, "no zoom");
}

#[test]
fn the_hand_keeps_the_grabbed_point_under_the_pointer() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"pick","tool":"pan"}"#);
    let grabbed = r.pad.viewport().to_sheet(Point2::new(100.0, 100.0));
    r.down(100.0, 100.0);
    r.mv(180.0, 140.0);
    r.mv(260.0, 90.0);
    let shown = r.pad.viewport().to_screen(grabbed);
    assert!(shown.distance(Point2::new(260.0, 90.0)) < 1e-9);
    r.up(260.0, 90.0);
    assert_eq!(r.items(), 0);
}

#[test]
fn shift_draws_on_a_15_degree_ray() {
    let mut r = Rig::new();
    r.mods = Mods { shift: true, ..Mods::default() };
    r.drag((100.0, 100.0), (300.0, 108.0));
    let sheet = r.pad.book().sheet(r.pad.active_sheet()).unwrap();
    let Body::Stroke(s) = &sheet.live().next().unwrap().body else { panic!() };
    let y0 = s.samples[0].at.y;
    assert!(s.samples.iter().all(|p| (p.at.y - y0).abs() < 1e-9), "horizontal");
}

#[test]
fn groups_remember_the_last_used_entry() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"pick","tool":"brush"}"#);
    assert_eq!(r.pad.style().pen.medium, Medium::Brush);
    r.cmd(r#"{"do":"pick","tool":"pan"}"#);
    r.cmd(r#"{"do":"pick","tool":"draw"}"#);
    assert_eq!(r.pad.chrome().tool, "brush");
    r.cmd(r#"{"do":"pick","tool":"marker"}"#);
    let select = r.pad.chrome().groups.into_iter().find(|g| g.id == "select").unwrap();
    assert_eq!(select.last, "pan", "a group's key shows its last used entry");
    r.cmd(r#"{"do":"pick","tool":"pan"}"#);
    r.cmd(r#"{"do":"pick","tool":"draw"}"#);
    let chrome = r.pad.chrome();
    assert_eq!(chrome.tool, "marker");
    let draw = chrome.groups.iter().find(|g| g.name == "Draw").unwrap();
    assert_eq!(draw.last, "marker");
    assert_eq!(draw.entries.first().unwrap().id, "free", "positions never change with use");
    // The eraser's ways are a group of their own.
    r.cmd(r#"{"do":"pick","tool":"window_eraser"}"#);
    r.cmd(r#"{"do":"pick","tool":"draw"}"#);
    r.cmd(r#"{"do":"pick","tool":"erase"}"#);
    assert_eq!(r.pad.chrome().tool, "window_eraser");
    assert!(r.pad.command(Command::Pick { tool: "laser".into() }).is_err());
}

#[test]
fn picking_a_tool_keeps_a_pending_dot() {
    let mut r = Rig::new();
    r.click(200.0, 200.0);
    r.cmd(r#"{"do":"pick","tool":"pen"}"#);
    assert_eq!(r.items(), 1);
}

fn session(r: &mut Rig) {
    r.drag((100.0, 100.0), (300.0, 200.0));
    r.click(400.0, 400.0);
    r.wait(700.0);
    r.click(200.0, 300.0);
    r.click(200.0, 300.0);
    r.mv(250.0, 330.0);
    r.click(250.0, 330.0);
    r.cmd(r#"{"do":"pick","tool":"eraser"}"#);
    r.drag((390.0, 380.0), (410.0, 420.0));
    r.cmd(r#"{"do":"undo"}"#);
}

#[test]
fn a_session_replays_to_the_same_book() {
    let (mut a, mut b) = (Rig::new(), Rig::new());
    session(&mut a);
    session(&mut b);
    assert_eq!(a.items(), 3);
    assert_eq!(a.pad.book().to_json(), b.pad.book().to_json());
}

#[test]
fn a_saved_book_loads_into_a_fresh_pad() {
    let mut a = Rig::new();
    session(&mut a);
    let json = a.pad.book().to_json();
    let mut b = Rig::new();
    b.pad.command(Command::Load { book: json.clone() }).unwrap();
    let delta = b.pad.take_scene();
    assert!(delta.reset);
    assert_eq!(delta.upserts.len(), 3);
    assert_eq!(b.pad.book().to_json(), json);
    assert!(!b.pad.chrome().can_undo, "history starts empty");
    assert!(b.pad.command(Command::Load { book: "{".into() }).is_err());
    assert_eq!(b.pad.book().to_json(), json, "a refused load changes nothing");
}

#[test]
fn trace_sheets_stack_with_their_veil() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"new_sheet","kind":"trace","name":"Trace 1"}"#);
    let delta = r.pad.take_scene();
    let layers = delta.layers.unwrap();
    assert_eq!(layers.len(), 2);
    assert!(!layers[0].trace && layers[1].trace);
    let alpha = |l: &ludwig_sketchbook::scene::Layer| l.ground.tone.0 & 0xff;
    assert!(alpha(&layers[0]) == 0xff && alpha(&layers[1]) < 0xff, "paper is opaque, trace veils");
    r.drag((100.0, 100.0), (200.0, 100.0));
    let chrome = r.pad.chrome();
    assert_eq!(chrome.sheets.len(), 2);
    assert_eq!(&chrome.sheet, &chrome.sheets[1].id);
    assert_eq!(r.items(), 1);
    r.cmd(&format!(r#"{{"do":"select","sheet":"{}"}}"#, chrome.sheets[0].id));
    assert_eq!(r.items(), 0);
}

#[test]
fn full_screen_keeps_the_keys_and_presenting_hides_them_and_escape_leaves_each_before_the_tool() {
    let mut r = Rig::new();
    let keys = r.pad.chrome().keys;
    let bound = |id: &str| keys.iter().filter(|k| k.id == id).map(|k| k.chord.clone()).collect::<Vec<_>>();
    assert_eq!((bound("full_screen"), bound("zoom_fit")), (vec!["f".to_string()], vec!["primary+0".to_string()]));
    assert!(!r.pad.chrome().full, "a session opens with its keys");
    r.cmd(r#"{"do":"run","id":"pencil"}"#);
    r.cmd(r#"{"do":"run","id":"full_screen"}"#);
    let c = r.pad.chrome();
    assert!(c.full && !c.presenting, "full screen keeps its keys (V130)");
    r.cmd(r#"{"do":"run","id":"present"}"#);
    assert!(r.pad.chrome().presenting, "the sheet alone");
    r.cmd(r#"{"do":"cancel"}"#);
    let c = r.pad.chrome();
    assert!(c.full && !c.presenting, "Escape brings the keys back first");
    r.cmd(r#"{"do":"cancel"}"#);
    let c = r.pad.chrome();
    assert_eq!((c.full, c.current), (false, "pencil"), "Escape leaves full screen and keeps the pencil in hand");
    r.cmd(r#"{"do":"run","id":"full_screen"}"#);
    r.cmd(r#"{"do":"run","id":"full_screen"}"#);
    assert!(!r.pad.chrome().full, "F again leaves it");
    let kept = ludwig_book::json::to_string(&r.pad.chrome().prefs);
    assert!(!kept.contains("full") && !kept.contains("present"), "not kept for the next session");
}

#[test]
fn a_press_that_wakes_resting_keys_draws_nothing_and_on_touch_only_a_press_on_a_key_wakes_them() {
    for (pointer, resting, wakes) in [
        (Pointer::Mouse, Resting::Near, true),
        (Pointer::Pen, Resting::Near, true),
        (Pointer::Touch, Resting::Near, false), // the hand rests near the keys: a touch there draws
        (Pointer::Touch, Resting::On, true),
        (Pointer::Mouse, Resting::On, true),
        (Pointer::Touch, Resting::Clear, false),
    ] {
        let mut r = Rig::new();
        r.pointer = pointer;
        r.resting = resting;
        let fx = r.down(100.0, 100.0);
        assert!(r.resting == Resting::Clear, "the rig sends where a press lands with the press only");
        for i in 1..=10 {
            r.mv(100.0 + 20.0 * f64::from(i), 100.0);
        }
        r.up(300.0, 100.0);
        r.settle();
        assert_eq!(fx.wake, wakes, "{pointer:?} {resting:?}: whether the press wakes the keys");
        assert_eq!(
            r.items(),
            usize::from(!wakes),
            "{pointer:?} {resting:?}: a waking press and its moves draw nothing"
        );
        r.drag((100.0, 200.0), (300.0, 200.0));
        assert_eq!(r.items(), usize::from(!wakes) + 1, "{pointer:?} {resting:?}: the next press draws");
    }
}
