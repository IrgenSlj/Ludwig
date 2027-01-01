//! What every hand tool does, held step by step (G5): the same picks, drags, keys and numbers go to each tool in each of its
//! ways, and each step's draft, hint, state, refusal and marks are kept as one short number. A tool that comes to share its
//! steps with the others leaves this file as it was; a change on purpose is written again with `BLESS=1` and read.

use crate::rig::Rig;
use crate::rig::line::{ludwig, start, talk, tools, typed, ways};
use ludwig_book::json;
use ludwig_book::model::Body;
use ludwig_drafting::ENTRIES;
use ludwig_ops::modes::Mode;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::gesture::Phase;
use ludwig_sketchbook::pad::Command;
use ludwig_sketchbook::taps::Pointer;
use ludwig_sketchbook::tool::catalogue::Catalogue;
use std::collections::BTreeSet;
use std::sync::OnceLock;

/// One step of a hand, at places of [`full`]'s sheet, in screen px from its middle as it opens, y up.
#[derive(Clone, Copy)]
enum Do {
    Hover(f64, f64),
    Tap(f64, f64),
    Drag([f64; 4]),
    Type(&'static str),
    Key(&'static str),
}
use Do::{Drag, Hover, Key, Tap, Type};

/// Closed shapes, solids, a block and lettering: on an edge, then inside.
const THINGS: &[Do] = &[
    Hover(-160.0, -63.0),
    Tap(-160.0, -63.0),
    Hover(60.0, 80.0),
    Tap(60.0, 80.0),
    Hover(97.0, 81.0),
    Tap(97.0, 81.0),
    Tap(-110.0, -70.0),
    Tap(150.0, -80.0),
    Key("finish"),
    Tap(-150.0, 100.0),
    Tap(30.0, 70.0),
    Key("undo"),
];

/// One line, the other that crosses it, then each side of them; the tool is put down for another and taken again.
const EDGES: &[Do] = &[
    Tap(-120.0, 3.0),
    Hover(-47.0, 80.0),
    Tap(-47.0, 80.0),
    Hover(-90.0, 40.0),
    Tap(-90.0, 40.0),
    Drag([-120.0, 2.0, -120.0, 50.0]),
    Type("30"),
    Tap(60.0, 2.0),
    Tap(60.0, -30.0),
    Key("finish"),
    Key("cancel"),
];

/// Near ends, a crossing and open ground, each hovered first; then the same tool goes on.
const PICKS: &[Do] = &[
    Hover(-197.0, 4.0),
    Tap(-197.0, 4.0),
    Hover(-52.0, 3.0),
    Tap(-52.0, 3.0),
    Hover(40.0, 90.0),
    Tap(40.0, 90.0),
    Hover(130.0, 70.0),
    Tap(130.0, 70.0),
    Key("finish"),
    Tap(20.0, -60.0),
    Hover(60.0, -90.0),
    Key("cancel"),
];

/// Numbers and places typed, and the keys a tool reads.
const TYPED: &[Do] = &[
    Tap(-120.0, 8.0),
    Hover(-80.0, 50.0),
    Type("25"),
    Tap(-80.0, 50.0),
    Type("40"),
    Hover(10.0, 30.0),
    Type("0"),
    Type("@30,20"),
    Key("close"),
    Key("delete"),
    Key("finish"),
];

/// Off a line by more than one reach and less than another, then dragged with a finger.
const FINGER: &[Do] = &[
    Tap(-120.0, 5.0),
    Tap(-120.0, 9.0),
    Tap(-120.0, 14.0),
    Drag([-150.0, -40.0, 60.0, 80.0]),
    Drag([30.0, 0.0, 30.0, 45.0]),
    Key("undo"),
    Key("cancel"),
];

/// Tab in the middle of the work, undo, and the tool put down.
const TURNED: &[Do] = &[
    Tap(100.0, 3.0),
    Key("cycle"),
    Hover(60.0, 40.0),
    Tap(60.0, 40.0),
    Key("cycle"),
    Hover(-50.0, 120.0),
    Tap(-50.0, 120.0),
    Key("undo"),
    Tap(-48.0, -100.0),
    Key("redo"),
];

/// Millimetres of the sheet in a px of the view it opens in.
const MM: f64 = 13.229;

fn call(r: &mut Rig, row: &str, args: &str) -> String {
    let made = r.pad.call(row, &json::parse(args).unwrap(), vec![]).unwrap_or_else(|e| panic!("{row}: {e}"));
    let (base, id) = (made.base, made.id.clone());
    r.pad.commit_proposal(base, &id).unwrap();
    r.sheet().live().last().unwrap().meta.id.clone()
}

/// A wall and a beam that crosses it, an arc from the wall's end, a plate, a disc and a slab over it, each a solid too, a
/// block and a note. Drawn once.
fn sheet() -> &'static str {
    static BOOK: OnceLock<String> = OnceLock::new();
    BOOK.get_or_init(|| {
        let mut r = ludwig(Mode::Design);
        let at = |x: f64, y: f64| format!("[{},{}]", x * MM, y * MM);
        let span = |a: String, b: String| format!(r#"{{"refs":[{a},{b}]}}"#);
        call(&mut r, "line", &span(at(-200.0, 0.0), at(100.0, 0.0)));
        call(&mut r, "line", &span(at(-50.0, -150.0), at(-50.0, 150.0)));
        call(&mut r, "arc", &format!(r#"{{"through":[{},{},{}]}}"#, at(100.0, 0.0), at(142.0, 18.0), at(160.0, 60.0)));
        let square = |a: String, b: String| format!(r#"{{"corners":[{a},{b}]}}"#);
        let plate = call(&mut r, "rectangle", &square(at(-160.0, -110.0), at(-70.0, -20.0)));
        let disc = call(&mut r, "circle", &format!(r#"{{"center":{},"radius":{}}}"#, at(60.0, 80.0), 35.0 * MM));
        let slab = call(&mut r, "rectangle", &square(at(20.0, 60.0), at(80.0, 130.0)));
        for (name, outline) in [("Plate", plate), ("Disc", disc), ("Slab", slab)] {
            call(&mut r, "extrude", &format!(r#"{{"outline":"{outline}","depth":200,"name":"{name}"}}"#));
        }
        call(&mut r, "place_block", &format!(r#"{{"block":"Sash","at":{}}}"#, at(150.0, -80.0)));
        call(&mut r, "text", &format!(r#"{{"start":{},"text":"Hall","height":200}}"#, at(-150.0, 100.0)));
        r.pad.book().to_json()
    })
}

/// Ludwig in a mode, open on that sheet, with the tool taken in hand.
fn full(mode: Mode, tool: &str) -> Rig {
    let mut r = Rig::new(Catalogue::with(&ENTRIES));
    r.cmd(r#"{"do":"points","all":"off"}"#); // `points.rs` has those of what is picked
    r.pad.command(Command::Load { book: sheet().into() }).unwrap();
    r.cmd(r#"{"do":"select","sheet":"sill"}"#);
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.cmd(&format!(r#"{{"do":"mode","mode":"{}"}}"#, mode.id()));
    r.cmd(r#"{"do":"line","open":true}"#);
    start(&mut r, tool);
    r
}

fn act(r: &mut Rig, step: Do) {
    let at = |x: f64, y: f64| Point2::new(x * MM, y * MM);
    match step {
        Hover(x, y) => {
            let to = r.pad.viewport().to_screen(at(x, y));
            r.ev(Phase::Move, to);
        }
        Tap(x, y) => {
            r.tap(at(x, y));
        }
        Drag([a, b, c, d]) => r.drag(at(a, b), at(c, d)),
        Type(text) => typed(r, text),
        // A key with nothing to do is refused, which is one of the things held.
        Key(key) => {
            let does = match key {
                "close" => r#"{"do":"run","id":"close","key":"c"}"#.into(),
                _ => format!(r#"{{"do":"{key}"}}"#),
            };
            let _ = r.pad.command(json::from_str(&does).unwrap());
        }
    }
}

/// All a person sees of a step, as five digits.
fn seen(r: &mut Rig) -> String {
    let scene = r.pad.take_scene();
    let chrome = r.pad.chrome();
    let said = chrome.line.said.last().map(|s| s.text.clone());
    let what = format!(
        "{:?}",
        (scene.draft, scene.over, scene.upserts, scene.removes, chrome.status, chrome.talk, chrome.notice, said)
    );
    // No small keys, for a mouse and a pen, is as it was before there were any; so is a field that does not
    // wrap, a grid that is not chosen, and a look that is not asked for. Whether a notice refuses, its words say, and whether marks are a
    // hatch's, its parts.
    let what = what
        .replace(", taps: []", "")
        .replace(", wrap: None", "")
        .replace(", grid: None", "")
        .replace(", grid_lines: []", "")
        .replace(", in_book: false", "")
        .replace(", above: false", "")
        .replace(", above: true", "")
        .replace(", likens: false", "")
        .replace(", hatch: false", "")
        .replace(", hatch: true", "")
        .replace(", refused: false", "")
        .replace(", refused: true", "");
    let sum = what.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    format!("{:05x}", (sum ^ (sum >> 32)) & 0xf_ffff)
}

/// Two fingers rest on the glass and leave it, as to zoom and think better of it.
fn pinch(r: &mut Rig) {
    let (a, b) = (Point2::new(300.0, 420.0), Point2::new(360.0, 420.0));
    r.finger(1, Phase::Down, a);
    r.finger(2, Phase::Down, b);
    r.t += 900.0;
    r.finger(2, Phase::Up, b);
    r.finger(1, Phase::Up, a);
    r.t += 700.0;
    r.pad.tick(r.t);
}

#[test]
fn two_fingers_in_the_middle_keep_what_was_picked() {
    // The compass draws its arc with the finger itself, so that arc goes with the finger.
    let mut lost = Vec::new();
    for (mode, tool) in tools().into_iter().filter(|(_, t)| t.id != "compass") {
        let many = ways(&talk(&full(mode, tool.id)));
        for way in 0..many {
            let made = |pinched: bool| {
                let mut r = full(mode, tool.id);
                (0..way).for_each(|_| act(&mut r, Key("cycle")));
                r.pointer = Pointer::Touch;
                let mut seen = Vec::new();
                for (x, y) in [(-120.0, 3.0), (-47.0, 80.0), (-90.0, 40.0), (60.0, 2.0)] {
                    act(&mut r, Tap(x, y));
                    // The fingers take their time, so a wash comes down later.
                    let any_time = |mut body: Body| {
                        if let Body::Stroke(s) = &mut body {
                            s.began = None;
                        }
                        body
                    };
                    let bodies: Vec<String> =
                        r.sheet().live().map(|i| format!("{:?} {:?}", any_time(i.body.clone()), i.place)).collect();
                    seen.push((r.pad.chrome().status, bodies));
                    if pinched {
                        pinch(&mut r);
                    }
                }
                seen
            };
            let (whole, pinched) = (made(false), made(true));
            if let Some(at) = whole.iter().zip(&pinched).position(|(a, b)| a != b) {
                lost.push(format!("{} {way} after pick {}", tool.id, at + 1));
            }
        }
    }
    assert!(lost.is_empty(), "{lost:#?}");
}

#[test]
fn tab_shows_at_once_what_the_pointer_would() {
    let mut late = Vec::new();
    for (mode, tool) in tools() {
        for way in 0..ways(&talk(&full(mode, tool.id))) {
            let shown = |look: bool| {
                let mut r = full(mode, tool.id);
                (0..way).for_each(|_| act(&mut r, Key("cycle")));
                for step in [Tap(-120.0, 3.0), Hover(-47.0, 80.0), Key("cycle")] {
                    act(&mut r, step);
                }
                if look {
                    act(&mut r, Hover(-47.0, 80.0));
                }
                format!("{:?}", r.take_draft().unwrap_or_default())
            };
            if shown(false) != shown(true) {
                late.push(format!("{} {way}", tool.id));
            }
        }
    }
    assert!(late.is_empty(), "{late:#?}");
}

/// Each tool, in each of its ways, through one hand.
fn held(hand: &str, held: &str, pointer: Pointer, steps: &[Do]) {
    let mut now = String::new();
    for (mode, tool) in tools() {
        let many = ways(&talk(&full(mode, tool.id)));
        for way in 0..many {
            let mut r = full(mode, tool.id);
            (0..way).for_each(|_| act(&mut r, Key("cycle")));
            r.pointer = pointer;
            r.pad.take_scene();
            now += &format!("{} {way}:", tool.id);
            for &step in steps {
                act(&mut r, step);
                now += " ";
                now += &seen(&mut r);
            }
            now += "\n";
        }
    }
    if std::env::var_os("BLESS").is_some() {
        let path = format!("{}/tests/drafting/held/{hand}.txt", env!("CARGO_MANIFEST_DIR"));
        return std::fs::write(path, &now).unwrap();
    }
    let changed: Vec<String> = now
        .lines()
        .zip(held.lines())
        .filter(|(a, b)| a != b)
        .map(|(a, b)| {
            let step = a.split(' ').zip(b.split(' ')).skip(2).position(|(a, b)| a != b);
            format!("{} at step {step:?}", b.split(':').next().unwrap_or_default())
        })
        .collect();
    let same = now.lines().count() == held.lines().count();
    assert!(changed.is_empty() && same, "BLESS=1 writes them again: {changed:#?}");
}

#[test]
fn shapes_and_solids_are_picked_as_they_were() {
    held("things", include_str!("held/things.txt"), Pointer::Mouse, THINGS);
}

#[test]
fn edges_and_sides_do_what_they_did() {
    held("edges", include_str!("held/edges.txt"), Pointer::Mouse, EDGES);
}

#[test]
fn picks_and_open_ground_do_what_they_did() {
    held("picks", include_str!("held/picks.txt"), Pointer::Mouse, PICKS);
}

#[test]
fn typed_numbers_and_keys_do_what_they_did() {
    held("typed", include_str!("held/typed.txt"), Pointer::Mouse, TYPED);
}

#[test]
fn a_finger_does_what_it_did() {
    held("finger", include_str!("held/finger.txt"), Pointer::Touch, FINGER);
}

#[test]
fn tab_in_the_middle_does_what_it_did() {
    held("turned", include_str!("held/turned.txt"), Pointer::Pen, TURNED);
}

/// Whether these words begin with a key that glass has not.
fn names_a_key(part: &str) -> bool {
    let first = part.split(' ').next().unwrap_or_default();
    ["Enter", "Esc", "Tab", "Alt", "Shift", "Delete", "right"].contains(&first)
        || part == "A all"
        || first != "A" && first.len() == 1 && first.starts_with(|c: char| c.is_ascii_uppercase())
}

#[test]
fn no_key_is_lost_for_a_finger() {
    let mut lost = BTreeSet::new();
    for (mode, tool) in tools() {
        for way in 0..ways(&talk(&full(mode, tool.id))) {
            for steps in [THINGS, EDGES, PICKS, TYPED] {
                let mut r = full(mode, tool.id);
                (0..way).for_each(|_| act(&mut r, Key("cycle")));
                r.pointer = Pointer::Touch;
                for &step in steps.iter().filter(|s| !matches!(s, Hover(..))) {
                    act(&mut r, step);
                    let said = talk(&r);
                    let blank = said.wants.is_empty() && !said.taps.is_empty();
                    if blank || said.wants.split(" · ").any(names_a_key) {
                        lost.insert(format!("{} {way}: {:?} {:?}", tool.id, said.wants, said.taps));
                    }
                }
            }
        }
    }
    assert!(lost.is_empty(), "{lost:#?}");
}

#[test]
fn a_finger_holds_shift_by_its_key() {
    let done = |tool: &str, pointer: Pointer, shift: bool, before: &[Do], last: Do| {
        let mut r = full(Mode::Design, tool);
        r.pointer = pointer;
        before.iter().for_each(|&step| act(&mut r, step));
        if pointer == Pointer::Touch && shift {
            assert!(talk(&r).taps.iter().any(|t| t.sends == "shift"), "{tool}: {:?}", talk(&r));
            r.cmd(r#"{"do":"shift","on":true}"#);
            assert!(talk(&r).taps.iter().any(|t| t.sends == "unshift"), "{tool}");
        } else {
            r.mods.shift = shift;
        }
        act(&mut r, last);
        let bodies: Vec<String> = r.sheet().live().map(|i| format!("{:?}", i.body)).collect();
        (bodies, talk(&r).taps.iter().any(|t| t.sends == "unshift"))
    };
    for (tool, before, last) in [
        ("trim", &[Tap(-150.0, 60.0)][..], Tap(-190.0, 1.0)),
        ("extend", &[Tap(-150.0, 60.0)], Tap(-190.0, 1.0)),
        ("fillet", &[Tap(-120.0, 1.0)], Tap(-51.0, 80.0)),
        ("chamfer", &[Tap(-120.0, 1.0)], Tap(-51.0, 80.0)),
    ] {
        let (key, stays) = done(tool, Pointer::Touch, true, before, last);
        assert_eq!(key, done(tool, Pointer::Mouse, true, before, last).0, "{tool}");
        assert_ne!(key, done(tool, Pointer::Touch, false, before, last).0, "{tool}: it changes what is done");
        assert_eq!(stays, ["trim", "extend"].contains(&tool), "{tool}: held while the words name it");
    }
}
