//! Size and opacity by Alt + drag on the paper, and Shift with [ ] for the opacity (C2).

use crate::rig::Rig;
use ludwig_book::model::Stroke;
use ludwig_book::model::{Body, Opacity, Size};
use ludwig_book::paint::Geom;
use ludwig_sketchbook::gesture::Button;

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

#[test]
fn the_right_button_tunes_as_the_first_does_and_opens_no_window() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"pick","tool":"brush"}"#);
    let start = r.pad.style().pen.size;
    r.mods.alt = true;
    r.button = Button::Secondary;
    r.drag((300.0, 300.0), (348.0, 302.0));
    r.button = Button::Primary;
    r.mods.alt = false;
    r.settle();
    assert_eq!(r.pad.style().pen.size, start.step(true).step(true), "two stops up");
    assert_eq!((r.items(), r.pad.chrome().tool), (0, "brush"), "it drew nothing and ended nothing");
}

#[test]
fn alt_and_a_click_take_the_colour_under_it_and_leave_the_size() {
    let mut r = Rig::new();
    r.cmd(r##"{"do":"pick","tool":"marker"}"##);
    r.cmd(r##"{"do":"style","colour":"#aa3311","size":2}"##);
    r.drag((300.0, 300.0), (500.0, 300.0));
    r.settle();
    r.cmd(r#"{"do":"pick","tool":"pen"}"#);
    r.cmd(r##"{"do":"style","colour":"#112233","size":1}"##);
    let before = r.pad.style().pen;
    r.mods.alt = true;
    r.click(400.0, 300.0);
    r.mods.alt = false;
    r.settle();
    let pen = r.pad.style().pen;
    assert_eq!(pen.colour, ludwig_book::pen::Colour::parse("#aa3311"));
    assert_eq!((pen.size, pen.medium, r.items()), (before.size, before.medium, 1), "the colour alone, and no dot");
    r.mods.alt = true;
    r.click(400.0, 600.0);
    r.mods.alt = false;
    r.settle();
    assert_eq!(r.pad.style().pen, pen, "on bare paper nothing changes");
}

#[test]
fn two_digits_typed_fast_are_one_percent() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"pick","tool":"pen"}"#);
    r.wait(16.0);
    let digit = |r: &mut Rig, d: char| r.cmd(&format!(r#"{{"do":"run","id":"opacity","key":"{d}"}}"#));
    digit(&mut r, '4');
    assert_eq!(percent(&r), 40);
    r.wait(200.0);
    digit(&mut r, '5');
    assert_eq!(percent(&r), 45, "the second came at once");
    digit(&mut r, '7');
    assert_eq!(percent(&r), 70, "a third begins anew");
    r.wait(1000.0);
    digit(&mut r, '2');
    assert_eq!(percent(&r), 20, "a slow one too");
    r.wait(1000.0);
    digit(&mut r, '0');
    assert_eq!(percent(&r), 100);
    digit(&mut r, '4');
    assert_eq!(percent(&r), 10, "nothing is fainter than a tenth");
}

fn strokes(r: &Rig) -> Vec<Stroke> {
    let sheet = r.pad.book().sheet(r.pad.active_sheet()).unwrap();
    let stroke = |i: &ludwig_book::model::Item| if let Body::Stroke(s) = &i.body { Some(s.clone()) } else { None };
    sheet.live().filter_map(stroke).collect()
}

/// How much a stroke drawn now is steadied.
fn steadied(r: &mut Rig) -> Option<u32> {
    r.drag((100.0, 100.0), (200.0, 120.0));
    r.settle();
    strokes(r).last().unwrap().stabilization
}

#[test]
fn alt_and_digits_set_how_much_strokes_are_steadied_and_not_the_opacity() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"pick","tool":"pen"}"#);
    let keys = r.pad.chrome().keys;
    for (chord, id) in [
        ("alt+4", "steadiness"),
        (",", "medium_before"),
        (".", "next_medium"),
        ("<", "first_medium"),
        (">", "last_medium"),
    ] {
        assert!(keys.iter().any(|k| k.chord == chord && k.id == id && k.canvas), "{chord} runs {id}");
    }
    r.cmd(r#"{"do":"run","id":"steadiness","key":"alt+3"}"#);
    r.cmd(r#"{"do":"run","id":"steadiness","key":"alt+5"}"#);
    assert_eq!(steadied(&mut r), Some(35));
    r.cmd(r#"{"do":"run","id":"opacity","key":"5"}"#);
    assert_eq!((percent(&r), steadied(&mut r)), (50, Some(35)), "a digit for another value joins none");
}

#[test]
fn comma_and_point_go_through_the_drawing_tools_and_round() {
    let mut r = Rig::new();
    assert_eq!(r.pad.chrome().tool, "pencil", "the first tool in hand");
    let run = |r: &mut Rig, id: &str| {
        r.cmd(&format!(r#"{{"do":"run","id":"{id}"}}"#));
        r.pad.chrome().tool
    };
    let next = run(&mut r, "next_medium");
    assert_ne!(next, "pencil");
    assert_eq!(run(&mut r, "medium_before"), "pencil");
    let last = run(&mut r, "last_medium");
    assert_eq!(run(&mut r, "next_medium"), "pencil", "past the last comes the first");
    assert_eq!(run(&mut r, "medium_before"), last);
    assert_eq!(run(&mut r, "first_medium"), "pencil");
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    assert_eq!(run(&mut r, "next_medium"), "pencil", "from a tool that draws nothing the first comes");
}

#[test]
fn shift_and_a_click_draw_straight_from_where_the_last_stroke_ended() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"pick","tool":"pen"}"#);
    r.mods.shift = true;
    r.click(200.0, 200.0);
    r.mods.shift = false;
    r.settle();
    assert_eq!(r.items(), 1, "with no stroke before it a click is a dot");
    r.drag((300.0, 300.0), (400.0, 340.0));
    r.settle();
    r.mods.shift = true;
    r.click(600.0, 500.0);
    r.click(700.0, 300.0);
    r.mods.shift = false;
    r.settle();
    assert_eq!(r.items(), 4, "two clicks, two lines");
    let strokes: Vec<_> = strokes(&r).into_iter().map(|s| s.samples).collect();
    let ends = |n: usize| (strokes[n].first().unwrap().at, strokes[n].last().unwrap().at);
    for n in [2, 3] {
        assert!(ends(n).0.distance(ends(n - 1).1) < 0.5, "it starts where the one before ended");
        let (a, b) = ends(n);
        let off = |p: ludwig_sketchbook::Point2| ((b - a).cross(p - a) / a.distance(b)).abs();
        assert!(strokes[n].iter().all(|s| off(s.at) < 0.1), "and is straight");
    }
    r.cmd(r#"{"do":"run","id":"undo"}"#);
    assert_eq!(r.items(), 3, "each is one step back");
}

#[test]
fn the_painters_keys_go_off_by_their_setting() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"typed","text":"set painter's keys off"}"#);
    r.cmd(r#"{"do":"pick","tool":"pen"}"#);
    r.drag((300.0, 300.0), (400.0, 340.0));
    r.settle();
    r.mods.shift = true;
    r.click(600.0, 500.0);
    r.mods.shift = false;
    r.settle();
    let dot = &strokes(&r)[1].samples;
    assert!(dot.first().unwrap().at.distance(dot.last().unwrap().at) < 1.0, "a dot, as ever");
    r.cmd(r#"{"do":"run","id":"opacity","key":"4"}"#);
    r.cmd(r#"{"do":"run","id":"opacity","key":"5"}"#);
    assert_eq!(percent(&r), 50, "each digit stands alone");
}
