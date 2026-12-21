//! Which sheet each stretch of a line falls on. The expected cuts are exact fractions, worked out apart from this code
//! with rational arithmetic; each line is also routed backwards and must give the same points to the bit.

use ludwig_math::sorted::sort_by;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::ground::{self, Ground};
use ludwig_sketchbook::json;
use ludwig_sketchbook::model::{Body, Book, Line};
use ludwig_sketchbook::pad::Command;
use ludwig_sketchbook::route::{Lands, Papers, Piece, Stretch, Surface};

use crate::rig::Rig;
use Lands::{Blocked, On};

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

/// A sheet with this outline: the lower edge left to right, then the upper edge back. Empty: it has no edge.
fn sheet(covers: bool, shape: &[(f64, f64)]) -> Surface {
    let any = ground::of(&Rig::new().pad.book().sheets[0].head);
    let ground = Ground { shape: shape.iter().map(|&(x, y)| p(x, y)).collect(), ..any };
    Surface { ground, covers, locked: false }
}

fn band(x0: f64, x1: f64) -> [(f64, f64); 4] {
    [(x0, -2.0), (x1, -2.0), (x1, 2.0), (x0, 2.0)]
}

fn paper(x0: f64, x1: f64) -> Surface {
    sheet(true, &band(x0, x1))
}

fn trace(x0: f64, x1: f64) -> Surface {
    sheet(false, &band(x0, x1))
}

fn locked(s: Surface) -> Surface {
    Surface { locked: true, ..s }
}

/// Routes `a` to `b` and back; the way back must be the same stretches turned round. Returns the cuts in x.
fn cuts(papers: &Papers, a: Point2, b: Point2) -> Vec<(f64, f64, Lands)> {
    let there = papers.route(a, b);
    let mut back: Vec<Stretch> =
        papers.route(b, a).into_iter().map(|s| Stretch { from: s.to, to: s.from, on: s.on }).collect();
    back.reverse();
    assert_eq!(there, back, "the same line drawn the other way");
    assert_eq!((there[0].from, there[there.len() - 1].to), (a, b));
    assert!(there.windows(2).all(|w| w[0].to == w[1].from && w[0].on != w[1].on), "shared ends, no needless cut");
    there.iter().map(|s| (s.from.x, s.to.x, s.on)).collect()
}

fn along(stack: Vec<Surface>, picked: usize, end: f64) -> Vec<(f64, f64, Lands)> {
    cuts(&Papers::new(stack, picked).unwrap(), p(0.0, 0.0), p(end, 0.0))
}

#[test]
fn a_line_over_three_nested_papers_falls_on_the_paper_seen() {
    // Two papers and a clear trace on top, on a desk. Selected: the trace, then the bottom paper.
    let stack = || vec![paper(1.0, 13.0), paper(3.0, 10.0), trace(5.0, 8.0)];
    let on_top = [
        (0.0, 1.0, On(2)),
        (1.0, 3.0, On(0)),
        (3.0, 5.0, On(1)),
        (5.0, 8.0, On(2)),
        (8.0, 10.0, On(1)),
        (10.0, 13.0, On(0)),
        (13.0, 16.0, On(2)),
    ];
    assert_eq!(along(stack(), 2, 16.0), on_top, "the bare desk stays with the selected sheet");
    let at_the_bottom = [(0.0, 3.0, On(0)), (3.0, 10.0, On(1)), (10.0, 16.0, On(0))];
    assert_eq!(along(stack(), 0, 16.0), at_the_bottom, "the trace takes nothing from what shows through it");
}

#[test]
fn a_line_stays_on_the_selected_sheet_under_a_trace_whatever_the_trace_is() {
    let endless = || sheet(true, &[]);
    for veil in [trace(2.0, 6.0), locked(trace(2.0, 6.0)), sheet(false, &[])] {
        assert_eq!(along(vec![endless(), veil], 0, 8.0), [(0.0, 8.0, On(0))]);
    }
    // Selected, the trace takes the line where it lies; past its edge the paper below does.
    let past = [(0.0, 2.0, On(0)), (2.0, 6.0, On(1)), (6.0, 8.0, On(0))];
    assert_eq!(along(vec![endless(), trace(2.0, 6.0)], 1, 8.0), past);
}

