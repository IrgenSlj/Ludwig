//! The tools replayed through the pad: polyline, fill, pens with dashes and colours, Enter and Escape.
#![allow(clippy::disallowed_methods)] // tests never reach the page modules: the standard sorts are fine here

use crate::rig::Rig;
use ludwig_book::hatch::Pattern;
use ludwig_book::json;
use ludwig_book::model::{Body, Fill, Item};
use ludwig_book::paint::Geom;
use ludwig_book::pen::{Colour, Dash, Size};
use ludwig_sketchbook::gesture::Mods;
use ludwig_sketchbook::pad::Command;
use ludwig_sketchbook::taps::Pointer;
use ludwig_sketchbook::tool::catalogue::Control;

fn live(r: &Rig) -> Vec<Item> {
    r.pad.book().sheet(r.pad.active_sheet()).unwrap().live().cloned().collect()
}

/// Taps one vertex, letting its series settle so the next tap starts a new one.
fn vertex(r: &mut Rig, x: f64, y: f64) {
    r.click(x, y);
    r.settle();
}

fn square(r: &mut Rig, x: f64, y: f64, s: f64) {
    vertex(r, x, y);
    vertex(r, x + s, y);
    vertex(r, x + s, y + s);
    // The last vertex is tapped three times: it is placed, and the line ends closed.
    for _ in 0..3 {
        r.click(x, y + s);
    }
    r.settle();
}

#[test]
fn a_polyline_takes_a_vertex_per_tap_and_a_double_tap_ends_it() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"pick","tool":"line"}"#);
    vertex(&mut r, 100.0, 100.0);
    vertex(&mut r, 300.0, 100.0);
    assert!(live(&r).is_empty(), "nothing kept while the line is open");
    r.click(300.0, 250.0);
    r.click(300.0, 250.0);
    assert!(!r.pad.chrome().latched, "a polyline reads double taps itself");
    r.settle();
    let items = live(&r);
    let [item] = items.as_slice() else { panic!("one line, got {}", items.len()) };
    let Body::Line(l) = &item.body else { panic!("a line") };
    assert_eq!(l.vertices.len(), 3);
    assert!(!l.closed);
}

#[test]
fn undo_takes_back_the_last_vertex_and_the_line_goes_on() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"pick","tool":"line"}"#);
    for (x, y) in [(100.0, 100.0), (300.0, 100.0), (300.0, 250.0)] {
        vertex(&mut r, x, y);
    }
    assert!(r.pad.chrome().can_undo, "on an empty sheet too");
    r.cmd(r#"{"do":"undo"}"#);
    vertex(&mut r, 450.0, 300.0);
    r.cmd(r#"{"do":"finish"}"#);
    let line = |r: &Rig| {
        let items = live(r);
        let [item] = items.as_slice() else { panic!("one line, got {}", items.len()) };
        let Body::Line(l) = &item.body else { panic!("a line") };
        l.vertices
            .iter()
            .map(|v| r.pad.viewport().to_screen(*v))
            .map(|v| (v.x.round(), v.y.round()))
            .collect::<Vec<_>>()
    };
    assert_eq!(line(&r), [(100.0, 100.0), (300.0, 100.0), (450.0, 300.0)]);
    vertex(&mut r, 100.0, 400.0);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(line(&r).len(), 3, "the first vertex goes, and the line before stays");
    r.cmd(r#"{"do":"undo"}"#);
    assert!(live(&r).is_empty());
}

#[test]
fn a_triple_tap_closes_and_a_drag_adds_an_end_vertex() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"pick","tool":"line"}"#);
    vertex(&mut r, 100.0, 100.0);
    r.drag((300.0, 100.0), (300.0, 300.0));
    for _ in 0..3 {
        r.click(100.0, 300.0);
    }
    r.settle();
    let items = live(&r);
    let Body::Line(l) = &items[0].body else { panic!("a line") };
    assert!(l.closed);
    assert_eq!(l.vertices.len(), 4, "start, drag start, drag end, last tap");
}

