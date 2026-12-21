//! Which sheet each stretch of a line falls on. The expected cuts of the first four tests are exact fractions, worked
//! out apart from this code with rational arithmetic; each line is also routed backwards and must give the same
//! points to the bit.

use ludwig_sketchbook::ground::{self, Ground};
use ludwig_sketchbook::model::{SheetHead, SheetKind};
use ludwig_sketchbook::route::{Lands, Stretch, Surface, Takes, route};
use ludwig_sketchbook::{Point2, Vec2};

use crate::rig::Rig;

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn head() -> SheetHead {
    Rig::new().pad.book().sheets[0].head.clone()
}

/// A paper with this outline: the lower edge left to right, then the upper edge back.
fn paper(shape: &[(f64, f64)]) -> Ground {
    Ground { shape: shape.iter().map(|&(x, y)| p(x, y)).collect(), ..ground::of(&head()) }
}

fn band(x0: f64, x1: f64) -> Ground {
    paper(&[(x0, -2.0), (x1, -2.0), (x1, 2.0), (x0, 2.0)])
}

fn on(ground: &Ground, takes: Takes) -> Surface<'_> {
    Surface { ground, shift: Vec2::new(0.0, 0.0), takes }
}

/// Routes `a` to `b` and back; the way back must be the same stretches turned round. Returns the cuts in x.
fn cuts(a: Point2, b: Point2, stack: &[Surface]) -> Vec<(f64, f64, Lands)> {
    let there = route(a, b, stack);
    let mut back: Vec<Stretch> =
        route(b, a, stack).into_iter().map(|s| Stretch { from: s.to, to: s.from, on: s.on }).collect();
    back.reverse();
    assert_eq!(there, back, "the same line drawn the other way");
    assert_eq!((there[0].from, there[there.len() - 1].to), (a, b));
    assert!(there.windows(2).all(|w| w[0].to == w[1].from && w[0].on != w[1].on), "shared ends, no needless cut");
    there.iter().map(|s| (s.from.x, s.to.x, s.on)).collect()
}

use Lands::{Blocked, Desk, On};

#[test]
fn a_line_over_three_nested_papers_is_cut_at_each_visible_edge() {
    let (a, b, c) = (band(1.0, 13.0), band(3.0, 10.0), band(5.0, 8.0));
    let stack = [on(&a, Takes::Ink), on(&b, Takes::Ink), on(&c, Takes::Ink)];
    let want = [
        (0.0, 1.0, Desk),
        (1.0, 3.0, On(0)),
        (3.0, 5.0, On(1)),
        (5.0, 8.0, On(2)),
        (8.0, 10.0, On(1)),
        (10.0, 13.0, On(0)),
        (13.0, 16.0, Desk),
    ];
    assert_eq!(cuts(p(0.0, 0.0), p(16.0, 0.0), &stack), want);
}

#[test]
fn a_locked_paper_stops_its_stretch_and_a_locked_trace_lets_the_line_through() {
    let (endless, wide, opaque, veil) = (paper(&[]), band(2.0, 10.0), band(4.0, 6.0), band(8.0, 9.0));
    let stack =
        [on(&endless, Takes::Ink), on(&wide, Takes::Ink), on(&opaque, Takes::Nothing), on(&veil, Takes::Through)];
    let want = [(0.0, 2.0, On(0)), (2.0, 4.0, On(1)), (4.0, 6.0, Blocked), (6.0, 10.0, On(1)), (10.0, 12.0, On(0))];
    assert_eq!(cuts(p(0.0, 0.0), p(12.0, 0.0), &stack), want);
}

#[test]
fn a_line_along_an_edge_is_on_the_paper_and_a_touched_corner_cuts_nothing() {
    let sheet = paper(&[(2.0, 0.0), (6.0, 0.0), (6.0, 3.0), (2.0, 3.0)]);
    let point = paper(&[(6.0, 2.0), (7.0, 0.0), (8.0, 2.0), (8.0, 2.0), (7.0, 2.0), (6.0, 2.0)]);
    let stack = [on(&sheet, Takes::Ink), on(&point, Takes::Ink)];
    let want = [(0.0, 2.0, Desk), (2.0, 6.0, On(0)), (6.0, 10.0, Desk)];
    assert_eq!(cuts(p(0.0, 0.0), p(10.0, 0.0), &stack), want);
}