#[test]
fn a_locked_paper_stops_its_stretch_and_a_locked_trace_lets_the_line_through() {
    let stack = vec![sheet(true, &[]), paper(2.0, 10.0), locked(paper(4.0, 6.0)), locked(trace(8.0, 9.0))];
    let want = [(0.0, 2.0, On(0)), (2.0, 4.0, On(1)), (4.0, 6.0, Blocked), (6.0, 10.0, On(1)), (10.0, 12.0, On(0))];
    assert_eq!(along(stack.clone(), 0, 12.0), want);
    // The same past the edge of a selected sheet that lies on top of them all.
    let small = [stack, vec![paper(20.0, 21.0)]].concat();
    assert_eq!(along(small, 4, 12.0), want);
}

#[test]
fn a_line_along_an_edge_is_on_the_paper_and_a_touched_corner_cuts_nothing() {
    let edge = sheet(true, &[(2.0, 0.0), (6.0, 0.0), (6.0, 3.0), (2.0, 3.0)]);
    let point = sheet(true, &[(6.0, 2.0), (7.0, 0.0), (8.0, 2.0), (8.0, 2.0), (7.0, 2.0), (6.0, 2.0)]);
    let want = [(0.0, 2.0, On(0)), (2.0, 6.0, On(1)), (6.0, 10.0, On(0))];
    assert_eq!(along(vec![sheet(true, &[]), edge, point], 0, 10.0), want);
}

#[test]
fn a_torn_edge_is_crossed_as_often_as_it_is_met() {
    let low = [(0.0, 0.0), (2.0, 2.0), (4.0, 0.0), (6.0, 2.0), (8.0, 0.0)];
    let high = [(8.0, 5.0), (6.0, 5.0), (4.0, 5.0), (2.0, 5.0), (0.0, 5.0)];
    let papers = Papers::new(vec![sheet(true, &[]), sheet(true, &[low, high].concat())], 0).unwrap();
    let want = [(0.0, 1.0, On(1)), (1.0, 3.0, On(0)), (3.0, 5.0, On(1)), (5.0, 7.0, On(0)), (7.0, 8.0, On(1))];
    assert_eq!(cuts(&papers, p(0.0, 1.0), p(8.0, 1.0)), want);
}

#[test]
fn papers_that_share_an_edge_leave_no_sliver() {
    // The upper paper's edge is off by less than the smallest length the kernel tells apart.
    let stack = vec![sheet(true, &[]), paper(2.0, 6.0), paper(2.0 + 1e-9, 6.0 - 1e-9)];
    let places: Vec<Lands> = along(stack, 0, 8.0).iter().map(|c| c.2).collect();
    assert_eq!(places, [On(0), On(2), On(0)]);
}

#[test]
fn a_closed_line_stays_closed_on_one_sheet_and_is_joined_across_its_start_when_split() {
    let square = [p(1.0, -1.0), p(3.0, -1.0), p(3.0, 1.0), p(1.0, 1.0)];
    let split = |stack, closed| Papers::new(stack, 0).unwrap().split(&square, closed);
    let whole = Piece { on: 0, vertices: square.to_vec(), closed: true };
    assert_eq!(split(vec![sheet(true, &[])], true), std::slice::from_ref(&whole));
    assert_eq!(split(vec![sheet(true, &[])], false), [Piece { closed: false, ..whole }]);

    // A paper over the right half: the left half runs through the closing side and the start, in one piece.
    let halves = split(vec![sheet(true, &[]), paper(2.0, 9.0)], true);
    let left = vec![p(2.0, 1.0), p(1.0, 1.0), p(1.0, -1.0), p(2.0, -1.0)];
    let right = vec![p(2.0, -1.0), p(3.0, -1.0), p(3.0, 1.0), p(2.0, 1.0)];
    let piece = |on, vertices| Piece { on, vertices, closed: false };
    assert_eq!(halves, [piece(0, left), piece(1, right)]);

    // A locked paper there takes its half away: what is left does not close over it.
    let open = split(vec![sheet(true, &[]), locked(paper(2.0, 9.0))], true);
    assert_eq!(open.iter().map(|p| (p.on, p.closed, p.vertices.len())).collect::<Vec<_>>(), [(0, false, 4)]);
}

