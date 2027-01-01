//! What is picked is of no view (2.25, V437): a line stays picked as another drawing comes in hand, lines of several drawings are picked
//! together in 3D, and each view lights what lies on its own.

use super::lines::{click, picked, window, with_a_line};
use super::{call, enter, notice, run, sight, stands, typed};
use crate::rig::Rig;
use crate::rig::framed::{commit, sid};
use crate::rig::p;
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::layer::{LayerDef, LayerId, Own};
use ludwig_book::model::{Anchor, ItemId, SheetKind};
use ludwig_book::paint::{Geom, Part};
use ludwig_book::{Point3, Vec3, figures};
use ludwig_math::sorted::sort_by;
use ludwig_sketchbook::pad::Pane;

/// On the ground of the frame's drawing, beside the posts.
const NEAR: [f64; 3] = [1000.0, 2000.0, 0.0];
/// On the sill's drawing, which lies in the same plane.
const FAR: [f64; 3] = [1000.0, 3000.0, 0.0];
/// On the front, which looks along the ground: over the posts.
pub(super) const UP: [f64; 3] = [1500.0, 0.0, 1000.0];
/// Where the three lines start.
const WAS: [[i64; 3]; 3] = [[0, 0, 1000], [0, 2000, 0], [0, 3000, 0]];

