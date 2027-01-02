//! The other 2D views of a split window (W3a): each has its own sheet and place, follows the book in the step of each change,
//! and becomes the one worked on without losing either place.

use crate::rig::Rig;
use crate::rig::framed::{commit, framed, sid};
use crate::rig::p;
use ludwig_book::edit::Edit;
use ludwig_book::model::ItemId;
use ludwig_book::paint::{Geom, Part, SELECT};
use ludwig_sketchbook::Vec2;
use ludwig_sketchbook::gesture::{Mods, Phase};
use ludwig_sketchbook::pad::Pane;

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

/// Two views of one drawing are one place to draw: a line begun in the one has its second point in the other.
#[test]
fn a_line_begun_goes_on_in_another_view_of_its_drawing() {
    let mut r = rig();
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.in_2d();
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    r.cmd(r#"{"do":"pick","tool":"line"}"#);
    let had = r.sheet().items.len();
    let mut near = pane(&r, "sill");
    r.tap(p(2000.0, 2000.0));
    assert!(r.pad.chrome().begun);
    r.pad.work_in(&mut near);
    assert!(r.pad.chrome().begun, "nothing was let go");
    r.tap(p(3000.0, 2500.0));
    assert_eq!(r.sheet().items.len(), had + 1);
}

/// From 3D to the drawing beside it (V271): a command that has its solid and waits for a place goes on there. With nothing under way
/// the drawing has the tool back that it was left with.
#[test]
fn a_command_begun_in_3d_goes_on_in_the_drawing_beside_it() {
    let mut r = rig();
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    r.cmd(r#"{"do":"row","id":"extrude","sheet":"frame","args":{"outline":"outline","depth":10,"holes":[],"name":"Leaf"}}"#);
    let leaf = r.pad.book().parts.last().unwrap().meta.id.clone();
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.in_2d();
    r.cmd(r#"{"do":"pick","tool":"polyline"}"#);
    let mut beside = pane(&r, "frame");
    let there_and_back = |r: &mut Rig, beside: &mut Pane, tool: &str| {
        r.pad.work_in(beside);
        r.in_3d();
        r.cmd(&format!(r#"{{"do":"pick","tool":"{tool}"}}"#));
        r.cmd(&format!(r#"{{"do":"part","part":"{}"}}"#, leaf));
        // At rest Enter would start the last command again, and the solid that is picked would stay in hand on the drawing.
        r.cmd(if tool == "select" { r#"{"do":"cancel"}"# } else { r#"{"do":"finish"}"# });
        r.pad.work_in(beside);
        r.in_2d();
        r.pad.chrome()
    };
    // The solid goes where its outline goes.
    let outline = |r: &Rig| r.sheet().live().find(|i| i.meta.id == "outline").unwrap().body.clone();
    let (at, stood) = (r.pad.view(), outline(&r));
    let now = there_and_back(&mut r, &mut beside, "move");
    assert_eq!((now.tool, now.aims), ("move", true), "{:?}", now.talk);
    assert_eq!(r.pad.view(), at, "and the drawing is seen from where it was");
    r.tap(p(0.0, 0.0));
    r.tap(p(0.0, 725.0)); // the middle of its left edge
    let by_hand = outline(&r);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(outline(&r), stood);
    r.cmd(r#"{"do":"row","id":"move","sheet":"frame","args":{"parts":["Leaf"],"base":[0,0],"target":[0,725]}}"#);
    assert_eq!(outline(&r), by_hand, "as a call moves it");
    r.cmd(r#"{"do":"cancel"}"#);
    r.cmd(r#"{"do":"pick","tool":"polyline"}"#);
    let now = there_and_back(&mut r, &mut beside, "select");
    assert_eq!(now.tool, "polyline");
}

/// What is picked is of no view: it is in hand on the drawing beside 3D too, and the tool for it with it (V412).
#[test]
fn a_solid_picked_in_3d_stays_in_hand_on_the_drawing_beside_it() {
    let mut r = rig();
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    r.cmd(r#"{"do":"row","id":"extrude","sheet":"frame","args":{"outline":"outline","depth":10,"holes":[],"name":"Leaf"}}"#);
    let leaf = r.pad.book().parts.last().unwrap().meta.id.clone();
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.in_2d();
    r.cmd(r#"{"do":"pick","tool":"polyline"}"#);
    let mut beside = pane(&r, "frame");
    r.pad.work_in(&mut beside);
    r.in_3d();
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    r.cmd(&format!(r#"{{"do":"part","part":"{leaf}"}}"#));
    r.pad.work_in(&mut beside);
    r.in_2d();
    assert_eq!((r.pad.chrome().tool, r.pad.chrome().solids.len()), ("select", 1));
}

/// What a view of the window shows as picked.
fn lit(other: &mut Pane, r: &Rig) -> Option<Vec<Part>> {
    let parts = other.take_scene(&r.pad).draft?.parts;
    assert!(parts.iter().all(|p| p.colour == SELECT), "all in the colour of picking");
    Some(parts)
}

/// A line that is picked is lit in another view of its drawing too, with the same colour, and sent once (V437).
#[test]
fn a_line_picked_in_one_view_is_lit_in_the_other_of_its_drawing() {
    let mut r = rig();
    r.cmd(r#"{"do":"points","all":"off"}"#); // `points.rs` has those of what is picked
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.in_2d();
    r.cmd(r#"{"do":"row","id":"line","sheet":"sill","args":{"refs":[[2000,2000],[3000,2000]]}}"#);
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    let (mut same, mut else_where) = (pane(&r, "sill"), pane(&r, "frame"));
    for other in [&mut same, &mut else_where] {
        assert!(lit(other, &r).is_none(), "nothing is picked");
    }
    r.pick(p(2500.0, 2000.0));
    assert_eq!(r.pad.chrome().status.selected, 1);
    let here = r.take_draft().expect("lit where it was picked");
    assert_eq!(lit(&mut same, &r).as_deref(), Some(&here[..]), "the same in both");
    assert!(lit(&mut same, &r).is_none(), "and sent once");
    assert!(lit(&mut else_where, &r).is_none(), "it is no line of the other drawing");
    r.cmd(r#"{"do":"cancel"}"#);
    assert_eq!(lit(&mut same, &r).map(|p| p.len()), Some(0), "let go, it is let go in both");
}

/// A solid is lit in each view that shows it, picked by itself or by its outline.
#[test]
fn a_solid_is_lit_in_every_view_that_shows_it() {
    let mut r = rig();
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.cmd(r#"{"do":"row","id":"extrude","sheet":"frame","args":{"outline":"outline","depth":10,"holes":[],"name":"Leaf"}}"#);
    let leaf = r.pad.book().parts.last().unwrap().meta.id.clone();
    let mut on = pane(&r, "frame");
    lit(&mut on, &r);
    r.in_3d();
    r.cmd(&format!(r#"{{"do":"part","part":"{leaf}"}}"#));
    assert_eq!(
        lit(&mut on, &r).map(|p| p.iter().filter(|p| matches!(p.geom, Geom::Path { .. })).count()),
        Some(1),
        "its outline on the drawing it was made on"
    );
    r.cmd(r#"{"do":"cancel"}"#);
    assert_eq!(lit(&mut on, &r).map(|p| p.len()), Some(0));
}

/// A right click on a zoom key goes for every view (V437): each shows its own, and goes back by itself.
#[test]
fn every_view_goes_a_way_of_zoom_with_the_others() {
    let r = rig();
    let mut other = pane(&r, "frame");
    let home = other.view();
    other.zoom(&r.pad, "zoom_in");
    let near = other.view();
    assert!(near[0] > home[0], "closer");
    other.wheel(p(150.0, 100.0), p(400.0, 300.0), Mods::default());
    other.zoom(&r.pad, "zoom_extents");
    let all = other.view();
    let at = |x: f64, y: f64| p(all[0] * x + all[2] * y + all[4], all[1] * x + all[3] * y + all[5]);
    let (low, high) = (at(0.0, 0.0), at(1200.0, 1450.0));
    assert!((low.y - high.y - 160.0).abs() < 1.0 && ((low.x + high.x) / 2.0 - 150.0).abs() < 1.0, "{low:?} {high:?}");
    other.zoom(&r.pad, "zoom_previous");
    other.zoom(&r.pad, "zoom_previous");
    assert_eq!(other.view(), home, "each step back is its own");
    other.zoom(&r.pad, "zoom_previous");
    assert_eq!(other.view(), home, "and before the first there is none");
    other.zoom(&r.pad, "zoom_next");
    other.zoom(&r.pad, "zoom_next");
    assert_eq!(other.view(), all, "and forward again");
}
