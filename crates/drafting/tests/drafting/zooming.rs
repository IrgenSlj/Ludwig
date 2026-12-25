//! Zoom as a command (V190): Z, then a letter, or a window drawn by hand. Only the view moves: what is in hand stays.

use crate::rig::Rig;
use crate::rig::framed::framed;
use crate::rig::line::{answer, typed};
use ludwig_book::view::Viewport;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::gesture::{Mods, Phase};
use ludwig_sketchbook::pad::Pane;

const ROOM: (f64, f64) = (800.0, 600.0);

/// Ludwig on a new figure with these boxes on it, each from corner to corner, model mm.
fn drawn(boxes: &[[f64; 4]]) -> Rig {
    let mut r = framed();
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.cmd(r#"{"do":"new_figure","name":"Plan"}"#);
    for [a, b, c, d] in boxes {
        let args = ludwig_book::json::parse(&format!(r#"{{"corners":[[{a},{b}],[{c},{d}]]}}"#)).unwrap();
        let made = r.pad.call("rectangle", &args, vec![]).unwrap();
        let (base, id) = (made.base, made.id.clone());
        r.pad.commit_proposal(base, &id).unwrap();
    }
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    r
}

fn run(r: &mut Rig, id: &str) {
    r.cmd(&format!(r#"{{"do":"run","id":"{id}"}}"#));
}

/// Presses a letter as the page does: whatever command the keys give it now.
fn key(r: &mut Rig, letter: &str) {
    let chrome = r.pad.chrome();
    let bound = chrome.keys.iter().find(|k| k.chord == letter).unwrap_or_else(|| panic!("{letter} is no key now")).id;
    r.cmd(&format!(r#"{{"do":"run","id":"{bound}","key":"{letter}"}}"#));
}

fn view(r: &Rig) -> Viewport {
    *r.pad.viewport()
}

/// Whether the box fills four fifths of the window one way, in its middle.
fn fills(v: &Viewport, [a, b, c, d]: [f64; 4]) -> bool {
    let middle = v.to_screen(Point2::new((a + c) / 2.0, (b + d) / 2.0));
    let share = ((c - a) * v.px_per_unit / ROOM.0).max((d - b) * v.px_per_unit / ROOM.1);
    middle.distance(Point2::new(ROOM.0 / 2.0, ROOM.1 / 2.0)) < 1e-6 && (share - 0.8).abs() < 0.01
}

const HOUSE: [f64; 4] = [0.0, 0.0, 12000.0, 9000.0];
const ANNEX: [f64; 4] = [14000.0, 0.0, 20000.0, 6000.0];
const BOTH: [f64; 4] = [0.0, 0.0, 20000.0, 9000.0];

#[test]
fn z_and_a_letter_shows_all_the_selection_or_home() {
    let mut r = drawn(&[HOUSE, ANNEX]);
    r.cmd(r#"{"do":"zoom","k":3}"#);
    let near = view(&r);
    key(&mut r, "z");
    assert_eq!(view(&r), near, "it waits for the letter");
    assert!(r.pad.chrome().talk.wants.contains("window"), "and says so: {:?}", r.pad.chrome().talk);
    key(&mut r, "a");
    assert!(fills(&view(&r), BOTH), "{:?}", view(&r));
    assert!(
        !r.pad.chrome().keys.iter().any(|k| k.chord == "a" && k.id == "zoom_all"),
        "the letters are the tools' again"
    );

    r.pick(Point2::new(14000.0, 3000.0));
    assert_eq!(r.pad.chrome().status.selected, 1);
    key(&mut r, "z");
    key(&mut r, "s");
    assert!(fills(&view(&r), ANNEX), "{:?}", view(&r));
    key(&mut r, "z");
    key(&mut r, "h");
    assert!(fills(&view(&r), BOTH), "home is the view the drawing opens with");
    // Twice, or with Enter, it is the selection, or all where nothing is selected.
    key(&mut r, "z");
    key(&mut r, "z");
    assert!(fills(&view(&r), ANNEX));
    r.cmd(r#"{"do":"cancel"}"#);
    r.cmd(r#"{"do":"cancel"}"#);
    key(&mut r, "z");
    r.cmd(r#"{"do":"finish"}"#);
    assert!(fills(&view(&r), BOTH));
}

#[test]
fn home_is_what_the_person_set() {
    let mut r = drawn(&[HOUSE]);
    r.cmd(r#"{"do":"zoom","k":0.5}"#);
    run(&mut r, "set_home");
    let set = view(&r);
    r.cmd(r#"{"do":"pan_view","dx":300,"dy":100}"#);
    run(&mut r, "zoom_home");
    let now = view(&r);
    assert!(now.centre.distance(set.centre) < 1e-6 && (now.px_per_unit / set.px_per_unit - 1.0).abs() < 1e-9);
}

#[test]
fn a_window_drawn_after_z_fills_the_view_and_what_is_in_hand_goes_on() {
    let mut r = drawn(&[HOUSE]);
    run(&mut r, "zoom_all");
    r.cmd(r#"{"do":"pick","tool":"polyline"}"#);
    for at in [Point2::new(200.0, 200.0), Point2::new(300.0, 200.0)] {
        r.tap(r.pad.viewport().to_sheet(at));
    }
    let before = (r.pad.book().to_json(), view(&r));
    let (a, b) = (Point2::new(400.0, 150.0), Point2::new(600.0, 250.0));
    let ends = [a, b].map(|p| before.1.to_sheet(p));
    key(&mut r, "z");
    let _ = r.take_draft();
    r.ev(Phase::Move, a);
    r.ev(Phase::Down, a);
    r.ev(Phase::Move, b);
    assert!(r.take_draft().is_some_and(|parts| parts.len() > 1), "the window shows over the line in progress");
    r.ev(Phase::Up, b);
    let now = view(&r);
    // Twice as wide as high in a window of four by three: its width decides, edge to edge.
    let [a, b] = ends.map(|p| now.to_screen(p));
    assert!((a.x - 0.0).abs() < 1e-6 && (b.x - 800.0).abs() < 1e-6, "{a:?} {b:?}");
    assert!((a.y + b.y - 600.0).abs() < 1e-6, "in the middle: {a:?} {b:?}");
    assert_eq!(r.pad.book().to_json(), before.0, "nothing was drawn");
    assert_eq!(r.pad.chrome().current, "polyline");
    assert!(r.pad.chrome().keys.iter().any(|k| k.id == "close" && k.chord == "c"), "its line goes on");
    // The next press is the tool's.
    r.tap(now.to_sheet(Point2::new(100.0, 100.0)));
    r.cmd(r#"{"do":"finish"}"#);
    assert_ne!(r.pad.book().to_json(), before.0);
}

#[test]
fn two_clicks_draw_the_window_and_escape_lets_it_go() {
    let mut r = drawn(&[HOUSE]);
    run(&mut r, "zoom_all");
    let was = view(&r);
    key(&mut r, "z");
    key(&mut r, "w");
    let (a, b) = (Point2::new(600.0, 500.0), Point2::new(400.0, 350.0));
    r.ev(Phase::Down, a);
    r.ev(Phase::Up, a);
    assert_eq!(view(&r), was, "a click is the first corner");
    r.cmd(r#"{"do":"cancel"}"#);
    r.ev(Phase::Down, b);
    r.ev(Phase::Up, b);
    assert_eq!(view(&r), was, "let go, a click is the tool's");
    typed(&mut r, "zw");
    r.ev(Phase::Down, a);
    r.ev(Phase::Up, a);
    r.ev(Phase::Move, b);
    r.ev(Phase::Down, b);
    r.ev(Phase::Up, b);
    assert!((view(&r).px_per_unit / was.px_per_unit - 4.0).abs() < 1e-9, "{:?}", view(&r));
}

#[test]
fn the_same_is_typed_whole_or_in_two_words() {
    let mut r = drawn(&[HOUSE, ANNEX]);
    r.cmd(r#"{"do":"line","open":true}"#);
    for words in [&["za"][..], &["z", "a"], &["Z", ""], &["zoom all"], &["z", "all"], &["zh"], &["z", "h"], &["zs"]] {
        r.cmd(r#"{"do":"zoom","k":3}"#);
        for word in words {
            typed(&mut r, word);
        }
        assert!(fills(&view(&r), BOTH), "{words:?}: {}", answer(&r));
    }
    typed(&mut r, "z");
    let line = r.pad.chrome().line.unwrap();
    assert!(line.takes.contains("window"), "{}", line.takes);
    // Another command goes before it.
    typed(&mut r, "line");
    assert_eq!(r.pad.chrome().current, "line");
    assert!(!r.pad.chrome().talk.wants.contains("window"));
}

/// P goes back to the view before, and again to the one before that (V238). A turn of the wheel is one view.
#[test]
fn p_goes_back_through_the_views_that_stood() {
    let mut r = drawn(&[HOUSE, ANNEX]);
    run(&mut r, "zoom_all");
    let all = view(&r);
    r.pick(Point2::new(14000.0, 3000.0));
    run(&mut r, "zoom_selection");
    let annex = view(&r);
    r.t += 2000.0;
    for _ in 0..5 {
        r.t += 16.0;
        r.pad.wheel(Point2::new(300.0, 200.0), Point2::new(0.0, -40.0), Mods::default(), r.t);
    }
    assert_ne!(view(&r), annex);
    key(&mut r, "z");
    key(&mut r, "p");
    assert_eq!(view(&r), annex, "all of the wheel's turn at once");
    typed(&mut r, "zp");
    assert_eq!(view(&r), all);
    // Another size of the window is no view of its own.
    r.cmd(r#"{"do":"resize","width":700,"height":600}"#);
    run(&mut r, "zoom_window");
    typed(&mut r, "p");
    let back = view(&r);
    assert_eq!(back.at, Point2::new(350.0, 300.0));
    for _ in 0..40 {
        run(&mut r, "zoom_previous");
    }
    assert!(r.pad.chrome().notice.is_some_and(|n| n.text.contains("no view before")), "and says when there is none");
}

/// Two plans far apart open on one of them, the one with more in it; all is a letter away.
#[test]
fn of_drawings_far_apart_the_main_one_is_home() {
    let far = [200000.0, 0.0, 212000.0, 9000.0];
    let inner = [201000.0, 1000.0, 205000.0, 4000.0];
    let mut r = drawn(&[HOUSE, far, inner]);
    run(&mut r, "zoom_home");
    assert!(fills(&view(&r), far), "{:?}", view(&r));
    run(&mut r, "zoom_all");
    assert!(fills(&view(&r), [0.0, 0.0, 212000.0, 9000.0]), "{:?}", view(&r));
    let book = r.pad.book().to_json();
    r.pad.command(ludwig_sketchbook::pad::Command::Open { book }).unwrap();
    assert!(fills(&view(&r), far), "it opens there");
    let mut pane = Pane::default();
    pane.resize(ROOM.0, ROOM.1);
    assert!(pane.show(&r.pad, &r.pad.active_sheet().0));
    let [k, ..] = pane.view();
    assert_eq!(k, view(&r).matrix()[0], "in another view too");
}

/// A drawing that was fitted stays fitted when its part of the window gets another size, until the person moves it.
#[test]
fn a_fitted_drawing_is_fitted_again_in_a_smaller_part() {
    let mut r = drawn(&[HOUSE]);
    run(&mut r, "zoom_all");
    let whole = view(&r).px_per_unit;
    r.cmd(r#"{"do":"resize","width":400,"height":300}"#);
    assert!((view(&r).px_per_unit / whole - 0.5).abs() < 1e-9, "{:?}", view(&r));
    r.cmd(r#"{"do":"resize","width":800,"height":600}"#);
    assert!(fills(&view(&r), HOUSE), "and back");
    r.cmd(r#"{"do":"pan_view","dx":30,"dy":0}"#);
    let moved = view(&r);
    r.cmd(r#"{"do":"resize","width":400,"height":300}"#);
    assert_eq!((view(&r).px_per_unit, view(&r).centre), (moved.px_per_unit, moved.centre), "where the person left it");
    let mut pane = Pane::default();
    pane.resize(800.0, 600.0);
    pane.show(&r.pad, &r.pad.active_sheet().0);
    let k = pane.view()[0];
    pane.resize(400.0, 300.0);
    assert!((pane.view()[0] / k - 0.5).abs() < 1e-9);
}
