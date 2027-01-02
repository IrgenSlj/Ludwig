//! Zoom as a command (V190): Z typed, then a letter, or a window drawn by hand; the key Z alone is at once (V423). Only the view moves: what is in hand stays.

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

/// With the line closed the key Z waits for nothing (V423): what is selected, or with nothing selected all that is drawn.
#[test]
fn the_key_z_shows_the_selection_or_the_extents_at_once() {
    let mut r = drawn(&[HOUSE, ANNEX]);
    r.cmd(r#"{"do":"zoom","k":3}"#);
    key(&mut r, "z");
    assert!(fills(&view(&r), BOTH), "{:?}", view(&r));
    assert!(!r.pad.chrome().zooming, "it waits for no letter");
    r.pick(Point2::new(14000.0, 3000.0));
    assert_eq!(r.pad.chrome().status.selected, 1);
    key(&mut r, "z");
    assert!(fills(&view(&r), ANNEX), "{:?}", view(&r));
    assert_eq!(r.pad.chrome().status.selected, 1, "it stays selected");
}

/// Typed, Z begins Zoom, which takes a letter: A, E, S, H or P.
#[test]
fn z_typed_and_a_letter_shows_all_the_extents_or_the_selection() {
    let mut r = drawn(&[HOUSE, ANNEX]);
    r.cmd(r#"{"do":"line","open":true}"#);
    r.cmd(r#"{"do":"zoom","k":3}"#);
    let near = view(&r);
    typed(&mut r, "z");
    assert_eq!(view(&r), near, "it waits for the letter");
    let takes = r.pad.chrome().line.takes;
    for way in ["window", "A all", "page", "S selection", "H home", "P previous"] {
        assert!(takes.contains(way), "and says so: {takes}");
    }
    typed(&mut r, "a");
    assert!(fills(&view(&r), BOTH), "{:?}", view(&r));
    typed(&mut r, "z");
    typed(&mut r, "p");
    assert_eq!(view(&r), near);
    r.pick(Point2::new(14000.0, 3000.0));
    for (letter, shown) in [("s", ANNEX), ("e", BOTH), ("", ANNEX)] {
        typed(&mut r, "z");
        typed(&mut r, letter);
        assert!(fills(&view(&r), shown), "{letter}: {:?}", view(&r));
    }
}

/// On a page all is what is drawn, as the extents are (V625), and the word page shows its paper too; an empty page shows its paper
/// for each.
#[test]
fn the_extents_of_a_page_are_what_is_drawn_on_it() {
    let mut r = drawn(&[]);
    r.cmd(r#"{"do":"new_sheet","kind":"paper","name":"Page"}"#);
    r.cmd(&format!(r#"{{"do":"look","sheet":"{}","format":"A1"}}"#, r.pad.active_sheet().0));
    typed(&mut r, "za");
    let paper = view(&r);
    r.cmd(r#"{"do":"zoom","k":3}"#);
    typed(&mut r, "ze");
    assert!((view(&r).px_per_unit / paper.px_per_unit - 1.0).abs() < 1e-9, "nothing is drawn: {}", answer(&r));
    let args = ludwig_book::json::parse(r#"{"corners":[[100,100],[200,150]]}"#).unwrap();
    let made = r.pad.call("rectangle", &args, vec![]).unwrap();
    let (base, id) = (made.base, made.id.clone());
    r.pad.commit_proposal(base, &id).unwrap();
    typed(&mut r, "ze");
    assert!(fills(&view(&r), [100.0, 100.0, 200.0, 150.0]), "{:?}", view(&r));
    for word in ["page", "paper"] {
        typed(&mut r, "z");
        typed(&mut r, word);
        assert!((view(&r).px_per_unit / paper.px_per_unit - 1.0).abs() < 1e-9, "{word}: {}", answer(&r));
        typed(&mut r, "za");
        assert!(fills(&view(&r), [100.0, 100.0, 200.0, 150.0]), "{:?}", view(&r));
    }
}

/// With a view of 3D in hand each way is the page's to go, and the drawing behind it stays.
#[test]
fn in_3d_the_letters_are_for_the_view_of_the_solids() {
    let mut r = drawn(&[HOUSE, ANNEX]);
    r.cmd(r#"{"do":"in_view","space":true}"#);
    r.cmd(r#"{"do":"line","open":true}"#);
    let still = view(&r);
    for (letter, id) in [
        ("a", "zoom_all"),
        ("e", "zoom_extents"),
        ("s", "zoom_selection"),
        ("", "zoom_selection"),
        ("h", "zoom_home"),
        ("p", "zoom_previous"),
        ("n", "zoom_next"),
    ] {
        typed(&mut r, "z");
        let before = r.pad.chrome().line.ask.map(|a| a.0);
        typed(&mut r, letter);
        let ask = r.pad.chrome().line.ask;
        assert_eq!(ask.map(|a| a.1), Some(id), "{letter}");
        assert_ne!(ask.map(|a| a.0), before, "{letter} is asked for once more");
        assert!(!r.pad.chrome().zooming, "{letter}: it is done");
    }
    typed(&mut r, "ze");
    assert_eq!(r.pad.chrome().line.ask.map(|a| a.1), Some("zoom_extents"));
    assert_eq!(view(&r), still);
}

/// A look is typed in 2D and in 3D, by its name or a word for it; the page dresses the view in hand.
#[test]
fn a_look_is_typed_for_the_view_in_hand() {
    let mut r = drawn(&[HOUSE, ANNEX]);
    r.cmd(r#"{"do":"line","open":true}"#);
    for space in ["false", "true"] {
        r.cmd(&format!(r#"{{"do":"in_view","space":{space}}}"#));
        for (text, id) in [
            ("look drawing", "look_drawing"),
            ("look model", "look_paper"),
            ("look paper", "look_paper"),
            ("Look white", "look_white"),
            ("look x-ray", "look_see_through"),
            ("look wireframe", "look_lines"),
            ("wireframe", "look_lines"),
            ("xray", "look_see_through"),
            ("look by element", "look_element"),
        ] {
            typed(&mut r, text);
            assert_eq!(r.pad.chrome().line.ask.map(|a| a.1), Some(id), "{text}, in 3D: {space}");
        }
    }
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

/// Where no home is kept, Z H asks what is to be home (V238), and keeps what is chosen.
#[test]
fn home_asks_when_there_is_none_and_keeps_the_answer() {
    let home = |r: &Rig| r.pad.book().sheet(r.pad.active_sheet()).unwrap().head.home;
    // Each choice by what is typed for it: how much of the window's height or width the house takes then.
    for (typed_as, share, said) in [
        ("a", 0.8, ""),
        ("50", 0.4, "50 % of all"),
        ("25%", 0.2, "25 % of all"),
        // 12 m by 9 m on 420 mm by 297 mm: 1:50 holds it, the sheet fills four fifths and the house its part of that.
        ("a3", 0.8 * 12000.0 / (420.0 * 50.0), "a3 at 1:50"),
        ("600x400", 0.8 * 12000.0 / (600.0 * 25.0), "600x400 at 1:25"),
    ] {
        let mut r = drawn(&[HOUSE]);
        r.cmd(r#"{"do":"zoom","k":3}"#);
        let near = view(&r);
        typed(&mut r, "zh");
        assert_eq!((view(&r), home(&r)), (near, None), "it waits");
        assert!(r.pad.chrome().talk.wants.starts_with("No home yet"), "{:?}", r.pad.chrome().talk);
        typed(&mut r, typed_as);
        let v = view(&r);
        let got = (12000.0 * v.px_per_unit / ROOM.0).max(9000.0 * v.px_per_unit / ROOM.1);
        assert!(
            (got - share).abs() < 0.01, // the lines are a little wide
            "{typed_as}: {got} not {share}"
        );
        assert!(answer(&r).contains(said), "{typed_as}: {}", answer(&r));
        assert!(home(&r).is_some(), "{typed_as} is kept");
        // From now on it goes there at once.
        r.cmd(r#"{"do":"pan_view","dx":300,"dy":100}"#);
        run(&mut r, "zoom_home");
        assert!(view(&r).centre.distance(v.centre) < 1e-6 && (view(&r).px_per_unit / v.px_per_unit - 1.0).abs() < 1e-9);
    }
}

/// Beside a key stands what starts it; while the line is open, whether the first letter would do alone with it closed (V247).
#[test]
fn the_letters_say_which_starts_alone() {
    let mut r = drawn(&[]);
    let by = |r: &Rig, id: &str| {
        let chrome = r.pad.chrome();
        let e = chrome.groups.iter().flat_map(|g| &g.entries).find(|e| e.id == id).unwrap_or_else(|| panic!("{id}"));
        (e.by.clone(), e.alone)
    };
    r.cmd(r#"{"do":"line","open":false}"#);
    assert_eq!([by(&r, "polyline"), by(&r, "circle")], [("P".into(), false), ("Shift C".into(), false)]);
    r.cmd(r#"{"do":"line","open":true}"#);
    assert_eq!(by(&r, "circle"), ("CI".into(), false), "C alone copies");
    assert_eq!(by(&r, "trim"), ("TR".into(), false), "its key is K");
    let chrome = r.pad.chrome();
    let alone: Vec<_> =
        chrome.groups.iter().flat_map(|g| &g.entries).filter(|e| e.alone).map(|e| (e.id, &*e.by)).collect();
    assert!(alone.iter().all(|(_, by)| by.len() > 1) && !alone.is_empty(), "{alone:?}");
}

#[test]
fn home_takes_a_window_or_the_view_as_it_stands_and_escape_keeps_none() {
    let home = |r: &Rig| r.pad.book().sheet(r.pad.active_sheet()).unwrap().head.home;
    let mut r = drawn(&[HOUSE]);
    run(&mut r, "zoom_home");
    r.cmd(r#"{"do":"cancel"}"#);
    assert_eq!((home(&r), r.pad.chrome().talk.wants.contains("home")), (None, false));
    run(&mut r, "zoom_home");
    typed(&mut r, "0");
    assert!(answer(&r).contains("from 1 to 1000"), "{}", answer(&r));
    let was = view(&r);
    r.cmd(r#"{"do":"finish"}"#);
    assert_eq!(view(&r), was, "Enter: as it stands");
    assert!(home(&r).is_some());
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(home(&r), None);
    // A letter first, then the window.
    run(&mut r, "zoom_home");
    key(&mut r, "w");
    for (phase, at) in [(Phase::Down, (400.0, 150.0)), (Phase::Move, (600.0, 250.0)), (Phase::Up, (600.0, 250.0))] {
        r.ev(phase, Point2::new(at.0, at.1));
    }
    assert!((view(&r).px_per_unit / was.px_per_unit - 4.0).abs() < 1e-9, "{:?}", view(&r));
    let kept = home(&r).unwrap();
    assert!(kept.centre.distance(view(&r).centre) < 1e-6);
    // With nothing drawn there is nothing to ask.
    let mut r = drawn(&[]);
    run(&mut r, "zoom_home");
    assert!(!r.pad.chrome().talk.wants.contains("home"));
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
    run(&mut r, "zoom");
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
    run(&mut r, "zoom");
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
    for words in [
        &["za"][..],
        &["z", "a"],
        &["Z", ""],
        &["zoom all"],
        &["z", "all"],
        &["zs"],
        &["ze"],
        &["zoom extends"],
        &["z", "e"],
    ] {
        r.cmd(r#"{"do":"zoom","k":3}"#);
        for word in words {
            typed(&mut r, word);
        }
        assert!(fills(&view(&r), BOTH), "{words:?}: {}", answer(&r));
    }
    typed(&mut r, "z");
    let line = r.pad.chrome().line;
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
    run(&mut r, "zoom");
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

/// N goes forward again through what P went back from, until the hand goes on from there (V595).
#[test]
fn n_goes_forward_to_what_p_left() {
    let mut r = drawn(&[HOUSE, ANNEX]);
    run(&mut r, "zoom_all");
    let all = view(&r);
    r.pick(Point2::new(14000.0, 3000.0));
    run(&mut r, "zoom_selection");
    let annex = view(&r);
    run(&mut r, "zoom_in");
    let near = view(&r);
    typed(&mut r, "zp");
    typed(&mut r, "zp");
    assert_eq!(view(&r), all);
    typed(&mut r, "zn");
    assert_eq!(view(&r), annex);
    run(&mut r, "zoom");
    key(&mut r, "n");
    assert_eq!(view(&r), near);
    run(&mut r, "zoom_next");
    assert!(r.pad.chrome().notice.is_some_and(|n| n.text.contains("no view after")), "and says when there is none");
    typed(&mut r, "zp");
    r.t += 16.0;
    r.pad.wheel(Point2::new(300.0, 200.0), Point2::new(0.0, -40.0), Mods::default(), r.t);
    let on = view(&r);
    run(&mut r, "zoom_next");
    assert_eq!(view(&r), on, "a turn of the wheel went on from there, however soon");
}

/// Two plans far apart open on one of them, the one with more in it; all is a letter away.
#[test]
fn of_drawings_far_apart_the_main_one_is_home() {
    let far = [200000.0, 0.0, 212000.0, 9000.0];
    let inner = [201000.0, 1000.0, 205000.0, 4000.0];
    let mut r = drawn(&[HOUSE, far, inner]);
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