/// One line on each of two drawings, the one of the frame in hand, in 3D.
fn two() -> Rig {
    let mut r = with_a_line();
    r.cmd(r#"{"do":"points","all":"off"}"#); // `points.rs` has those of what is picked
    r.cmd(r#"{"do":"in_view","space":false}"#);
    open(&mut r, "sill");
    call(&mut r, "line", r#"{"refs":[[0,3000],[4000,3000]]}"#);
    open(&mut r, "frame");
    r.in_3d();
    r
}

/// The same and one on the front, all three picked in 3D, and with them the post at the second place.
pub(super) fn three() -> Rig {
    let mut r = two();
    r.cmd(r#"{"do":"in_view","space":false}"#);
    let frame =
        Frame::Plane { origin: Point3::new(0.0, 0.0, 0.0), u: Vec3::new(1.0, 0.0, 0.0), v: Vec3::new(0.0, 0.0, 1.0) };
    let anchor = Anchor::View { view: "front".into(), frame };
    commit(&mut r, vec![Edit::AddSheet { id: sid("front"), name: "Front".into(), kind: SheetKind::Paper, anchor }]);
    open(&mut r, "front");
    call(&mut r, "line", r#"{"refs":[[0,1000],[4000,1000]]}"#);
    open(&mut r, "frame");
    r.in_3d();
    assert_eq!(starts(&r), WAS);
    r
}

/// Picks all of them, one after another.
pub(super) fn pick_all(r: &mut Rig, more: bool) {
    click(r, NEAR, None, false);
    click(r, FAR, None, more);
    click(r, UP, None, more);
    click(r, FACE[0], Some((1, FACE)), more);
    assert_eq!(picked(r), (3, vec![1]), "{}", notice(r));
}

/// The south face of the post at the second place.
pub(super) const FACE: [[f64; 3]; 2] = [[4000.0, -40.0, 200.0], [0.0, -1.0, 0.0]];

/// Where each line that is 4 m long starts in the model, whole mm.
fn starts(r: &Rig) -> Vec<[i64; 3]> {
    let long = |line: &figures::Drawn| line.edges.iter().any(|[a, b]| (a.distance(*b) - 4000.0).abs() < 1.0);
    let at = |line: figures::Drawn| {
        let [a, b] = line.edges[0];
        let from = if a.x < b.x { a } else { b };
        [from.x, from.y, from.z].map(|n| n.round() as i64)
    };
    let mut all: Vec<_> = figures::drawn(r.pad.book(), false).into_iter().filter(long).map(at).collect();
    sort_by(&mut all, |a, b| a.cmp(b));
    all
}

pub(super) fn undo(r: &mut Rig) {
    r.cmd(r#"{"do":"undo"}"#);
}

pub(super) fn open(r: &mut Rig, sheet: &str) {
    r.cmd(&format!(r#"{{"do":"select","sheet":"{sheet}"}}"#));
}

fn in_hand(r: &Rig) -> String {
    r.pad.active_sheet().0.clone()
}

/// How far back the lines lie that 3D shows as picked.
fn lit_in_space(r: &Rig) -> Vec<i64> {
    let mut all: Vec<i64> = r.pad.space().map(|s| s.edges).unwrap_or_default().iter().map(|e| e[0].y as i64).collect();
    all.dedup();
    all
}

/// How many lines a view of the window shows as picked; none where that is no news.
fn lit(pane: &mut Pane, r: &Rig) -> Option<usize> {
    let drawn = |p: &&Part| !matches!(p.geom, Geom::Lit(_));
    Some(pane.take_scene(&r.pad).draft?.parts.iter().filter(drawn).count())
}

fn pane(r: &Rig, sheet: &str) -> Pane {
    let mut pane = Pane::default();
    pane.resize(300.0, 200.0);
    assert!(pane.show(&r.pad, sheet));
    pane
}

#[test]
fn a_line_stays_picked_as_another_drawing_comes_in_hand() {
    let mut r = two();
    click(&mut r, NEAR, None, false);
    r.in_2d();
    let (mut frame, mut sill) = (pane(&r, "frame"), pane(&r, "sill"));
    assert_eq!((lit(&mut frame, &r), lit(&mut sill, &r)), (Some(1), None), "it lies on the one alone");
    open(&mut r, "sill");
    assert_eq!((in_hand(&r).as_str(), picked(&r)), ("sill", (1, vec![])));
    assert_eq!((lit(&mut frame, &r), lit(&mut sill, &r)), (None, None), "nothing of it changed");
    assert_eq!(lit_in_space(&r), [2000], "3D shows it as before");
    open(&mut r, "frame");
    assert_eq!(picked(&r), (1, vec![]));
    r.pick(p(1000.0, 9000.0));
    assert_eq!(picked(&r), (0, vec![]), "a click beside all lets it go");
    assert_eq!(lit(&mut frame, &r), Some(0));
}

#[test]
fn a_click_on_another_drawing_lets_go_what_was_picked_and_with_shift_adds_to_it() {
    for shift in [false, true] {
        let mut r = two();
        click(&mut r, NEAR, None, false);
        r.in_2d();
        let mut sill = pane(&r, "sill");
        r.pad.work_in(&mut sill);
        assert_eq!((in_hand(&r).as_str(), picked(&r)), ("sill", (1, vec![])), "a view that is touched lets nothing go");
        r.mods.shift = shift;
        r.pick(p(1000.0, 3000.0));
        assert_eq!(picked(&r).0, 1 + usize::from(shift), "with Shift: {shift}");
        assert_eq!(lit_in_space(&r), if shift { vec![3000, 2000] } else { vec![3000] });
    }
}

#[test]
fn undo_lets_go_the_line_that_it_takes_away_wherever_it_lies() {
    let mut r = two();
    click(&mut r, FAR, None, false);
    open(&mut r, "frame");
    assert_eq!(picked(&r).0, 1);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(picked(&r).0, 0);
}

#[test]
fn lines_of_two_drawings_are_picked_together_in_3d() {
    let mut r = two();
    click(&mut r, NEAR, None, false);
    click(&mut r, FAR, None, true);
    assert_eq!((in_hand(&r).as_str(), picked(&r)), ("frame", (2, vec![])), "{}", notice(&mut r));
    assert_eq!(lit_in_space(&r), [2000, 3000]);
    click(&mut r, NEAR, None, true);
    assert_eq!(lit_in_space(&r), [3000], "once more lets it go");
    click(&mut r, NEAR, None, false);
    assert_eq!(
        (in_hand(&r).as_str(), lit_in_space(&r)),
        ("frame", vec![2000]),
        "without Shift it is the one thing picked"
    );
}

#[test]
fn a_window_in_3d_takes_the_lines_of_every_drawing() {
    let mut r = two();
    window(&mut r, [-100.0, 3100.0], [4100.0, 1900.0], &[1]);
    assert_eq!(picked(&r), (2, vec![1]));
    assert_eq!(lit_in_space(&r), [2000, 3000]);
    assert_eq!(notice(&mut r), "", "none was left");
    window(&mut r, [-100.0, 3100.0], [4100.0, 2900.0], &[]);
    assert_eq!((in_hand(&r).as_str(), picked(&r)), ("sill", (1, vec![])), "the drawing of the lines comes in hand");
}

#[test]
fn delete_takes_all_that_is_picked_and_one_undo_brings_it_back() {
    for flat in [false, true] {
        let mut r = three();
        pick_all(&mut r, true);
        if flat {
            r.in_2d();
        }
        r.cmd(r#"{"do":"run","id":"delete","key":"delete"}"#);
        assert_eq!((starts(&r), stands(&r).len()), (vec![], 3), "flat: {flat}, {}", notice(&mut r));
        assert_eq!(picked(&r), (0, vec![]));
        undo(&mut r);
        assert_eq!((starts(&r), stands(&r).len()), (WAS.to_vec(), 4), "flat: {flat}");
    }
}

/// Delete asks in 3D as it does on a drawing, and takes lines and solids (V453): by its letter and by its word. Its key alone does nothing.
#[test]
fn delete_begun_first_in_3d_asks_for_lines_and_solids() {
    for word in [false, true] {
        let mut r = three();
        r.cmd(r#"{"do":"run","id":"delete","key":"delete"}"#);
        assert_eq!(super::wants(&r), "", "the key asks for nothing");
        if word {
            typed(&mut r, "e");
        } else {
            r.cmd(r#"{"do":"run","id":"delete","key":"e"}"#);
        }
        assert_eq!(super::wants(&r), "Pick what to delete · Enter deletes · Esc cancels", "word: {word}");
        pick_all(&mut r, false);
        enter(&mut r);
        assert_eq!((starts(&r), stands(&r).len()), (vec![], 3), "word: {word}, {}", notice(&mut r));
        undo(&mut r);
        assert_eq!((starts(&r), stands(&r).len()), (WAS.to_vec(), 4), "word: {word}");
    }
}

/// Each goes as far in the model, whatever its drawing: what is along one is off the plane of another.
#[test]
fn move_takes_all_that_is_picked_by_one_way_in_the_model() {
    for flat in [false, true] {
        for (to, by) in [("0,500", [0, 500, 0]), ("200,0", [200, 0, 0]), ("0,0,300", [0, 0, 300])] {
            if flat && by[2] != 0 {
                continue;
            }
            let mut r = three();
            pick_all(&mut r, true);
            if flat {
                r.in_2d();
            }
            run(&mut r, "move");
            typed(&mut r, "0,0");
            typed(&mut r, to);
            let gone = |at: [i64; 3]| [at[0] + by[0], at[1] + by[1], at[2] + by[2]];
            assert_eq!(starts(&r), WAS.map(gone), "{to}, flat: {flat}, {}", notice(&mut r));
            assert_eq!(stands(&r)[1], gone([1000, 0, 0]), "{to}, flat: {flat}");
            undo(&mut r);
            assert_eq!((starts(&r), stands(&r)[1]), (WAS.to_vec(), [1000, 0, 0]), "{to}, flat: {flat}");
        }
    }
}

#[test]
fn what_a_move_takes_from_other_drawings_shows_in_the_model_on_its_way() {
    let mut r = three();
    pick_all(&mut r, true);
    run(&mut r, "move");
    typed(&mut r, "0,0");
    sight(&mut r, [0.0, 500.0, 0.0], false, false);
    let shown = r.pad.space().expect("it shows").edges;
    for [x, y, z] in WAS {
        let there = |e: &[Point3; 2]| e.iter().any(|p| (p.x, p.y, p.z) == (x as f64, y as f64 + 500.0, z as f64));
        assert!(shown.iter().any(there), "{x}, {y}, {z}: {shown:?}");
    }
}

#[test]
fn copy_leaves_them_all_and_one_undo_takes_the_copies_away() {
    let mut r = three();
    pick_all(&mut r, true);
    run(&mut r, "copy");
    typed(&mut r, "0,0");
    typed(&mut r, "0,500");
    enter(&mut r);
    assert_eq!(starts(&r), [[0, 0, 1000], [0, 500, 1000], [0, 2000, 0], [0, 2500, 0], [0, 3000, 0], [0, 3500, 0]]);
    assert_eq!(stands(&r).last(), Some(&[1000, 500, 0]));
    undo(&mut r);
    assert_eq!((starts(&r), stands(&r).len()), (WAS.to_vec(), 4));
}

/// What lies on a locked layer stays, on whichever drawing it is, and the rest goes (V226).
#[test]
fn what_is_locked_on_another_drawing_stays_and_is_told_of() {
    let locked = || {
        let mut r = three();
        let id = LayerId("walls".into());
        let far = r.pad.book().sheet(&sid("sill")).unwrap().live().last().unwrap().meta.id.clone();
        let def = LayerDef::new("Walls".into());
        commit(
            &mut r,
            vec![
                Edit::AddLayer { id: id.clone(), def: def.clone() },
                Edit::Lay { sheet: sid("sill"), id: ItemId(far), layer: Some(id.clone()), own: Own::default() },
            ],
        );
        commit(&mut r, vec![Edit::SetLayer { id, def: LayerDef { locked: true, ..def } }]);
        r.in_3d();
        pick_all(&mut r, true);
        r
    };
    let mut r = locked();
    run(&mut r, "move");
    typed(&mut r, "0,0");
    typed(&mut r, "0,500");
    assert_eq!(starts(&r), [[0, 500, 1000], [0, 2500, 0], [0, 3000, 0]]);
    assert_eq!(stands(&r)[1], [1000, 500, 0]);
    let mut r = locked();
    r.cmd(r#"{"do":"run","id":"delete","key":"delete"}"#);
    assert_eq!((starts(&r), stands(&r).len()), (vec![[0, 3000, 0]], 3));
    assert!(notice(&mut r).contains("Walls is locked"), "{}", notice(&mut r));
}

/// With nothing of the drawing in hand among them, and picked before the command or after it.
#[test]
fn lines_of_another_drawing_go_alone_picked_before_or_after() {
    for first in [false, true] {
        for (id, to, left) in [
            ("move", "0,500", vec![[0, 0, 1000], [0, 2000, 0], [0, 3500, 0]]),
            ("copy", "0,500", vec![[0, 0, 1000], [0, 2000, 0], [0, 3000, 0], [0, 3500, 0]]),
            ("delete", "", vec![[0, 0, 1000], [0, 2000, 0]]),
        ] {
            let mut r = three();
            let pick = |r: &mut Rig| click(r, FAR, None, false);
            if first {
                pick(&mut r);
            }
            run(&mut r, id);
            if !first {
                pick(&mut r);
                enter(&mut r);
            }
            if !to.is_empty() {
                typed(&mut r, "0,0");
                typed(&mut r, to);
            }
            assert_eq!(starts(&r), left, "{id}, picked first: {first}, {}", notice(&mut r));
        }
    }
}

/// A page stands nowhere in the model, so its lines go no way there, and nothing goes without them.
#[test]
fn a_line_on_a_page_does_not_go_with_the_model() {
    let mut r = three();
    r.in_2d();
    let page = Edit::AddSheet { id: sid("page"), name: "Page".into(), kind: SheetKind::Paper, anchor: Anchor::PAGE };
    commit(&mut r, vec![page]);
    open(&mut r, "page");
    call(&mut r, "line", r#"{"refs":[[0,0],[100,0]]}"#);
    r.cmd(r#"{"do":"run","id":"select_all"}"#);
    open(&mut r, "frame");
    r.in_3d();
    click(&mut r, NEAR, None, true);
    assert_eq!(picked(&r).0, 2);
    run(&mut r, "move");
    typed(&mut r, "0,0");
    typed(&mut r, "0,500");
    assert_eq!(starts(&r), WAS);
    assert!(notice(&mut r).contains("no place in the model"), "{}", notice(&mut r));
}