#[test]
fn a_torn_edge_is_crossed_as_often_as_it_is_met() {
    let base = paper(&[]);
    let torn = paper(&[
        (0.0, 0.0),
        (2.0, 2.0),
        (4.0, 0.0),
        (6.0, 2.0),
        (8.0, 0.0),
        (8.0, 5.0),
        (6.0, 5.0),
        (4.0, 5.0),
        (2.0, 5.0),
        (0.0, 5.0),
    ]);
    let stack = [on(&base, Takes::Ink), on(&torn, Takes::Ink)];
    let want = [(0.0, 1.0, On(1)), (1.0, 3.0, On(0)), (3.0, 5.0, On(1)), (5.0, 7.0, On(0)), (7.0, 8.0, On(1))];
    assert_eq!(cuts(p(0.0, 1.0), p(8.0, 1.0), &stack), want);
}

#[test]
fn papers_that_share_an_edge_leave_no_sliver_and_a_moved_paper_is_met_where_it_shows() {
    // The upper paper's edge is off by less than the smallest length the kernel tells apart.
    let (low, high) = (band(2.0, 6.0), band(2.0 + 1e-9, 6.0 - 1e-9));
    let stack = [on(&low, Takes::Ink), on(&high, Takes::Ink)];
    let places: Vec<Lands> = cuts(p(0.0, 0.0), p(8.0, 0.0), &stack).iter().map(|c| c.2).collect();
    assert_eq!(places, [Desk, On(1), Desk]);

    // Moved clear of where the book has it, so cutting and landing must both follow the move.
    let moved = [Surface { shift: Vec2::new(10.0, 0.0), ..on(&low, Takes::Ink) }];
    let want = [(0.0, 12.0, Desk), (12.0, 16.0, On(0)), (16.0, 20.0, Desk)];
    assert_eq!(cuts(p(0.0, 0.0), p(20.0, 0.0), &moved), want);
}

/// A slanted line over a real torn paper: every stretch is where the pad's own hit test says its middle is.
#[test]
fn a_real_torn_sheet_agrees_with_the_test_a_press_uses() {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"look","sheet":"sheet-1","format":"A4","edge":"torn"}"#);
    let h = &r.pad.book().sheets[0].head;
    let (g, rect) = (ground::of(h), h.rect.unwrap());
    let stack = [on(&g, Takes::of(h).unwrap())];
    // Along the torn end, slightly slanted, from the desk on one side to the desk on the other.
    let (a, b) = (p(rect.min.x - 5.0, rect.max.y - 0.6), p(rect.max.x + 5.0, rect.max.y - 0.2));
    let all = route(a, b, &stack);
    assert!(all.len() > 5, "the tear is crossed many times: {}", all.len());
    for s in &all {
        let press = [on(&g, Takes::Ink)];
        let mid = s.from.midpoint(s.to);
        assert_eq!(route(mid, mid, &press)[0].on, s.on, "at {mid:?}");
    }
    cuts(a, b, &stack);
}

#[test]
fn a_hidden_sheet_is_no_surface_and_a_lock_depends_on_what_shows_through() {
    let open = head();
    let paper = |hidden, locked, opacity| SheetHead { hidden, locked, opacity, ..open.clone() };
    assert_eq!(Takes::of(&paper(false, false, 1.0)), Some(Takes::Ink));
    assert_eq!(Takes::of(&paper(false, false, 0.2)), Some(Takes::Ink), "a clear sheet is still drawn on");
    assert_eq!(Takes::of(&paper(true, false, 1.0)), None);
    assert_eq!(Takes::of(&paper(false, true, 1.0)), Some(Takes::Nothing));
    assert_eq!(Takes::of(&paper(false, true, 0.5)), Some(Takes::Through));
    let trace = SheetHead { kind: SheetKind::Trace, locked: true, ..open.clone() };
    assert_eq!(Takes::of(&trace), Some(Takes::Through));
}
