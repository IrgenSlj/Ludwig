//! A program's commit while the hand is in the middle of something (docs/AGENT-MODEL.md "Hosts"): the hand never waits,
//! nothing of either is lost, and each undo takes back one of the two.

use crate::rig::{Rig, bits, path};
use ludwig_book::json::{self, Value};
use ludwig_book::model::{Body, Item};
use ludwig_drafting::ENTRIES;
use ludwig_math::vec::Vec2;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::gesture::Phase;
use ludwig_sketchbook::pad::{Command, Pane};
use ludwig_sketchbook::scene::Delta;
use ludwig_sketchbook::tool::catalogue::Catalogue;
use std::collections::BTreeSet;

fn rig() -> Rig {
    Rig::new(Catalogue::with(&ENTRIES))
}

fn args(text: &str) -> Value {
    json::parse(text).unwrap()
}

/// A program proposes a row and commits it at once.
fn program(r: &mut Rig, row: &str, text: &str) {
    let p = r.pad.call(row, &args(text), Vec::new()).unwrap();
    let (base, id) = (p.base, p.id.clone());
    r.pad.commit_proposal(base, &id).unwrap();
}

/// The live items, each as its id, its place and what it holds.
fn state(r: &Rig) -> Vec<(String, String)> {
    r.sheet().live().map(|i| (i.meta.id.clone(), format!("{:?} {:?}", i.place, i.body))).collect()
}

fn wall(r: &Rig) -> Option<Item> {
    r.sheet().live().find(|i| i.meta.id == "wall").cloned()
}

