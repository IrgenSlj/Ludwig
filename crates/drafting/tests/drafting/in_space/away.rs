//! What is picked is of no view (2.25, V437): a line stays picked as another drawing comes in hand, lines of several drawings are picked
//! together in 3D, and each view lights what lies on its own.

use super::lines::{click, picked, window, with_a_line};
use super::{call, notice};
use crate::rig::Rig;
use crate::rig::p;
use ludwig_book::paint::{Geom, Part};
use ludwig_sketchbook::pad::Pane;

/// On the ground of the frame's drawing, beside the posts.
const NEAR: [f64; 3] = [1000.0, 2000.0, 0.0];
/// On the sill's drawing, which lies in the same plane.
const FAR: [f64; 3] = [1000.0, 3000.0, 0.0];

/// One line on each of two drawings, the one of the frame in hand, in 3D.
fn two() -> Rig {
    let mut r = with_a_line();
    r.cmd(r#"{"do":"in_view","space":false}"#);
    open(&mut r, "sill");
    call(&mut r, "line", r#"{"refs":[[0,3000],[4000,3000]]}"#);
    open(&mut r, "frame");
    r.in_3d();
    r
}

fn open(r: &mut Rig, sheet: &str) {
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
