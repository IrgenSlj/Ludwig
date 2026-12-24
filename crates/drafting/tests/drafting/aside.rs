//! The right button in every mode, and C on an exact drawing (B25, V149): a quick click finishes the command and leaves it, and at rest starts
//! the last one again; held, it brings the values; C runs the line in progress back to its first point.

use crate::rig::{Rig, path};
use ludwig_drafting::ENTRIES;
use ludwig_sketchbook::tool::catalogue::Catalogue;

/// In Design, with `tool` picked.
fn design(tool: &str) -> Rig {
    let mut r = Rig::new(Catalogue::with(&ENTRIES));
    r.cmd(r#"{"do":"mode","mode":"design"}"#);
    r.cmd(&format!(r#"{{"do":"pick","tool":"{tool}"}}"#));
    r
}

/// Picks the first `n` of three corners far from everything on the sheet.
fn corners(r: &mut Rig, n: usize) {
    for (x, y) in [(-190.0, -240.0), (-150.0, -240.0), (-150.0, -200.0)].into_iter().take(n) {
        let p = r.at(x, y);
        r.drag(p, p);
    }
}

fn hand(r: &Rig) -> &'static str {
    r.pad.chrome().tool
}

fn notice(r: &Rig) -> Option<String> {
    r.pad.chrome().notice.map(|n| n.text)
}

#[test]
fn a_right_click_finishes_and_leaves_then_starts_it_again() {
    let mut r = design("polyline");
    corners(&mut r, 3);
    r.right(0.0);
    assert_eq!((r.drawn().len(), hand(&r)), (1, "select"));
    assert!(!path(&r.drawn()[0]).closed());
    r.right(0.0);
    assert_eq!(hand(&r), "polyline", "the last command starts again");
    r.right(0.0);
    assert_eq!((r.drawn().len(), hand(&r)), (1, "select"), "with nothing in progress it only leaves");
    r.cmd(r#"{"do":"finish"}"#);
    assert_eq!(hand(&r), "polyline", "Enter does the same at rest");
}

#[test]
fn it_does_the_same_in_every_mode_that_draws() {
    for mode in ["sketch", "design", "art"] {
        let mut r = Rig::new(Catalogue::with(&ENTRIES));
        r.cmd(&format!(r#"{{"do":"mode","mode":"{mode}"}}"#));
        r.cmd(r#"{"do":"pick","tool":"line"}"#);
        for tool in ["select", "line", "select"] {
            r.right(0.0);
            assert_eq!((hand(&r), r.pad.chrome().values_at), (tool, None), "{mode}");
        }
    }
}

#[test]
fn the_right_button_held_brings_the_values_and_finishes_nothing() {
    let mut r = design("line");
    r.right(600.0);
    assert_eq!((r.pad.chrome().values_at, hand(&r)), (Some([500.0, 300.0]), "line"));
    r.right(0.0);
    assert_eq!((r.pad.chrome().values_at, hand(&r)), (None, "line"), "the next click sends them home, no more");
    corners(&mut r, 1);
    r.right(600.0);
    assert_eq!(r.pad.chrome().values_at, None, "nor does it disturb a line in progress");
}

#[test]
fn c_closes_the_line_in_progress() {
    for (tool, items, spans) in [("polyline", 1, 3), ("line", 3, 1), ("smooth_curve", 1, 3)] {
        let mut r = design(tool);
        corners(&mut r, 3);
        r.cmd(r#"{"do":"run","id":"close","key":"c"}"#);
        let drawn = r.drawn();
        assert_eq!((drawn.len(), hand(&r)), (items, tool), "{tool}");
        let last = path(&drawn[items - 1]);
        let first = path(&drawn[0]).start();
        assert_eq!(last.curves().last().unwrap().at(1.0), first, "{tool} ends where it began");
        assert_eq!(last.curves().len(), spans, "{tool}");
        assert_eq!(last.closed(), items == 1, "{tool}");
        corners(&mut r, 1);
        assert_eq!(r.drawn().len(), items, "{tool}: the next point starts a line of its own");
    }
}

#[test]
fn c_says_why_it_cannot_close() {
    let mut r = design("polyline");
    r.cmd(r#"{"do":"run","id":"close","key":"c"}"#);
    assert_eq!(notice(&r).as_deref(), Some("no line is being drawn to close"));
    corners(&mut r, 2);
    r.cmd(r#"{"do":"run","id":"close","key":"c"}"#);
    assert_eq!(notice(&r).as_deref(), Some("a line closes from three points on"));
    corners(&mut r, 3);
    r.right(0.0);
    assert_eq!(r.drawn().len(), 1, "the line went on");
}
