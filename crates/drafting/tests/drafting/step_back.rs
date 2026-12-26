//! Undo with something in progress takes back its last point, and nothing that was drawn before.

use crate::rig::{Rig, path};
use ludwig_drafting::ENTRIES;
use ludwig_plane::path::Span;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::catalogue::Catalogue;

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

/// A line that was drawn before, away from the rest, and a tool in hand.
fn rig(tool: &str) -> Rig {
    let mut r = Rig::new(Catalogue::with(&ENTRIES));
    take(&mut r, "line");
    picks(&mut r, &[p(-90.0, -70.0), p(-60.0, -70.0)]);
    take(&mut r, "select");
    if tool != "select" {
        take(&mut r, tool);
    }
    r
}

fn take(r: &mut Rig, tool: &str) {
    r.cmd(&format!(r#"{{"do":"pick","tool":"{tool}"}}"#));
}

fn picks(r: &mut Rig, at: &[Point2]) {
    for p in at {
        r.tap(*p);
    }
}

fn key(r: &mut Rig, id: &str) {
    r.cmd(&format!(r#"{{"do":"{id}"}}"#));
}

/// The corners of the lines on the sheet, but for the one drawn before; none when that is gone.
fn drawn(r: &Rig) -> Option<Vec<Vec<Point2>>> {
    let ends = |i: &ludwig_book::model::Item| {
        let path = path(i);
        let to = |s: Span| match s {
            Span::Line { to } | Span::Arc { to, .. } => to,
            _ => panic!("a line or an arc"),
        };
        let whole = |at: Point2| p((at.x * 1e6).round() / 1e6, (at.y * 1e6).round() / 1e6);
        std::iter::once(path.start()).chain(path.spans().map(to)).map(whole).collect::<Vec<_>>()
    };
    let all: Vec<_> = r.drawn().iter().map(ends).collect();
    (all.first()?[0] == p(-90.0, -70.0)).then(|| all[1..].to_vec())
}

const A: Point2 = Point2::new(10.0, -60.0);
const B: Point2 = Point2::new(50.0, -60.0);
const C: Point2 = Point2::new(50.0, -30.0);
const D: Point2 = Point2::new(77.0, -41.0);

#[test]
fn a_polyline_goes_on_from_the_point_before() {
    let mut r = rig("polyline");
    picks(&mut r, &[A, B, C]);
    key(&mut r, "undo");
    r.tap(D);
    key(&mut r, "finish");
    assert_eq!(drawn(&r), Some(vec![vec![A, B, D]]));
    key(&mut r, "undo");
    assert_eq!(drawn(&r), Some(vec![]), "done, it is one step");
}

/// The owner, 2026-12-25: Esc halfway in a polyline ends the command and keeps what is drawn.
#[test]
fn escape_ends_a_polyline_and_keeps_it() {
    let mut r = rig("polyline");
    picks(&mut r, &[A, B, C]);
    key(&mut r, "cancel");
    assert_eq!((drawn(&r), r.pad.chrome().tool), (Some(vec![vec![A, B, C]]), "select"), "kept, and put down");
    key(&mut r, "undo");
    assert_eq!(drawn(&r), Some(vec![]), "it is one step");
    take(&mut r, "polyline");
    r.tap(A);
    key(&mut r, "cancel");
    assert_eq!((drawn(&r), r.pad.chrome().tool), (Some(vec![]), "polyline"), "a first point alone is nothing to keep");
    take(&mut r, "line");
    picks(&mut r, &[A, B, C]);
    key(&mut r, "cancel");
    assert_eq!((drawn(&r).map(|all| all.len()), r.pad.chrome().tool), (Some(2), "select"), "a line ends too");
}

#[test]
fn escape_ends_a_smooth_curve_and_keeps_it() {
    let mut r = rig("smooth_curve");
    picks(&mut r, &[A, B, C]);
    let before = r.drawn().len();
    key(&mut r, "cancel");
    assert_eq!((r.drawn().len(), r.pad.chrome().tool), (before + 1, "select"));
}

#[test]
fn an_arc_of_a_polyline_is_taken_back_with_its_point() {
    let mut r = rig("polyline");
    picks(&mut r, &[A, B]);
    key(&mut r, "cycle");
    r.tap(C);
    key(&mut r, "undo");
    key(&mut r, "cycle");
    r.tap(D);
    key(&mut r, "finish");
    let items = r.drawn();
    let last = path(items.last().unwrap());
    assert!(last.spans().all(|s| matches!(s, Span::Line { .. })), "no arc is left of the point that went");
    assert_eq!(drawn(&r), Some(vec![vec![A, B, D]]));
}

#[test]
fn a_line_loses_its_last_piece_and_goes_on_from_the_one_before() {
    let mut r = rig("line");
    picks(&mut r, &[A, B, C]);
    assert_eq!(drawn(&r).map(|d| d.len()), Some(2));
    key(&mut r, "undo");
    assert_eq!(drawn(&r), Some(vec![vec![A, B]]));
    r.tap(D);
    assert_eq!(drawn(&r), Some(vec![vec![A, B], vec![B, D]]));
    for left in [1, 0, 0] {
        key(&mut r, "undo");
        assert_eq!(drawn(&r).map(|d| d.len()), Some(left));
    }
    // The first point is gone too: the next pick starts anew.
    picks(&mut r, &[C, D]);
    assert_eq!(drawn(&r), Some(vec![vec![C, D]]));
}

#[test]
fn a_smooth_curve_goes_through_the_points_that_are_left() {
    let mut r = rig("smooth_curve");
    picks(&mut r, &[A, B, C]);
    key(&mut r, "undo");
    r.tap(D);
    key(&mut r, "finish");
    let mut plain = rig("smooth_curve");
    picks(&mut plain, &[A, B, D]);
    key(&mut plain, "finish");
    assert_eq!(path(r.drawn().last().unwrap()), path(plain.drawn().last().unwrap()));
}

/// Every tool that takes two points or more: one undo and the pick again make what the picks alone make, and undo after undo
/// lets all go before the book is touched.
#[test]
fn a_shape_takes_its_last_point_back() {
    for (tool, points) in [
        ("circle", &[A, B][..]),
        ("arc", &[A, C, D]),
        ("ellipse", &[A, B, C]),
        ("spiral", &[A, B, C]),
        ("rectangle", &[A, C]),
        ("polygon", &[A, B]),
        ("construction_line", &[A, B]),
        ("dimension", &[p(-80.0, 60.0), p(-30.0, 60.0), p(-55.0, 72.0)]),
    ] {
        let (last, first) = points.split_last().unwrap();
        let mut r = rig(tool);
        picks(&mut r, first);
        assert!(r.pad.chrome().can_undo, "{tool}");
        key(&mut r, "undo");
        r.tap(*first.last().unwrap());
        r.tap(*last);
        let mut plain = rig(tool);
        picks(&mut plain, points);
        let bodies = |r: &Rig| r.drawn().iter().map(|i| format!("{:?}", i.body)).collect::<Vec<_>>();
        assert_eq!(bodies(&r).len(), 2, "{tool} made something");
        assert_eq!(bodies(&r), bodies(&plain), "{tool}");

        let mut r = rig(tool);
        picks(&mut r, first);
        for _ in first {
            key(&mut r, "undo");
            assert_eq!(r.drawn().len(), 1, "{tool}: what was drawn before stays");
        }
        key(&mut r, "undo");
        assert_eq!(r.drawn().len(), 0, "{tool}: then the book is undone");
    }
}

#[test]
fn a_move_lets_go_of_the_point_it_is_held_by() {
    let mut r = rig("select");
    r.tap(p(-80.0, -70.0));
    take(&mut r, "move");
    r.tap(p(0.0, 0.0));
    key(&mut r, "undo");
    assert_eq!(drawn(&r), Some(vec![]), "the line is there");
    picks(&mut r, &[p(-90.0, -70.0), p(-90.0, -20.0)]);
    let start = path(&r.drawn()[0]).start();
    assert!(start.distance(p(-90.0, -20.0)) < 1e-6, "and still in hand: {start:?}");
}

#[test]
fn redo_keeps_a_line_in_progress_first() {
    let mut r = rig("line");
    picks(&mut r, &[A, B, C]);
    key(&mut r, "undo");
    key(&mut r, "redo");
    assert_eq!(drawn(&r), Some(vec![vec![A, B], vec![B, C]]));
}

/// How many things the command holds that asks for them.
fn held(r: &Rig) -> usize {
    r.pad.chrome().status.selected
}

#[test]
fn what_was_picked_last_for_a_command_is_let_go_and_no_line_is_undone() {
    let mut r = rig("line");
    picks(&mut r, &[A, B]);
    take(&mut r, "select");
    r.cmd(r#"{"do":"cancel"}"#);
    take(&mut r, "move");
    picks(&mut r, &[p(-75.0, -70.0), p(30.0, -60.0)]);
    assert_eq!(held(&r), 2);
    key(&mut r, "undo");
    assert_eq!((held(&r), drawn(&r).unwrap().len()), (1, 1));
    // A thing that was let go by a second tap comes back.
    picks(&mut r, &[p(-75.0, -70.0)]);
    assert_eq!(held(&r), 0);
    key(&mut r, "undo");
    assert_eq!(held(&r), 1);
    key(&mut r, "undo");
    assert_eq!((held(&r), drawn(&r).unwrap().len()), (0, 1));
    key(&mut r, "undo");
    assert_eq!(drawn(&r).unwrap().len(), 0, "then the book");
}

#[test]
fn a_solid_picked_last_is_let_go() {
    let mut r = crate::rig::line::ludwig(ludwig_ops::modes::Mode::Solid);
    let revision = r.pad.revision();
    for command in ["move", "hide_layer"] {
        r.cmd(&format!(r#"{{"do":"run","id":"{command}"}}"#));
        r.cmd(r#"{"do":"part","part":"frame","place":0}"#);
        assert_eq!(r.pad.chrome().solids.len(), 1, "{command}");
        key(&mut r, "undo");
        assert_eq!((r.pad.chrome().solids.len(), r.pad.revision()), (0, revision), "{command}");
        r.cmd(r#"{"do":"cancel"}"#);
        r.cmd(r#"{"do":"cancel"}"#);
    }
}
