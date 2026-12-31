//! Copy goes on from one point until Enter, and makes a row; Rotate and Scale leave the original where a copy is asked for.

use crate::rig::Rig;
use crate::rig::framed::framed;
use crate::rig::line::{ludwig, said, talk, typed};
use crate::rig::p;
use ludwig_book::cache::Derived;
use ludwig_book::json;
use ludwig_math::sorted::sort_by;
use ludwig_ops::modes::Mode;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::gesture::Phase;
use ludwig_sketchbook::pad::Request;

/// A line of its own, picked, and the command in hand with the line held at its start.
fn rig(command: &str) -> Rig {
    let mut r = ludwig(Mode::Design);
    r.cmd(r#"{"do":"run","id":"line"}"#);
    r.tap(p(5000.0, 5000.0));
    r.tap(p(6000.0, 5000.0));
    r.cmd(r#"{"do":"run","id":"select"}"#);
    r.tap(p(5700.0, 5000.0));
    r.cmd(&format!(r#"{{"do":"run","id":"{command}"}}"#));
    r.tap(p(5000.0, 5000.0));
    r
}

/// The pointer goes there, with nothing pressed.
fn points(r: &mut Rig, to: Point2) {
    r.t += 700.0;
    let at = r.pad.viewport().to_screen(to);
    r.ev(Phase::Move, at);
}

/// The middles of the lines round there, in tenths of a metre.
fn lines(r: &Rig) -> Vec<(i64, i64)> {
    let middle = |i| {
        let b = Derived::of(r.pad.book(), i).bounds?;
        Some(p((b.min.x + b.max.x) / 2.0, (b.min.y + b.max.y) / 2.0))
    };
    let near = |c: &Point2| (4000.0..20000.0).contains(&c.x) && (3000.0..20000.0).contains(&c.y);
    let tenths = |c: Point2| ((c.x / 100.0).round() as i64, (c.y / 100.0).round() as i64);
    let mut all: Vec<_> = r.sheet().live().filter_map(middle).filter(near).map(tenths).collect();
    sort_by(&mut all, |a, b| a.cmp(b));
    all
}

#[test]
fn copy_goes_on_from_the_same_point_until_enter_and_undo_takes_one_back() {
    let mut r = rig("copy");
    r.tap(p(5000.0, 6000.0));
    r.tap(p(5000.0, 8000.0));
    assert_eq!(lines(&r), [(55, 50), (55, 60), (55, 80)]);
    r.cmd(r#"{"do":"undo"}"#);
    r.tap(p(5000.0, 7000.0));
    assert_eq!(lines(&r), [(55, 50), (55, 60), (55, 70)]);
    typed(&mut r, "");
    assert_eq!(r.pad.chrome().tool, "select", "Enter is done");
}

/// While Copy runs, undo takes back the last copy alone; once it is done, all it made is one step (V440, V444).
#[test]
fn once_copy_is_done_one_undo_takes_back_all_its_copies() {
    let mut r = rig("copy");
    for y in [6000.0, 7000.0, 8000.0, 9000.0] {
        r.tap(p(5000.0, y));
    }
    r.cmd(r#"{"do":"undo"}"#);
    let three = [(55, 50), (55, 60), (55, 70), (55, 80)];
    assert_eq!(lines(&r), three, "the last one alone");
    typed(&mut r, "");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(lines(&r), [(55, 50)]);
    r.cmd(r#"{"do":"redo"}"#);
    assert_eq!(lines(&r), three);
}

/// What a call draws while Copy runs is no copy: it is a step of its own, and so are the copies after it.
#[test]
fn a_call_between_two_copies_stays_a_step_of_its_own() {
    let mut r = rig("copy");
    r.tap(p(5000.0, 6000.0));
    let line = json::parse(r#"{"refs":[[9000,9000],[10000,9000]]}"#).unwrap();
    let made = r.pad.call("line", &line, vec![]).unwrap();
    let (base, id) = (made.base, made.id.clone());
    r.pad.commit_proposal(base, &id).unwrap();
    for y in [7000.0, 8000.0] {
        r.tap(p(5000.0, y));
    }
    typed(&mut r, "");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(lines(&r), [(55, 50), (55, 60), (95, 90)]);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(lines(&r), [(55, 50), (55, 60)]);
}

#[test]
fn copies_typed_make_a_row_and_the_next_pick_makes_one_again() {
    let mut r = rig("copy");
    assert_eq!(said(&mut r, "copies 3"), "Copies 3");
    r.tap(p(5000.0, 6000.0));
    assert_eq!(lines(&r), [(55, 50), (55, 60), (55, 70), (55, 80)]);
    r.tap(p(5000.0, 11000.0));
    assert_eq!(lines(&r).len(), 5);
    r.cmd(r#"{"do":"undo"}"#);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(lines(&r), [(55, 50)], "a row is one step");
}

/// The first number after the point is how far (V243): to where the pointer is, or along what H and V hold it to. C asks how many.
#[test]
fn a_number_is_how_far_a_copy_goes_and_letters_are_the_rest() {
    let mut r = rig("copy");
    points(&mut r, p(5000.0, 9000.0));
    typed(&mut r, "3000");
    assert_eq!(lines(&r), [(55, 50), (55, 80)]);
    said(&mut r, "h");
    points(&mut r, p(9000.0, 9000.0));
    typed(&mut r, "2000");
    assert_eq!(lines(&r), [(55, 50), (55, 80), (75, 50)], "level, whatever the pointer says of up");
    said(&mut r, "v");
    assert!(talk(&r).wants.starts_with("Locked on Y"), "{}", talk(&r).wants);
    assert_eq!(said(&mut r, "c"), "", "it asks how many");
    assert_eq!(said(&mut r, "2"), "Copies 2");
    typed(&mut r, "1000");
    assert_eq!(lines(&r), [(55, 50), (55, 60), (55, 70), (55, 80), (75, 50)]);
}

/// The way and how far in one word, whatever it was held to before; what the line offers first is what Enter takes (V398).
#[test]
fn h_and_v_take_their_length_in_the_same_word() {
    let mut r = rig("copy");
    points(&mut r, p(9000.0, 9000.0));
    typed(&mut r, "v3000");
    assert_eq!(lines(&r), [(55, 50), (55, 80)]);
    typed(&mut r, "v1000");
    assert_eq!(lines(&r), [(55, 50), (55, 60), (55, 80)], "V again holds it still");
    typed(&mut r, "h2000");
    assert_eq!(lines(&r), [(55, 50), (55, 60), (55, 80), (75, 50)]);
    r.cmd(r#"{"do":"typing","text":"v"}"#);
    let offers = r.pad.chrome().line.offers;
    assert_eq!(offers.first().map(|o| (o.name, o.taken)), Some(("Vertical lock", true)));
}

/// The same with the command line closed: the keys are the letters.
#[test]
fn the_letters_of_copy_are_keys_while_it_asks_for_a_place() {
    let mut r = rig("copy");
    r.cmd(r#"{"do":"line","open":false}"#);
    let of = |r: &Rig, letter: &str| r.pad.chrome().keys.iter().find(|k| k.chord == letter).map(|k| k.id);
    assert_eq!(["h", "v", "c"].map(|l| of(&r, l)), [Some("lock_horizontal"), Some("lock_vertical"), Some("close")]);
    r.cmd(r#"{"do":"run","id":"close","key":"c"}"#);
    typed(&mut r, "3");
    r.cmd(r#"{"do":"run","id":"lock_vertical","key":"v"}"#);
    typed(&mut r, "1000");
    assert_eq!(lines(&r).len(), 4);
    r.cmd(r#"{"do":"run","id":"select"}"#);
    assert_eq!([of(&r, "v"), of(&r, "c")], [Some("select"), Some("copy")], "at rest they are what they were");
}

#[test]
fn a_turn_and_a_scale_leave_the_original_when_a_copy_is_asked_for() {
    for (command, number, made) in [("rotate", "90", (50, 55)), ("scale", "3", (65, 50))] {
        for (word, all) in [
            (None, vec![made]),
            (Some("copy"), if command == "rotate" { vec![made, (55, 50)] } else { vec![(55, 50), made] }),
        ] {
            let mut r = rig(command);
            if let Some(word) = word {
                typed(&mut r, word);
                assert!(talk(&r).wants.ends_with("C makes no copy"), "{}", talk(&r).wants);
                assert_eq!(r.pad.chrome().tool, command);
            }
            typed(&mut r, number);
            assert_eq!(lines(&r), all, "{command} {word:?}");
        }
        let mut r = rig(command);
        r.cmd(r#"{"do":"run","id":"close"}"#);
        r.cmd(r#"{"do":"run","id":"close"}"#);
        typed(&mut r, number);
        assert_eq!(lines(&r), [made], "{command}: C twice is as it was");
    }
}

fn call(r: &mut Rig, row: &str, args: &str) -> Result<(), String> {
    let ask = Request { id: row.into(), args: json::parse(args).unwrap(), checks: vec![], layer: None };
    let id = r.pad.propose(ask).map_err(|e| e.to_string())?.id.clone();
    r.pad.commit_proposal(r.pad.revision(), &id).unwrap();
    Ok(())
}

/// The frame's sheet with a post called Post on a circle of its own.
fn post() -> (Rig, String) {
    let mut r = framed();
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    call(&mut r, "circle", r#"{"center":[3000,0],"radius":50}"#).unwrap();
    let round = r.sheet().live().last().unwrap().meta.id.clone();
    call(&mut r, "extrude", &format!(r#"{{"outline":"{round}","depth":500,"holes":[],"name":"Post"}}"#)).unwrap();
    (r, round)
}

#[test]
fn a_call_makes_a_row_of_lines_or_of_solids_and_says_how_many_it_can() {
    let to = r#""base":[0,0],"target":[0,500],"copies":3"#;
    let names = |r: &Rig| -> Vec<String> {
        r.pad.book().parts.iter().filter(|p| !p.meta.deleted).map(|p| p.def.name.to_string()).collect()
    };
    let (mut r, round) = post();
    let before = r.sheet().live().count();
    call(&mut r, "copy", &format!(r#"{{"parts":["Post"],{to}}}"#)).unwrap();
    assert_eq!(names(&r), ["Post", "Post copy", "Post copy 2", "Post copy 3"]);

    let (mut r, _) = post();
    call(&mut r, "copy", &format!(r#"{{"items":["{round}"],{to}}}"#)).unwrap();
    assert_eq!(r.sheet().live().count(), before + 3);
    for none in ["0", "1001"] {
        let args = format!(r#"{{"items":["{round}"],"base":[0,0],"target":[0,500],"copies":{none}}}"#);
        assert!(call(&mut r, "copy", &args).unwrap_err().contains("from 1 to 1000"));
    }
}

#[test]
fn a_call_turns_and_scales_a_copy() {
    for (row, by) in [("rotate", r#""degrees":90"#), ("scale", r#""factor":2"#)] {
        for (copy, more) in [("", 0), (r#","copy":true"#, 1)] {
            let (mut r, round) = post();
            let before = r.sheet().live().count();
            call(&mut r, row, &format!(r#"{{"items":["{round}"],"base":[0,0],{by}{copy}}}"#)).unwrap();
            assert_eq!(r.sheet().live().count(), before + more, "{row}{copy}");
        }
    }
    let (mut r, _) = post();
    call(&mut r, "rotate", r#"{"parts":["Post"],"base":[0,0],"degrees":90,"copy":true}"#).unwrap();
    assert_eq!(r.pad.book().parts.iter().filter(|p| !p.meta.deleted).count(), 2);
}