/// The lines on each sheet of the book, bottom first.
fn lines(book: &Book) -> Vec<Vec<Line>> {
    let line = |b: &Body| if let Body::Line(l) = b { Some(l.clone()) } else { None };
    book.sheets.iter().map(|s| s.live().filter_map(|i| line(&i.body)).collect()).collect()
}

/// Papers of three sizes on top of each other, the smallest on top, and the bottom one selected.
fn three_papers() -> (Rig, Vec<String>) {
    let mut r = Rig::new();
    r.cmd(r#"{"do":"look","sheet":"sheet-1","format":"A2"}"#);
    for (name, format) in [("Middle", "A3"), ("Top", "A4")] {
        r.cmd(&format!(r#"{{"do":"new_sheet","kind":"paper","name":"{name}"}}"#));
        let id = r.pad.active_sheet().0.clone();
        r.cmd(&format!(r#"{{"do":"look","sheet":"{id}","format":"{format}"}}"#));
    }
    r.cmd(r#"{"do":"select","sheet":"sheet-1"}"#);
    r.cmd(r#"{"do":"home"}"#);
    r.cmd(r#"{"do":"pick","tool":"line"}"#);
    let ids = r.pad.book().sheets.iter().map(|s| s.id().0).collect();
    (r, ids)
}

/// The milestone: one line over three papers, shown on each while it is drawn, one undo, and the same after reopening.
#[test]
fn one_line_over_three_papers_is_one_undo_step_and_reopens() {
    let (mut r, _) = three_papers();
    let rects: Vec<_> = r.pad.book().sheets.iter().map(|s| s.head.rect.unwrap()).collect();
    let [a, b, c, d, e, f] = r.pad.view();
    let px = |q: Point2| (a * q.x + c * q.y + e, b * q.x + d * q.y + f);
    let y = rects[2].min.y.midpoint(rects[2].max.y) + 3.0;
    let (from, to) = (p(rects[0].min.x + 5.0, y), p(rects[0].max.x - 5.0, y));
    let before = r.pad.book().clone();
    let shown: Vec<_> = r.pad.take_scene().layers.unwrap().iter().map(|l| l.sheet).collect();

    r.click(px(from).0, px(from).1);
    r.settle();
    r.pad.take_scene();
    r.mv(px(to).0, px(to).1);
    let sent = r.pad.take_scene();
    let drafted = sent.draft.expect("the line is shown while it is drawn");
    assert_eq!((drafted.sheet, drafted.parts.len()), (shown[0], 2), "on both ends, on the paper below");
    let aside: Vec<_> = sent.aside.iter().map(|(h, _)| *h).collect();
    assert_eq!(aside, [shown[1], shown[2], shown[1]], "and on each paper it crosses");
    // Only the stretch on the top paper grows from here on, and it is sent all the same.
    let top = |r: &mut Rig, x: f64| {
        r.mv(px(p(x, y)).0, px(p(x, y)).1);
        r.pad.take_scene()
    };
    let (near, far) = (top(&mut r, rects[2].min.x + 20.0), top(&mut r, rects[2].min.x + 40.0));
    assert_eq!(near.draft, far.draft);
    assert_ne!(near.aside, far.aside);
    assert_eq!(top(&mut r, rects[2].min.x + 40.0).draft, None, "the same draft is not sent twice");
    assert_eq!(*r.pad.book(), before, "nothing is kept yet");

    r.click(px(to).0, px(to).1);
    r.settle();
    r.cmd(r#"{"do":"finish"}"#);
    let cleared = r.pad.take_scene();
    assert!(cleared.draft.is_some_and(|d| d.parts.is_empty()) && cleared.aside.is_empty(), "the draft goes");
    let kept = lines(r.pad.book());
    assert_eq!(kept.iter().map(Vec::len).collect::<Vec<_>>(), [2, 2, 1]);
    // End to end: every piece starts on the bit where the one before it ends, at the papers' edges.
    let mut all: Vec<&Line> = kept.iter().flatten().collect();
    sort_by(&mut all, |a, b| a.vertices[0].x.total_cmp(&b.vertices[0].x));
    assert!(all.windows(2).all(|w| w[0].vertices[1] == w[1].vertices[0]));
    let edges: Vec<f64> = all[1..].iter().map(|l| l.vertices[0].x).collect();
    let want = [rects[1].min.x, rects[2].min.x, rects[2].max.x, rects[1].max.x];
    assert!(edges.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-9), "{edges:?} {want:?}");

    let book = r.pad.book().clone();
    let text = json::to_string(&book);
    r.cmd(r#"{"do":"undo"}"#);
    assert!(lines(r.pad.book()).iter().all(Vec::is_empty), "one undo takes the whole line");
    r.cmd(r#"{"do":"redo"}"#);
    assert_eq!(lines(r.pad.book()), kept);
    let mut again = Rig::new();
    again.pad.command(Command::Load { book: text }).unwrap();
    assert_eq!(lines(again.pad.book()), kept);
}

/// A line begins where the selected sheet shows, as every tool does. Once begun it takes a point on a paper above,
/// unless that is locked.
#[test]
fn a_line_begins_on_the_selected_sheet_and_may_bend_on_a_paper_above() {
    let (mut r, ids) = three_papers();
    let [a, _, _, d, e, f] = r.pad.view();
    let rects: Vec<_> = r.pad.book().sheets.iter().map(|s| s.head.rect.unwrap()).collect();
    let y = rects[2].min.y.midpoint(rects[2].max.y);
    let (start, on_top) = (rects[0].min.x + 9.0, rects[2].min.x + 9.0);
    let tap = |r: &mut Rig, x: f64| {
        r.click(a * x + e, d * y + f);
        r.settle();
    };
    let counts = |r: &Rig| lines(r.pad.book()).iter().map(Vec::len).collect::<Vec<_>>();
    let notice = |r: &Rig| r.pad.chrome().notice.map(|n| n.text).unwrap_or_default();

    tap(&mut r, on_top);
    assert_eq!(notice(&r), "Sheet 1 is under Top");
    tap(&mut r, start);
    tap(&mut r, on_top);
    r.cmd(r#"{"do":"finish"}"#);
    assert_eq!(counts(&r), [1, 1, 1]);

    r.cmd(&format!(r#"{{"do":"sheet_state","sheet":"{}","locked":true}}"#, ids[2]));
    tap(&mut r, start);
    tap(&mut r, on_top);
    r.cmd(r#"{"do":"finish"}"#);
    assert_eq!((counts(&r), notice(&r)), (vec![1, 1, 1], "Sheet 1 is under Top".to_owned()));
}

/// A paper put out of sight, or deleted, takes no ink: past the selected paper's edge the line goes to the one below.
#[test]
fn a_hidden_or_deleted_paper_takes_no_ink() {
    for gone in [r#""do":"sheet_state","hidden":true"#, r#""do":"delete_sheet""#] {
        let (mut r, ids) = three_papers();
        r.cmd(&format!(r#"{{{gone},"sheet":"{}"}}"#, ids[1]));
        r.cmd(&format!(r#"{{"do":"select","sheet":"{}"}}"#, ids[2]));
        let [a, _, _, d, e, f] = r.pad.view();
        let rects: Vec<_> = r.pad.book().sheets.iter().map(|s| s.head.rect.unwrap()).collect();
        let y = rects[2].min.y.midpoint(rects[2].max.y);
        for x in [rects[2].min.x + 9.0, rects[0].max.x - 9.0] {
            r.click(a * x + e, d * y + f);
            r.settle();
        }
        r.cmd(r#"{"do":"finish"}"#);
        assert_eq!(lines(r.pad.book()).iter().map(Vec::len).collect::<Vec<_>>(), [1, 0, 1], "{gone}");
    }
}
