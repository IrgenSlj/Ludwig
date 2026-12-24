//! The other 2D views of a split window (W3a): each has its own sheet and place, follows the book in the step of each change,
//! and becomes the one worked on without losing either place.

use crate::rig::Rig;
use crate::rig::framed::{commit, framed, sid};
use ludwig_book::edit::Edit;
use ludwig_book::model::ItemId;
use ludwig_sketchbook::gesture::{Mods, Phase};
use ludwig_sketchbook::pad::Pane;
use ludwig_sketchbook::{Point2, Vec2};

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn pane(r: &Rig, sheet: &str) -> Pane {
    let mut pane = Pane::default();
    pane.resize(300.0, 200.0);
    assert!(pane.show(&r.pad, sheet));
    pane
}

/// The frame's figure in the pane, the sill worked on.
fn rig() -> Rig {
    let mut r = framed();
    r.cmd(r#"{"do":"select","sheet":"sill"}"#);
    r
}

#[test]
fn a_change_reaches_a_pane_in_the_same_call_and_an_unchanged_book_sends_nothing() {
    let mut r = rig();
    let mut other = pane(&r, "frame");
    assert_eq!(other.take_scene(&r.pad).upserts.len(), 2, "the outline and the opening");
    assert!(other.take_scene(&r.pad).is_empty());
    r.ev(Phase::Move, p(300.0, 300.0));
    assert!(other.take_scene(&r.pad).is_empty(), "a hover on the worked view is no news");

    let gone = Edit::Delete { sheet: sid("frame"), id: ItemId("opening".into()) };
    commit(&mut r, vec![gone]);
    let delta = other.take_scene(&r.pad);
    assert_eq!((delta.removes.len(), delta.upserts.len()), (1, 0), "only what changed is sent");
    assert!(!pane(&r, "frame").show(&r.pad, "no such sheet"));
}

#[test]
fn a_pane_opens_with_all_of_its_drawing_in_sight_and_moves_on_its_own() {
    let r = rig();
    let mut other = pane(&r, "frame");
    let at = |m: [f64; 6], x: f64, y: f64| p(m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]);
    let (low, high) = (at(other.view(), 0.0, 0.0), at(other.view(), 1200.0, 1450.0));
    assert!(
        (low.y - high.y - 160.0).abs() < 1.0,
        "four fifths of its height, its lines' width counted: {low:?} {high:?}"
    );
    assert!(((low.x + high.x) / 2.0 - 150.0).abs() < 1e-9, "in its middle");

    let worked = r.pad.view();
    other.wheel(p(150.0, 100.0), p(10.0, 0.0), Mods::default());
    assert!((at(other.view(), 0.0, 0.0) - low - Vec2::new(-10.0, 0.0)).length() < 1e-9);
    assert_eq!(r.pad.view(), worked);
}

#[test]
fn working_in_a_pane_swaps_the_two_and_each_keeps_its_place() {
    let mut r = rig();
    let mut other = pane(&r, "frame");
    let (scale, home) = (r.pad.viewport().px_per_unit, r.pad.viewport().centre);
    let theirs = other.view()[0];
    r.pad.work_in(&mut other);
    assert_eq!((r.pad.active_sheet(), other.sheet()), (&sid("frame"), &sid("sill")));
    assert_eq!((r.pad.viewport().px_per_unit, other.view()[0]), (theirs, scale));
    assert_eq!(r.pad.viewport().centre, p(600.0, 725.0), "the middle of the pane's drawing is the middle now");
    r.pad.work_in(&mut other);
    assert_eq!((r.pad.active_sheet(), r.pad.viewport().px_per_unit), (&sid("sill"), scale));
    assert_eq!(r.pad.viewport().centre, home);
}

#[test]
fn the_same_sheet_may_be_seen_twice_near_and_far() {
    let mut r = rig();
    let mut near = pane(&r, "sill");
    near.wheel(p(150.0, 100.0), p(0.0, -500.0), Mods { ctrl: true, ..Mods::default() });
    let (close, far) = (near.view()[0], r.pad.viewport().px_per_unit);
    assert!(close != far);
    r.pad.work_in(&mut near);
    assert_eq!((r.pad.viewport().px_per_unit, near.view()[0]), (close, far));
}

/// The window went along with a program to the sheet that another part shows: that part is worked on from where it shows the
/// sheet, the other one keeps what the person was on, and no hand of theirs was in it.
#[test]
fn a_part_takes_over_where_the_window_went_along_to_its_sheet() {
    let mut r = rig();
    let mut other = pane(&r, "frame");
    other.wheel(p(150.0, 100.0), p(0.0, -200.0), Mods { ctrl: true, ..Mods::default() });
    let (theirs, mine) = (other.view()[0], r.pad.viewport().px_per_unit);
    r.cmd(r#"{"do":"ai","follow":true}"#);
    r.pad.answer(r#"{"ask":"read","known":null,"on":"frame"}"#);
    assert_eq!((r.pad.active_sheet(), r.pad.chrome().ai.along), (&sid("frame"), true));
    r.pad.work_in(&mut other);
    assert_eq!((r.pad.active_sheet(), other.sheet()), (&sid("frame"), &sid("sill")));
    assert_eq!((r.pad.viewport().px_per_unit, other.view()[0]), (theirs, mine), "each keeps its place");
    assert!(r.pad.chrome().ai.along, "the window still goes along");
    r.pad.work_in(&mut other);
    let ai = r.pad.chrome().ai;
    assert_eq!((r.pad.active_sheet(), ai.along), (&sid("sill"), false), "a press in the other part is the hand");
    assert_eq!(ai.away, Some(sid("frame")));
}

#[test]
fn a_fit_fills_the_part_of_the_window_that_is_worked_in() {
    let mut r = rig();
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    r.cmd(r#"{"do":"resize","width":400,"height":600,"from":[400,0]}"#);
    r.cmd(r#"{"do":"run","id":"zoom_selection"}"#);
    let on = |x, y| r.pad.viewport().to_screen(p(x, y));
    let (low, high) = (on(0.0, 0.0), on(1200.0, 1450.0));
    assert!(low.x > 400.0 && high.x < 800.0 && high.y > 0.0 && low.y < 600.0, "{low:?} {high:?}");
    assert!((high.x - low.x - 320.0).abs() < 1.0, "four fifths of its width: {low:?} {high:?}");
}
