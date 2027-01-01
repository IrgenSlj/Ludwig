//! Hatches and texts in 3D (2.33): they lie where they were drawn on Top, and are picked, moved and deleted there. The view looks from
//! the south, aslant, as in the tests beside this one.

use super::lines::{click, picked, window};
use super::{call, posts, run, typed};
use crate::rig::Rig;
use ludwig_book::figures;
use ludwig_book::model::{Body, Item};

/// Beside the posts an area 1000 deep from 0 to 4000, filled, in no outline of its own, and a text in the middle of a place behind it.
fn with_areas() -> Rig {
    let mut r = posts();
    r.cmd(r#"{"do":"in_view","space":false}"#);
    call(&mut r, "rectangle", r#"{"corners":[[0,2000],[4000,3000]]}"#);
    call(&mut r, "hatch", r#"{"at":[10,2010],"material":"LW-METAL"}"#);
    call(&mut r, "text", r#"{"start":[0,5000],"height":400,"text":"Hall"}"#);
    r.in_3d();
    r
}

fn of(r: &Rig, which: fn(&Body) -> bool) -> Vec<Item> {
    let sheets = r.pad.book().sheets.iter();
    sheets.flat_map(|s| s.live().filter(|i| which(&i.body)).cloned()).collect()
}

fn hatches(r: &Rig) -> usize {
    of(r, |b| matches!(b, Body::Hatch(_))).len()
}

fn texts(r: &Rig) -> usize {
    of(r, |b| matches!(b, Body::Note(_))).len()
}

#[test]
fn a_hatch_and_a_text_of_a_plan_lie_in_3d() {
    let r = with_areas();
    let shown = figures::painted(r.pad.book(), false);
    let corners = || shown.areas.iter().flat_map(|(_, faces)| faces).flat_map(|f| f.corners);
    assert_eq!(corners().count(), 6, "two triangles");
    assert!(corners().all(|p| p.z == 0.0 && (2000.0..=3000.0).contains(&p.y)));
    let mut rim = shown.pieces.iter().flat_map(|p| p.ends).filter(|p| (1900.0..3100.0).contains(&p.y));
    assert!(rim.all(|p| [0.0, 4000.0].contains(&p.x) && [2000.0, 3000.0].contains(&p.y)), "its outline by its middle");
    let letters = shown.pieces.iter().flat_map(|p| p.ends).filter(|p| p.y > 4000.0);
    let (count, high) = letters.fold((0, [f64::MAX, f64::MIN]), |(n, [a, b]), p| (n + 1, [a.min(p.y), b.max(p.y)]));
    assert!(count > 8 && high[1] - high[0] > 300.0, "{count} ends, {high:?}");
}

#[test]
fn a_click_in_a_hatch_or_a_text_picks_it_and_it_is_marked() {
    let mut r = with_areas();
    click(&mut r, [1000.0, 2500.0, 0.0], None, false);
    assert_eq!(picked(&r), (1, vec![]), "far from any line of it");
    let rim = r.pad.space().expect("it is marked in 3D").edges;
    assert_eq!(rim.len(), 4, "by its rim");
    r.cmd(r#"{"do":"run","id":"delete"}"#);
    assert_eq!((hatches(&r), texts(&r)), (0, 1));
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(hatches(&r), 1);
    let text = figures::drawn(r.pad.book(), false).into_iter().find(|d| d.edges.iter().flatten().all(|p| p.y > 4000.0));
    let [a, _, c] = text.expect("the text is there").area[0];
    click(&mut r, [(a.x + c.x) / 2.0, (a.y + c.y) / 2.0, 0.0], None, false);
    assert_eq!(picked(&r), (1, vec![]));
    r.cmd(r#"{"do":"run","id":"delete"}"#);
    assert_eq!((hatches(&r), texts(&r)), (1, 0));
}

#[test]
fn a_line_on_a_hatch_comes_before_it_and_a_face_before_both_hides_them() {
    let mut r = with_areas();
    let drawn = |r: &Rig| {
        let id = r.pad.space().map(|s| s.edges.len());
        (picked(r), id)
    };
    // The outline of the hatch is a line of its own on its rim.
    click(&mut r, [1000.0, 2004.0, 0.0], None, false);
    let first = drawn(&r);
    click(&mut r, [1000.0, 2004.0, 0.0], None, false);
    assert_eq!((first.0, drawn(&r).0), ((1, vec![]), (1, vec![])), "the line, then the hatch under it");
    r.cmd(r#"{"do":"run","id":"delete"}"#);
    assert_eq!(hatches(&r), 0);
    r.cmd(r#"{"do":"undo"}"#);
    let before = [[1000.0, 1700.0, 400.0], [0.0, -1.0, 0.0]];
    click(&mut r, before[0], Some((1, before)), false);
    assert_eq!(picked(&r), (0, vec![1]), "a face stands before it");
}

#[test]
fn a_hatch_that_is_picked_in_3d_is_moved_there() {
    let mut r = with_areas();
    click(&mut r, [1000.0, 2500.0, 0.0], None, false);
    run(&mut r, "move");
    typed(&mut r, "0,0,0");
    typed(&mut r, "0,0,500");
    let shown = figures::painted(r.pad.book(), false);
    let corners = || shown.areas.iter().flat_map(|(_, faces)| faces).flat_map(|f| f.corners);
    assert!(corners().count() == 6 && corners().all(|p| p.z == 500.0), "{shown:?}");
}

#[test]
fn a_window_within_a_hatch_touches_it_and_one_round_it_holds_it() {
    let mut r = with_areas();
    window(&mut r, [1500.0, 2600.0], [1000.0, 2400.0], &[]);
    assert_eq!(picked(&r), (1, vec![]), "to the left: what it touches");
    window(&mut r, [1000.0, 2600.0], [1500.0, 2400.0], &[]);
    assert_eq!(picked(&r), (0, vec![]), "to the right: it is not wholly inside");
    window(&mut r, [-100.0, 3100.0], [4100.0, 1900.0], &[]);
    assert_eq!(picked(&r), (2, vec![]), "with its outline");
}

/// Two lines 20 mm apart, 10 px here: each is the one that a click on it picks.
#[test]
fn two_lines_close_together_are_told_apart() {
    let mut r = posts();
    r.cmd(r#"{"do":"in_view","space":false}"#);
    call(&mut r, "line", r#"{"refs":[[0,2000],[4000,2000]]}"#);
    call(&mut r, "line", r#"{"refs":[[0,2020],[4000,2020]]}"#);
    r.in_3d();
    for y in [2000.0, 2020.0] {
        for aside in [-4.0, 0.0, 4.0] {
            click(&mut r, [1000.0, 5000.0, 0.0], None, false);
            click(&mut r, [1000.0, y + aside, 0.0], None, false);
            let edges = r.pad.space().expect("one is picked").edges;
            assert!(edges.iter().flatten().all(|p| p.y == y), "{y} {aside}: {edges:?}");
        }
    }
}
