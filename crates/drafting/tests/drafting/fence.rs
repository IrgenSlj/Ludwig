//! Trim and Extend across several lines at once, each turned into the other by Shift, and up to lines as if drawn on.

use crate::rig::{Rig, path};
use ludwig_book::edit::{self, Edit, History, Stamp};
use ludwig_book::model::ItemId;
use ludwig_drafting::ENTRIES;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::pad::Command;
use ludwig_sketchbook::tool::catalogue::Catalogue;

/// Lines from [x, y] to [x, y], and the tool in hand.
fn rig(tool: &str, lines: &[[f64; 4]]) -> Rig {
    let mut r = Rig::new(Catalogue::with(&ENTRIES));
    let (mut book, sheet) = (r.pad.book().clone(), r.pad.active_sheet().clone());
    let gone = r.sheet().live().map(|i| Edit::Delete { sheet: sheet.clone(), id: ItemId(i.meta.id.clone()) }).collect();
    edit::commit(&mut book, &mut History::default(), gone, Stamp { nonce: 1, at_ms: 2 }).unwrap();
    r.pad.command(Command::Load { book: book.to_json() }).unwrap();
    for [a, b, c, d] in lines {
        r.cmd(r#"{"do":"pick","tool":"line"}"#);
        r.tap(Point2::new(*a, *b));
        r.tap(Point2::new(*c, *d));
        r.cmd(r#"{"do":"pick","tool":"select"}"#);
    }
    r.cmd(&format!(r#"{{"do":"pick","tool":"{tool}"}}"#));
    r
}

/// Every line on the sheet, from its start to its end, in whole millimetres.
fn lines(r: &Rig) -> Vec<[i64; 4]> {
    let whole = |p: Point2| [p.x.round() as i64, p.y.round() as i64];
    let ends = |i: &ludwig_book::model::Item| (whole(path(i).start()), whole(path(i).end()));
    r.drawn().iter().map(ends).map(|([a, b], [c, d])| [a, b, c, d]).collect()
}

/// Two rails between two posts, the rails running out past them.
const LADDER: [[f64; 4]; 4] =
    [[-40.0, -30.0, -40.0, 30.0], [40.0, -30.0, 40.0, 30.0], [-60.0, 10.0, 60.0, 10.0], [-60.0, -10.0, 60.0, -10.0]];

#[test]
fn a_drag_across_several_lines_trims_each_in_one_step() {
    let mut r = rig("trim", &LADDER);
    let was = lines(&r);
    r.drag(Point2::new(50.0, 20.0), Point2::new(50.0, -20.0));
    assert_eq!(lines(&r)[2..], [[-60, 10, 40, 10], [-60, -10, 40, -10]]);
    assert_eq!(lines(&r)[..2], was[..2]);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(lines(&r), was, "one undo has all of it back");
}

#[test]
fn a_drag_over_one_path_cuts_it_wherever_it_is_crossed() {
    let mut r = rig("rectangle", &[[-40.0, -50.0, -40.0, 50.0], [40.0, -50.0, 40.0, 50.0]]);
    r.tap(Point2::new(-60.0, -20.0));
    r.tap(Point2::new(60.0, 20.0));
    r.cmd(r#"{"do":"pick","tool":"trim"}"#);
    r.drag(Point2::new(0.0, 30.0), Point2::new(0.0, -30.0));
    let left = lines(&r);
    assert_eq!(left.len(), 4, "{left:?}");
    let ends = |l: &[i64; 4]| (l[0].abs(), l[1].abs(), l[2].abs(), l[3].abs(), l[0] == l[2]);
    assert!(left[2..].iter().all(|l| ends(l) == (40, 20, 40, 20, true)), "{left:?}");
}

#[test]
fn a_drag_extends_each_and_what_reaches_nothing_stays() {
    let mut r = rig(
        "extend",
        &[[50.0, -30.0, 50.0, 30.0], [0.0, 10.0, 30.0, 10.0], [0.0, 0.0, 30.0, 0.0], [0.0, 50.0, 30.0, 50.0]],
    );
    r.drag(Point2::new(25.0, 60.0), Point2::new(25.0, -5.0));
    assert_eq!(lines(&r)[1..], [[0, 10, 50, 10], [0, 0, 50, 0], [0, 50, 30, 50]]);
}

#[test]
fn with_shift_trim_extends_and_extend_trims() {
    let all = [[50.0, -30.0, 50.0, 30.0], [0.0, 10.0, 30.0, 10.0], [20.0, -20.0, 70.0, -20.0]];
    for (tool, at, to) in [("trim", Point2::new(28.0, 10.0), 1), ("extend", Point2::new(62.0, -20.0), 2)] {
        let mut r = rig(tool, &all);
        r.mods.shift = true;
        r.tap(at);
        r.mods.shift = false;
        assert_eq!(lines(&r)[to][2], 50, "{tool}");
    }
}

#[test]
fn an_edge_counts_as_if_it_were_drawn_on_when_that_is_asked_for() {
    let mut r = rig("extend", &[[50.0, 20.0, 50.0, 40.0], [0.0, 0.0, 30.0, 0.0]]);
    r.tap(Point2::new(28.0, 0.0));
    assert_eq!(lines(&r)[1], [0, 0, 30, 0]);
    assert!(r.pad.chrome().notice.unwrap().text.contains("Tab"));
    r.cmd(r#"{"do":"cycle"}"#);
    r.tap(Point2::new(28.0, 0.0));
    assert_eq!(lines(&r)[1], [0, 0, 50, 0]);
    let mut r = rig("trim", &[[20.0, 20.0, 20.0, 40.0], [0.0, 0.0, 30.0, 0.0]]);
    r.cmd(r#"{"do":"cycle"}"#);
    r.tap(Point2::new(26.0, 0.0));
    assert_eq!(lines(&r)[1], [0, 0, 20, 0]);
}