#[test]
fn enter_and_escape_keep_the_line_and_escape_drops_a_first_point() {
    let mut r = Rig::new();
    for (end, kept) in [("cancel", 1), ("finish", 2)] {
        r.cmd(r#"{"do":"pick","tool":"line"}"#);
        vertex(&mut r, 100.0, 100.0 * f64::from(kept));
        vertex(&mut r, 200.0, 100.0 * f64::from(kept));
        r.cmd(&format!(r#"{{"do":"{end}"}}"#));
        assert_eq!(live(&r).len(), usize::try_from(kept).unwrap(), "{end}");
    }
    r.cmd(r#"{"do":"pick","tool":"line"}"#);
    vertex(&mut r, 100.0, 300.0);
    r.cmd(r#"{"do":"cancel"}"#);
    assert_eq!(live(&r).len(), 2, "one point is no line");
}

#[test]
fn shift_snaps_the_next_segment_from_the_last_vertex() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"pick","tool":"line"}"#);
    vertex(&mut r, 100.0, 100.0);
    r.mods = Mods { shift: true, ..Mods::default() };
    vertex(&mut r, 300.0, 104.0);
    r.mods = Mods::default();
    r.cmd(r#"{"do":"finish"}"#);
    let Body::Line(l) = &live(&r)[0].body else { panic!("a line") };
    assert!((l.vertices[1].y - l.vertices[0].y).abs() < 1e-9, "horizontal from the anchor: {:?}", l.vertices);
}

#[test]
fn a_tap_fills_the_smallest_closed_region_around_it_with_holes() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"pick","tool":"line"}"#);
    square(&mut r, 100.0, 100.0, 300.0);
    square(&mut r, 200.0, 200.0, 50.0);
    assert_eq!(live(&r).len(), 2);
    r.cmd(r#"{"do":"pick","tool":"hatch"}"#);
    r.cmd(r#"{"do":"style","pattern":"solid"}"#);
    vertex(&mut r, 150.0, 150.0);
    let items = live(&r);
    let Body::Hatch(f) = &items[2].body else { panic!("a hatch") };
    assert_eq!(f.fill, Fill::Pattern(Pattern::Solid), "the pattern is a value");
    assert_eq!(f.boundary.len(), 4);
    assert_eq!(f.holes.len(), 1, "the inner square is cut out");
    // Inside the inner square the inner one is the region.
    vertex(&mut r, 220.0, 220.0);
    let Body::Hatch(inner) = &live(&r)[3].body else { panic!("a hatch") };
    assert!(inner.holes.is_empty());
    // Outside every closed line there is nothing to fill.
    vertex(&mut r, 700.0, 500.0);
    assert_eq!(live(&r).len(), 4);
}

#[test]
fn a_drag_with_the_fill_tool_lays_a_lasso() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"pick","tool":"hatch"}"#);
    r.down(100.0, 100.0);
    for (x, y) in [(300.0, 100.0), (300.0, 300.0), (100.0, 300.0)] {
        r.mv(x, y);
    }
    r.up(100.0, 300.0);
    let Body::Hatch(f) = &live(&r)[0].body else { panic!("a hatch") };
    assert_eq!(f.fill, Fill::Pattern(Pattern::Lines45));
    assert_eq!(f.boundary.len(), 4);
}

#[test]
fn the_pen_carries_dash_and_colour_into_new_marks() {
    let mut r = Rig::new();
    r.cmd(r##"{"do":"style","dash":"dash_dot","colour":"#a84a2c","size":"bold"}"##);
    r.drag((100.0, 100.0), (400.0, 100.0));
    let item = &live(&r)[0];
    assert_eq!(item.dash, Dash::DashDot);
    assert_eq!(item.colour, Some(Colour(0xa8_4a2c)));
    assert_eq!(r.pad.chrome().ink, "#a84a2c", "the chrome shows the colour marks take");
    r.cmd(r#"{"do":"style","colour":"medium"}"#);
    assert_eq!(r.pad.style().pen.colour, None);
    assert_eq!(r.pad.chrome().ink, "#4f5358", "the pencil's own graphite");
    // One pencil for every colour: the colour is a value and stays when the medium changes.
    r.cmd(r##"{"do":"style","colour":"#2b4c8c"}"##);
    r.cmd(r#"{"do":"pick","tool":"pen"}"#);
    assert_eq!(r.pad.style().pen.colour, Some(Colour(0x2b_4c8c)));
    assert_eq!(r.pad.style().pen.dash, Dash::DashDot, "the dash stays with the pen");
}

#[test]
fn the_chrome_shows_only_the_controls_the_tool_reads() {
    let mut r = Rig::new();
    let names = |r: &Rig| json::to_string(r.pad.chrome().controls);
    assert_eq!(names(&r), r#"["size","opacity","dash","colour"]"#);
    r.cmd(r#"{"do":"pick","tool":"hatch"}"#);
    assert_eq!(names(&r), r#"["pattern","size","opacity","colour","outline"]"#);
    r.cmd(r#"{"do":"pick","tool":"pan"}"#);
    assert_eq!(names(&r), "[]");
    assert!(r.pad.chrome().palette.iter().all(|s| s.colour.len() == 7 && s.colour.starts_with('#')));
}

#[test]
fn a_double_tap_latches_the_eraser_too() {
    let mut r = Rig::new();
    r.drag((100.0, 300.0), (500.0, 300.0));
    r.cmd(r#"{"do":"pick","tool":"eraser"}"#);
    r.click(300.0, 200.0);
    r.down(300.0, 200.0);
    assert!(r.pad.chrome().latched);
    r.up(300.0, 200.0);
    // Hovering across the stroke with the pen down erases it; the next press lifts the pen.
    for y in [250.0, 300.0, 350.0] {
        r.mv(300.0, y);
    }
    r.click(300.0, 400.0);
    assert!(!r.pad.chrome().latched);
    r.settle();
    assert!(live(&r).is_empty(), "erased");
}

#[test]
fn the_eraser_shows_a_rubber_block_where_it_hovers_and_a_touch_leaves_none() {
    let filled = |r: &mut Rig| {
        let draft = r.pad.take_scene().draft.unwrap_or_default();
        draft.parts.iter().filter(|p| matches!(p.geom, Geom::Ink(_))).count()
    };
    let mut r = Rig::new();
    r.cmd(r#"{"do":"pick","tool":"eraser"}"#);
    r.pad.take_scene();
    r.mv(300.0, 200.0);
    assert_eq!(filled(&mut r), 2, "the rubber and its sleeve");
    r.cmd(r#"{"do":"pick","tool":"window_eraser"}"#);
    r.pad.take_scene();
    r.mv(310.0, 200.0);
    assert_eq!(filled(&mut r), 0, "the window eraser shows only its window");

    r.cmd(r#"{"do":"pick","tool":"circle_eraser"}"#);
    r.pointer = Pointer::Touch;
    r.down(300.0, 300.0);
    r.mv(360.0, 300.0);
    assert_eq!(filled(&mut r), 2, "under the finger while it erases");
    r.up(360.0, 300.0);
    let draft = r.pad.take_scene().draft.unwrap_or_default();
    assert!(draft.parts.is_empty(), "nothing stays where the finger lifted");
}

/// The x extents of the live strokes and lines, sorted, in sheet units.
fn spans(r: &Rig) -> Vec<(f64, f64)> {
    let mut out: Vec<(f64, f64)> = live(r)
        .iter()
        .map(|i| {
            let xs: Vec<f64> = match &i.body {
                Body::Stroke(s) => s.samples.iter().map(|s| i.place.apply(s.at).x).collect(),
                Body::Line(l) => l.vertices.iter().map(|&v| i.place.apply(v).x).collect(),
                _ => Vec::new(),
            };
            (xs.iter().cloned().fold(f64::MAX, f64::min), xs.iter().cloned().fold(f64::MIN, f64::max))
        })
        .collect();
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

#[test]
fn the_window_eraser_never_takes_ink_outside_the_window() {
    let mut r = Rig::new();
    r.drag((100.0, 300.0), (500.0, 300.0));
    r.cmd(r#"{"do":"pick","tool":"line"}"#);
    square(&mut r, 260.0, 380.0, 40.0);
    assert_eq!(live(&r).len(), 2);
    let before = spans(&r);
    // From another way of the same command: the picked way is the one in hand.
    r.cmd(r#"{"do":"pick","tool":"circle_eraser"}"#);
    r.cmd(r#"{"do":"pick","tool":"window_eraser"}"#);
    r.drag((250.0, 250.0), (350.0, 450.0));
    assert_eq!(spans(&r), before[..1], "dragged right: the square inside goes, the stroke across stays whole");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(spans(&r), before, "one gesture, one undo step");
    // Dragged left: the ink inside goes, the stroke across is cut at the window's edge and both ends stay.
    r.drag((350.0, 250.0), (250.0, 450.0));
    let after = spans(&r);
    assert_eq!(after.len(), 2, "{after:?}");
    assert_eq!((after[0].0, after[1].1), (before[0].0, before[0].1), "the ends outside are kept");
    let (gap, whole) = (after[1].0 - after[0].1, before[0].1 - before[0].0);
    assert!(gap > 0.2 * whole && gap < 0.3 * whole, "a gap the window's width, a quarter of the stroke: {after:?}");
}

#[test]
fn the_circle_eraser_cuts_what_its_path_covers() {
    let mut r = Rig::new();
    r.drag((100.0, 300.0), (500.0, 300.0));
    r.cmd(r#"{"do":"pick","tool":"circle_eraser"}"#);
    assert_eq!(json::to_string(r.pad.chrome().controls), r#"["radius"]"#);
    r.drag((300.0, 200.0), (300.0, 400.0));
    let after = spans(&r);
    assert_eq!(after.len(), 2, "{after:?}");
    let gap = after[1].0 - after[0].1;
    assert!(gap > 0.0, "a gap where the circle passed");
    // A larger circle leaves a wider gap.
    r.cmd(r#"{"do":"undo"}"#);
    r.cmd(r#"{"do":"style","radius":4}"#);
    r.drag((300.0, 200.0), (300.0, 400.0));
    let wide = spans(&r);
    assert!(wide[1].0 - wide[0].1 > gap * 3.0, "{wide:?}");
}

#[test]
fn a_size_is_any_number_on_the_wheel_and_reads_as_what_it_draws_on_the_paper() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"pick","tool":"pen"}"#);
    r.cmd(r#"{"do":"style","size":2.378}"#);
    r.drag((100.0, 300.0), (500.0, 300.0));
    assert_eq!(live(&r)[0].size, Size::LADDER[17]);
    let w = r.pad.chrome().wheel.unwrap();
    assert_eq!((w.control, w.stops.len(), w.default), (Control::Size, 29, Size::MEDIUM));
    assert!(w.px > 2.0 && w.px < 5.0, "the pen's line at 2.4 times, {} px", w.px);
    // Zoomed in twice as close, the same nib lands half as wide on the paper.
    r.cmd(r#"{"do":"zoom","k":2}"#);
    let closer = r.pad.chrome().wheel.unwrap();
    assert_eq!(closer.px, w.px);
    assert!((closer.mm * 2.0 - w.mm).abs() < 1e-12);
    // Text reads as its letters, the circle eraser as its circle; the hand reads no size.
    r.cmd(r#"{"do":"pick","tool":"text"}"#);
    assert!(r.pad.chrome().wheel.unwrap().px > 18.0, "bigger than medium letters");
    r.cmd(r#"{"do":"pick","tool":"circle_eraser"}"#);
    assert_eq!(r.pad.chrome().wheel.map(|w| (w.control, w.px)), Some((Control::Radius, 24.0)));
    r.cmd(r#"{"do":"pick","tool":"pan"}"#);
    assert_eq!(r.pad.chrome().wheel, None);
    assert!(json::from_str::<Command>(r#"{"do":"style","size":40}"#).is_err(), "past the wheel");
}

#[test]
fn the_wheel_turns_to_any_size_and_rests_lightly_on_its_stops() {
    let mut r = Rig::new();
    let size = |r: &Rig| r.pad.style().pen.size.factor();
    r.cmd(r#"{"do":"pick","tool":"pen"}"#);
    r.cmd(r#"{"do":"turn","to":12.5}"#);
    assert_eq!(size(&r), 1.095, "half way from one stop to the next");
    let at = r.pad.chrome().wheel.unwrap().at;
    assert!((at - 12.5).abs() < 0.01, "and there the wheel stands: {at}");
    r.cmd(r#"{"do":"turn","to":12.06}"#);
    assert_eq!(size(&r), 1.0, "this near a stop it rests on it, so that a size is found again");
    r.cmd(r#"{"do":"turn","to":12.06,"fine":true}"#);
    assert_eq!(size(&r), 1.011, "turned finely it takes every size");
    r.cmd(r#"{"do":"turn","to":-3}"#);
    assert_eq!(size(&r), 0.125);
    r.cmd(r#"{"do":"turn","to":99}"#);
    assert_eq!(size(&r), 16.0, "the ends hold");
    // The eraser's circle has the same wheel; the hand has none.
    r.cmd(r#"{"do":"pick","tool":"circle_eraser"}"#);
    r.cmd(r#"{"do":"turn","to":14}"#);
    assert_eq!((r.pad.style().radius, size(&r)), (Size::LADDER[14], 16.0));
    r.cmd(r#"{"do":"pick","tool":"pan"}"#);
    let before = r.pad.style();
    r.cmd(r#"{"do":"turn","to":3}"#);
    assert_eq!(r.pad.style(), before);
}

#[test]
fn the_wheel_shows_every_stop_as_drawn_and_a_sample_of_the_line() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"pick","tool":"pen"}"#);
    r.cmd(r#"{"do":"style","size":2.378,"dash":"dash_dot"}"#);
    let w = r.pad.chrome().wheel.unwrap();
    assert_eq!(w.widths.len(), w.stops.len());
    assert!(w.widths.windows(2).all(|p| p[0] < p[1]), "a wedge: each stop wider than the last");
    assert_eq!(w.widths[17], w.px, "the stop it rests on draws what it reads");
    assert_eq!(w.line, Some(vec![8.0, 3.0, 0.0, 3.0]), "dash, gap, dot, gap in line widths");
    r.cmd(r#"{"do":"pick","tool":"hatch"}"#);
    assert_eq!(r.pad.chrome().wheel.unwrap().line, Some(vec![]), "a hatch line is solid");
    r.cmd(r#"{"do":"pick","tool":"text"}"#);
    assert_eq!(r.pad.chrome().wheel.unwrap().line, None, "letters show as a spot");
    r.cmd(r#"{"do":"pick","tool":"circle_eraser"}"#);
    let c = r.pad.chrome().wheel.unwrap();
    assert_eq!((c.line, c.widths[12]), (None, 24.0), "the circle at each stop");
}
