//! Size and opacity by Alt + drag on the paper, and Shift with [ ] for the opacity (C2).

use crate::rig::Rig;
use ludwig_book::model::{Opacity, Size};
use ludwig_book::paint::Geom;

fn alt_drag(r: &mut Rig, from: (f64, f64), to: (f64, f64)) {
    r.mods.alt = true;
    r.drag(from, to);
    r.mods.alt = false;
    r.settle();
}

fn percent(r: &Rig) -> u32 {
    (r.pad.style().pen.opacity.fraction() * 100.0).round() as u32
}

#[test]
fn right_makes_the_line_larger_a_stop_each_24_px_and_left_smaller_drawing_nothing() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"pick","tool":"brush"}"#);
    let start = r.pad.style().pen.size;
    alt_drag(&mut r, (300.0, 300.0), (348.0, 302.0));
    assert_eq!(r.pad.style().pen.size, start.step(true).step(true), "two stops up");
    assert_eq!(r.items(), 0, "the drag drew nothing");
    alt_drag(&mut r, (300.0, 300.0), (204.0, 300.0));
    assert_eq!(r.pad.style().pen.size, start.step(false).step(false));
    alt_drag(&mut r, (300.0, 300.0), (2000.0, 300.0));
    assert_eq!(r.pad.style().pen.size, Size::LADDER[Size::LADDER.len() - 1], "the ladder's end holds");
    r.drag((300.0, 300.0), (400.0, 320.0));
    assert_eq!(r.items(), 1, "without Alt the brush draws");
}

#[test]
fn between_two_stops_the_drag_takes_every_size_and_shift_makes_it_ten_times_finer() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"pick","tool":"brush"}"#);
    alt_drag(&mut r, (300.0, 300.0), (318.0, 301.0));
    assert_eq!(r.pad.style().pen.size.factor(), 1.142, "three quarters of a stop in 18 px");
    r.cmd(r#"{"do":"style","size":1}"#);
    r.mods.shift = true;
    alt_drag(&mut r, (300.0, 300.0), (480.0, 301.0));
    r.mods.shift = false;
    assert_eq!(r.pad.style().pen.size.factor(), 1.142, "and in 180 px with Shift");
    assert_eq!(r.items(), 0);
}

#[test]
fn down_makes_it_more_opaque_and_one_drag_changes_one_value() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"pick","tool":"pen"}"#);
    r.cmd(r#"{"do":"style","opacity":0.5}"#);
    let size = r.pad.style().pen.size;
    alt_drag(&mut r, (300.0, 200.0), (302.0, 300.0));
    assert_eq!(percent(&r), 75, "100 px down is a quarter more");
    assert_eq!(r.pad.style().pen.size, size, "the size stays");
    alt_drag(&mut r, (300.0, 400.0), (300.0, 0.0));
    assert_eq!(percent(&r), 10, "the faintest holds");
    // The first clear movement decides: right, then far down, changes the size only.
    r.mods.alt = true;
    r.down(300.0, 300.0);
    r.mv(330.0, 302.0);
    r.mv(330.0, 500.0);
    r.up(330.0, 500.0);
    r.mods.alt = false;
    assert_eq!(percent(&r), 10);
    assert_ne!(r.pad.style().pen.size, size);
}

#[test]
fn a_diagonal_changes_neither() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"pick","tool":"pen"}"#);
    let before = r.pad.style();
    alt_drag(&mut r, (300.0, 300.0), (400.0, 400.0));
    assert_eq!(r.pad.style(), before);
}

#[test]
fn esc_puts_the_values_back_and_the_rest_of_the_contact_draws_nothing() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"pick","tool":"brush"}"#);
    let before = r.pad.style();
    r.mods.alt = true;
    r.down(300.0, 300.0);
    r.mv(400.0, 300.0);
    assert_ne!(r.pad.style(), before, "the drag shows its value as it goes");
    r.cmd(r#"{"do":"cancel"}"#);
    assert_eq!(r.pad.style(), before);
    r.mv(500.0, 300.0);
    r.up(500.0, 300.0);
    r.mods.alt = false;
    r.settle();
    assert_eq!((r.pad.style(), r.items()), (before, 0));
    assert_eq!(r.pad.chrome().tool, "brush", "Esc ended the drag, not the tool");
}

#[test]
fn the_drag_shows_the_line_at_its_size_and_the_values_beside_the_pointer() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"pick","tool":"marker"}"#);
    r.pad.take_scene();
    r.mods.alt = true;
    r.down(300.0, 300.0);
    r.mv(324.0, 300.0);
    let draft = r.pad.take_scene().draft.expect("a draft");
    assert!(draft.parts.iter().any(|p| matches!(p.geom, Geom::Dots { .. })), "the line's spot");
    let text = draft.parts.iter().find_map(|p| match &p.geom {
        Geom::Text { text, .. } => Some(text.clone()),
        _ => None,
    });
    assert!(text.is_some_and(|t| t.ends_with(" mm  100 %")), "size and opacity read");
    r.up(324.0, 300.0);
    let draft = r.pad.take_scene().draft.expect("cleared");
    assert!(draft.parts.is_empty());
}

#[test]
fn the_circle_eraser_takes_its_radius_and_select_keeps_alt_for_copies() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"pick","tool":"circle_eraser"}"#);
    let radius = r.pad.style().radius;
    alt_drag(&mut r, (300.0, 300.0), (324.0, 300.0));
    assert_eq!(r.pad.style().radius, radius.step(true));
    r.cmd(r#"{"do":"pick","tool":"pencil"}"#);
    r.drag((300.0, 300.0), (400.0, 320.0));
    r.settle();
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    r.click(350.0, 310.0);
    r.settle();
    alt_drag(&mut r, (350.0, 310.0), (350.0, 410.0));
    assert_eq!(r.items(), 2, "Alt + drag in select copies");
}

#[test]
fn shift_with_the_brackets_steps_the_opacity_by_tenths() {
    let mut r = Rig::new();
    let keys = r.pad.chrome().keys;
    for (chord, id) in [("{", "fainter"), ("}", "stronger")] {
        assert!(keys.iter().any(|k| k.chord == chord && k.id == id && k.canvas), "{chord} runs {id}");
    }
    r.cmd(r#"{"do":"pick","tool":"pen"}"#);
    r.cmd(r#"{"do":"run","id":"fainter"}"#);
    assert_eq!(percent(&r), 90);
    r.cmd(r#"{"do":"style","opacity":0.55}"#);
    r.cmd(r#"{"do":"run","id":"stronger"}"#);
    assert_eq!(percent(&r), 60, "to the next tenth up");
    r.cmd(r#"{"do":"style","opacity":0.1}"#);
    r.cmd(r#"{"do":"run","id":"fainter"}"#);
    assert_eq!(r.pad.style().pen.opacity, Opacity::new(0.1).unwrap(), "the faintest holds");
}
