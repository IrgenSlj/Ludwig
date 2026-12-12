//! The pad replayed from recorded input: what reaches the book and the scene.

use ludwig_sketchbook::V2;
use ludwig_sketchbook::gesture::{Button, Mods, Phase, PointerInput};
use ludwig_sketchbook::model::{Body, Medium};
use ludwig_sketchbook::pad::{Command, Config, Effects, Pad};
use ludwig_sketchbook::taps::{LiftOn, Pointer};

/// A pad on an 800×600 canvas with a clock that only moves forward.
struct Rig {
    pad: Pad,
    t: f64,
    pointer: Pointer,
    mods: Mods,
}

impl Rig {
    fn new() -> Self {
        let mut pad = Pad::new(Config { project: "test".into(), seed: 7, epoch_ms: 1.0e12 });
        pad.command(Command::Resize { width: 800.0, height: 600.0 }).unwrap();
        pad.take_scene();
        Self { pad, t: 1000.0, pointer: Pointer::Mouse, mods: Mods::default() }
    }

    fn ev(&mut self, phase: Phase, id: u32, x: f64, y: f64) -> Effects {
        self.t += 16.0;
        let e = PointerInput {
            phase,
            pointer: self.pointer,
            id,
            button: Button::Primary,
            at: V2::new(x, y),
            pressure: 0.5,
            tilt_deg: 0.0,
            t_ms: self.t,
            mods: self.mods,
        };
        self.pad.handle(&e)
    }
    fn down(&mut self, x: f64, y: f64) -> Effects {
        self.ev(Phase::Down, 1, x, y)
    }
    fn mv(&mut self, x: f64, y: f64) -> Effects {
        self.ev(Phase::Move, 1, x, y)
    }
    fn up(&mut self, x: f64, y: f64) -> Effects {
        self.ev(Phase::Up, 1, x, y)
    }
    fn drag(&mut self, from: (f64, f64), to: (f64, f64)) {
        self.down(from.0, from.1);
        for i in 1..=10 {
            let k = f64::from(i) / 10.0;
            self.mv(from.0 + (to.0 - from.0) * k, from.1 + (to.1 - from.1) * k);
        }
        self.up(to.0, to.1);
    }
    fn click(&mut self, x: f64, y: f64) {
        self.down(x, y);
        self.up(x, y);
    }
    fn wait(&mut self, ms: f64) -> Effects {
        self.t += ms;
        self.pad.tick(self.t)
    }
    fn cmd(&mut self, json: &str) -> Effects {
        self.pad.command(serde_json::from_str(json).unwrap()).unwrap()
    }
    fn items(&self) -> usize {
        self.pad.book().sheet(self.pad.active_sheet()).unwrap().live().count()
    }
}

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
    let fx = r.wait(600.0);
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
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(r.items(), 3, "one undo brings both back");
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
    r.cmd(r#"{"do":"pick","tool":"hand"}"#);
    let grabbed = r.pad.viewport().to_sheet(V2::new(100.0, 100.0));
    r.down(100.0, 100.0);
    r.mv(180.0, 140.0);
    r.mv(260.0, 90.0);
    let shown = r.pad.viewport().to_screen(grabbed);
    assert!(shown.dist(V2::new(260.0, 90.0)) < 1e-9);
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
    assert_eq!(r.pad.style().medium, Medium::Brush);
    r.cmd(r#"{"do":"pick","tool":"hand"}"#);
    r.cmd(r#"{"do":"pick","tool":"draw"}"#);
    assert_eq!(r.pad.chrome().tool, "brush");
    r.cmd(r#"{"do":"pick","tool":"eraser"}"#);
    r.cmd(r#"{"do":"pick","tool":"sketch"}"#);
    assert_eq!(r.pad.chrome().tool, "hand");
    r.cmd(r#"{"do":"pick","tool":"Draw"}"#);
    let chrome = r.pad.chrome();
    assert_eq!(chrome.tool, "eraser");
    let draw = chrome.groups.iter().find(|g| g.name == "Draw").unwrap();
    assert_eq!(draw.last, "eraser");
    assert_eq!(draw.entries.first().unwrap().id, "pencil", "positions never change with use");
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
    assert!(!layers[0].trace && layers[1].trace && layers[1].veil > 0.0);
    r.drag((100.0, 100.0), (200.0, 100.0));
    let chrome = r.pad.chrome();
    assert_eq!(chrome.sheets.len(), 2);
    assert_eq!(&chrome.sheet, &chrome.sheets[1].id);
    assert_eq!(r.items(), 1);
    r.cmd(&format!(r#"{{"do":"select","sheet":"{}"}}"#, chrome.sheets[0].id));
    assert_eq!(r.items(), 0);
}