/// Undoes both, one at a time: `one` of the two is left after the first, nothing after the second. Then both again.
fn back_and_forth(r: &mut Rig, start: &[(String, String)]) {
    let end = state(r);
    r.cmd(r#"{"do":"undo"}"#);
    let middle = state(r);
    assert!(middle != end && middle != start, "one undo takes back one of the two");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(state(r), start);
    r.cmd(r#"{"do":"redo"}"#);
    assert_eq!(state(r), middle);
    r.cmd(r#"{"do":"redo"}"#);
    assert_eq!(state(r), end);
}

const LINE: &str = r#"{"refs":[[0,0],[30,40]]}"#;

#[test]
fn a_line_between_its_two_picks_goes_on() {
    let mut alone = rig();
    let mut r = rig();
    let start = state(&r);
    let (a, b) = (r.at(-300.0, 200.0), r.at(-200.0, 250.0));
    for r in [&mut alone, &mut r] {
        r.cmd(r#"{"do":"pick","tool":"line"}"#);
        r.pick(a);
    }
    program(&mut r, "line", LINE);
    r.ev(Phase::Move, r.pad.viewport().to_screen(b));
    assert!(r.take_draft().is_some_and(|d| !d.is_empty()), "the line in hand still shows");
    for r in [&mut alone, &mut r] {
        r.pick(b);
    }
    let (drawn, expected) = (r.drawn(), alone.drawn());
    assert_eq!((drawn.len(), expected.len()), (2, 1));
    assert_eq!(bits(path(&drawn[1])), bits(path(&expected[0])), "the hand's line is the one it would have been");
    r.cmd(r#"{"do":"finish"}"#);
    back_and_forth(&mut r, &start);
}

#[test]
fn a_stroke_under_the_pen_goes_on() {
    let mut alone = rig();
    let mut r = rig();
    let start = state(&r);
    for (r, beside) in [(&mut alone, false), (&mut r, true)] {
        r.cmd(r#"{"do":"pick","tool":"free"}"#);
        let from = Point2::new(100.0, 80.0);
        r.ev(Phase::Move, from);
        r.ev(Phase::Down, from);
        for i in 1..=20 {
            if beside && i == 10 {
                program(r, "line", LINE);
            }
            let t = f64::from(i);
            r.ev(Phase::Move, from + Vec2::new(8.0 * t, 20.0 * (t * 0.4).sin()));
        }
        r.ev(Phase::Up, from + Vec2::new(160.0, 20.0 * 8.0_f64.sin()));
        r.t += 700.0;
        r.pad.tick(r.t);
    }
    let ink = |r: &Rig| r.drawn().into_iter().find(|i| matches!(i.body, Body::Stroke(_))).unwrap();
    assert_eq!(format!("{:?}", ink(&r).body), format!("{:?}", ink(&alone).body), "not one sample is lost");
    assert_eq!(r.drawn().len(), 2);
    back_and_forth(&mut r, &start);
}

/// Selects the item at a sheet point and takes it 60 px right in the hand, with `beside` between the moves.
fn take(r: &mut Rig, item: Point2, beside: impl FnOnce(&mut Rig)) {
    let at = r.pad.viewport().to_screen(item);
    r.ev(Phase::Move, at);
    r.ev(Phase::Down, at);
    r.ev(Phase::Up, at);
    r.t += 700.0;
    r.pad.tick(r.t);
    assert_eq!(r.pad.chrome().status.selected, 1);
    r.ev(Phase::Move, at);
    r.ev(Phase::Down, at);
    r.ev(Phase::Move, at + Vec2::new(30.0, 0.0));
    beside(r);
    r.ev(Phase::Move, at + Vec2::new(60.0, 0.0));
    r.ev(Phase::Up, at + Vec2::new(60.0, 0.0));
    r.t += 700.0;
    r.pad.tick(r.t);
}

#[test]
fn an_item_in_the_hand_that_a_program_moves_is_moved_by_both() {
    let (mut hand, mut both) = (rig(), rig());
    let start = state(&both);
    let from = wall(&hand).unwrap();
    let on_wall = hand.at(-150.0, 0.0);
    take(&mut hand, on_wall, |_| {});
    take(&mut both, on_wall, |r| program(r, "move", r#"{"items":["wall"],"base":[0,0],"target":[0,50]}"#));
    let at = |i: &Item| i.place.apply(path(i).start());
    let (alone, moved) = (at(&wall(&hand).unwrap()) - at(&from), at(&wall(&both).unwrap()) - at(&from));
    assert!((moved - alone - Vec2::new(0.0, 50.0)).length() < 1e-9, "{moved:?} against {alone:?}");
    back_and_forth(&mut both, &start);
}

/// A fillet as wide as this one uses up its first line, here the one in the hand, and removes it.
#[test]
fn an_item_in_the_hand_that_a_program_removes_stays_removed() {
    let mut r = rig();
    program(&mut r, "line", r#"{"refs":[[30,-55],[30,-35]]}"#);
    let held = r.drawn()[0].meta.id.clone();
    program(&mut r, "line", r#"{"refs":[[30,-35],[62,-35]]}"#);
    let other = r.drawn()[1].meta.id.clone();
    let start = state(&r);
    let mut after = Vec::new();
    take(&mut r, Point2::new(30.0, -46.0), |r| {
        let picks = format!(
            r#"{{"picks":[{{"curve":{{"item":"{held}"}},"near":[30,-46]}},{{"curve":{{"item":"{other}"}},"near":[50,-35]}}],"radius":300}}"#
        );
        program(r, "fillet", &picks);
        after = state(r);
        assert!(after.iter().all(|(id, _)| *id != held), "the program took the line");
    });
    assert_eq!(state(&r), after, "the drop brings nothing back and moves nothing else");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(state(&r), start, "and leaves no step of its own to undo");
}

/// N3.7d: a program's move shows where the wall would go in the accent, and the wall itself faded, here and in the other
/// window; a no brings the wall back as it was.
#[test]
fn a_proposed_change_shows_over_what_it_changes() {
    let mut r = rig();
    let mut pane = Pane::default();
    let sheet = r.pad.active_sheet().0.clone();
    assert!(pane.show(&r.pad, &sheet));
    let colours = |d: Delta| -> Vec<u32> {
        let all: BTreeSet<u32> = d.upserts.iter().flat_map(|u| u.parts.iter().map(|p| p.colour.0)).collect();
        all.into_iter().collect()
    };
    r.pad.take_scene();
    let ink = colours(pane.take_scene(&r.pad))[0];
    let at = r.pad.answer(r#"{"ask":"read"}"#).0.split_once(r#","book":"#).unwrap().0.to_owned();
    let request = r#"{"id":"move","args":{"items":["wall"],"base":[0,0],"target":[0,50]}}"#;
    r.pad.answer(&format!(r#"{{"at":{at}}},"ask":"propose","request":{request}}}"#));
    // The ink is the darker, so it comes first.
    let shown = [ink & !0xff | 64, 0xd614_a8ff];
    assert_eq!(colours(r.pad.take_scene()), shown);
    assert_eq!(colours(pane.take_scene(&r.pad)), shown, "the other window shows it too");
    let proposal = r.pad.chrome().agent[0].proposal.clone();
    r.pad.command(Command::Answer { proposal, yes: false, words: String::new() }).unwrap();
    for d in [r.pad.take_scene(), pane.take_scene(&r.pad)] {
        assert_eq!(d.removes.len(), 1);
        assert_eq!(colours(d), [ink], "the wall is itself again");
    }
}
