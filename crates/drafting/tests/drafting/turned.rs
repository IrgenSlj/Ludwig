//! The numbers of a command by the hand that sets a pen (V628): Alt and a drag, `[` and `]`.

use crate::rig::Rig;
use crate::rig::line::{ludwig, ludwig_with, talk, tools};
use ludwig_drafting::ENTRIES;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::gesture::Phase;
use ludwig_sketchbook::tool::catalogue::Catalogue;
use ludwig_sketchbook::tool::talk::Val;

fn rig(tool: &str) -> Rig {
    let mut r = Rig::new(Catalogue::with(&ENTRIES));
    r.cmd(&format!(r#"{{"do":"pick","tool":"{tool}"}}"#));
    r
}

fn numbers(r: &Rig) -> Vec<Option<f64>> {
    let all = talk(r).settings.into_iter();
    all.filter_map(|s| if let Val::Number(n) = s.value { Some(n.now) } else { None }).collect()
}

/// A press at the middle with Alt and a drag by so many px, left down.
fn held(r: &mut Rig, x: f64, y: f64) {
    r.mods.alt = true;
    r.ev(Phase::Down, Point2::new(400.0, 300.0));
    for n in 1..=8 {
        r.ev(Phase::Move, Point2::new(400.0 + x * f64::from(n) / 8.0, 300.0 - y * f64::from(n) / 8.0));
    }
}

fn let_go(r: &mut Rig, x: f64, y: f64) {
    r.ev(Phase::Up, Point2::new(400.0 + x, 300.0 - y));
    r.mods.alt = false;
}

fn types(r: &mut Rig, text: &str) {
    r.cmd(&format!(r#"{{"do":"typed","text":"{text}"}}"#));
}

#[test]
fn a_radius_goes_as_far_as_the_hand_on_round_steps_and_draws_nothing() {
    let mut r = rig("fillet");
    types(&mut r, "radius 10");
    let (px, drawn) = (r.pad.viewport().px_per_unit, r.drawn().len());
    held(&mut r, 80.0, 0.0);
    let_go(&mut r, 80.0, 0.0);
    let is = numbers(&r)[0].expect("a radius");
    assert!((is - 10.0 - 80.0 / px).abs() <= 10.0 / px, "{is} after 80 px at {px} px a unit");
    assert_eq!(r.drawn().len(), drawn);
    assert!(numbers(&rig_again(&mut r))[0] == Some(is), "it is kept for the next time");
}

/// The same command, put down and taken up again.
fn rig_again(r: &mut Rig) -> Rig {
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    r.cmd(r#"{"do":"pick","tool":"fillet"}"#);
    std::mem::replace(r, rig("select"))
}

#[test]
fn escape_puts_it_back_and_the_rest_of_the_drag_changes_nothing() {
    let mut r = rig("fillet");
    types(&mut r, "radius 10");
    held(&mut r, 80.0, 0.0);
    assert_ne!(numbers(&r), [Some(10.0)]);
    r.cmd(r#"{"do":"cancel"}"#);
    assert_eq!(numbers(&r), [Some(10.0)]);
    r.ev(Phase::Move, Point2::new(600.0, 300.0));
    let_go(&mut r, 200.0, 0.0);
    assert_eq!(numbers(&r), [Some(10.0)]);
}

#[test]
fn the_brackets_step_it_and_it_stays_what_it_can_be() {
    let mut r = rig("fillet");
    types(&mut r, "radius 10");
    r.cmd(r#"{"do":"run","id":"larger"}"#);
    let up = numbers(&r)[0].expect("a radius");
    assert!(up > 10.0, "{up}");
    for _ in 0..50 {
        r.cmd(r#"{"do":"run","id":"smaller"}"#);
    }
    let least = numbers(&r)[0].expect("a radius");
    assert!((0.0..10.0).contains(&least), "{least}");
}

#[test]
fn a_command_without_numbers_leaves_alt_to_itself() {
    let mut r = rig("trim");
    assert_eq!(numbers(&r), []);
    held(&mut r, 80.0, 0.0);
    let_go(&mut r, 80.0, 0.0);
    assert_eq!(numbers(&r), []);
}

/// A step of the drag over a 3D view, `x` px to the right of the press and `y` up, where a px shows 10 mm.
fn in_space(r: &mut Rig, phase: &str, x: f64, y: f64) {
    let at = [400.0 + x, 300.0 - y];
    r.cmd(&format!(r#"{{"do":"turn_number","phase":"{phase}","at":{at:?},"mm_per_px":10}}"#));
}

#[test]
fn every_command_with_numbers_has_its_first_turned_in_3d_and_escape_gives_it_back() {
    let mut walked = 0;
    for (mode, entry) in tools() {
        let mut r = ludwig_with(mode, entry.id);
        if !r.pad.chrome().line.turns {
            continue;
        }
        let was = numbers(&r);
        for (phase, x) in [("down", 0.0), ("move", 40.0), ("move", 160.0)] {
            in_space(&mut r, phase, x, 0.0);
        }
        let is = numbers(&r);
        assert!(is[0] > was[0], "{}: {was:?} to {is:?}", entry.id);
        r.cmd(r#"{"do":"cancel"}"#);
        assert_eq!(numbers(&r), was, "{}", entry.id);
        in_space(&mut r, "up", 160.0, 0.0);
        walked += 1;
    }
    assert!(walked > 15, "{walked}");
}

#[test]
fn a_length_in_3d_goes_by_what_a_px_shows_and_up_turns_the_second_number() {
    let mut r = ludwig(ludwig_ops::modes::Mode::Solid);
    r.cmd(r#"{"do":"pick","tool":"fillet"}"#);
    types(&mut r, "radius 100");
    for (phase, x) in [("down", 0.0), ("move", 50.0), ("up", 50.0)] {
        in_space(&mut r, phase, x, 0.0);
    }
    assert_eq!(numbers(&r), [Some(600.0)]);
}
