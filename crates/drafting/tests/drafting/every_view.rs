//! A command works in the view one is in (2.31, V428): the same clicks, words and keys go to every command on a drawing and in 3D, seen
//! straight and aslant, on a floor plan and on an upright view, and they must leave the same book and say the same. What cannot be
//! made in 3D stands in the command table with its reason (`Seen`), and leaves 3D with that reason.

use crate::rig::Rig;
use crate::rig::line::{ludwig, talk, tools, typed, ways};
use ludwig_book::frame::Frame;
use ludwig_book::json;
use ludwig_book::model::{Anchor, PartId};
use ludwig_book::{Point3, Vec3};
use ludwig_drafting::ENTRIES;
use ludwig_ops::modes::Mode;
use ludwig_ops::{Seen, table};
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::pad::Command;
use ludwig_sketchbook::tool::catalogue::Catalogue;
use ludwig_sketchbook::tool::talk::Step;
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// One step of a hand, at places of the stage, in px of a view that shows a px as [`MM`].
#[derive(Clone, Copy, Debug)]
enum Do {
    Tap(f64, f64),
    Hover(f64, f64),
    /// One of the two solids: on a drawing its outline, in 3D the solid itself.
    Solid(usize),
    Type(&'static str),
    Key(&'static str),
}
use Do::{Hover, Key, Solid, Tap, Type};

/// Millimetres in a px of every view here.
const MM: f64 = 10.0;
/// The solids, from corner to corner in px, and how far each stands out of its drawing, mm.
const SOLIDS: [([f64; 4], f64); 2] = [([-360.0, 60.0, -300.0, 160.0], 200.0), ([-320.0, 100.0, -260.0, 200.0], 300.0)];

/// Ends, a crossing and open ground.
const PLACES: &[Do] = &[
    Tap(-197.0, 4.0),
    Tap(-52.0, 3.0),
    Tap(40.0, 170.0),
    Tap(230.0, 170.0),
    Hover(330.0, 170.0),
    Type("300"),
    Tap(260.0, -190.0),
    Key("finish"),
];
/// A line, one that crosses it, and a side of them.
const LINES: &[Do] = &[
    Tap(-120.0, 3.0),
    Tap(-47.0, 45.0),
    Tap(-90.0, 40.0),
    Hover(-90.0, 140.0),
    Type("100"),
    Tap(40.0, 2.0),
    Tap(60.0, -30.0),
    Key("finish"),
];
/// Closed shapes by their edge, then a line to turn about or to cut along, and a size.
const SHAPES: &[Do] = &[
    Tap(-160.0, -63.0),
    Tap(-250.0, -100.0),
    Hover(-250.0, -200.0),
    Type("300"),
    Key("finish"),
    Tap(94.0, 80.0),
    Tap(-190.0, 0.0),
    Key("finish"),
];
/// Inside a closed shape, the block's copy and its name.
const INSIDE: &[Do] = &[Tap(-110.0, -70.0), Tap(150.0, -80.0), Key("finish"), Tap(-150.0, 105.0), Tap(200.0, 30.0)];
/// One solid, then places.
const BODY: &[Do] = &[
    Solid(0),
    Key("finish"),
    Tap(-250.0, -200.0),
    Tap(-150.0, -200.0),
    Tap(-150.0, -250.0),
    Hover(-250.0, -250.0),
    Type("50"),
    Key("finish"),
];
/// Both solids.
const PAIR: &[Do] = &[Solid(0), Solid(1), Key("finish"), Key("finish")];
/// Three corners of a shape and a word.
const CORNERS: &[Do] = &[
    Tap(220.0, 0.0),
    Tap(320.0, 0.0),
    Tap(320.0, 90.0),
    Tap(220.0, 90.0),
    Key("finish"),
    Type("0,0"),
    Type("@500,200"),
    Key("finish"),
];
const HANDS: [(&str, &[Do]); 7] = [
    ("places", PLACES),
    ("lines", LINES),
    ("shapes", SHAPES),
    ("inside", INSIDE),
    ("corners", CORNERS),
    ("body", BODY),
    ("pair", PAIR),
];

/// Where one works.
#[derive(Clone, Copy, Debug, PartialEq)]
enum View {
    Drawing,
    Straight,
    Aslant,
}

fn call(r: &mut Rig, row: &str, args: &str) -> String {
    let made = r.pad.call(row, &json::parse(args).unwrap(), vec![]).unwrap_or_else(|e| panic!("{row}: {e}"));
    let (base, id) = (made.base, made.id.clone());
    r.pad.commit_proposal(base, &id).unwrap();
    r.sheet().live().last().unwrap().meta.id.clone()
}

/// The upright plane through the origin, seen from the south.
fn upright() -> Frame {
    let [u, v] = [Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 1.0)];
    Frame::Plane { origin: Point3::default(), u, v }
}

/// Two lines that cross, an arc, closed shapes, a block's copy, a name, and two solids that overlap. Drawn once for each frame.
fn stage(up: bool) -> &'static str {
    static BOOKS: [OnceLock<String>; 2] = [OnceLock::new(), OnceLock::new()];
    BOOKS[usize::from(up)].get_or_init(|| {
        let mut r = ludwig(Mode::Design);
        let mut book = r.pad.book().clone();
        for sheet in &mut book.sheets {
            // The other drawing lies far aside, so that none of its lines shows here.
            let aside = Frame::plan(Point3::new(1.0e6, 0.0, 0.0));
            sheet.head.anchor = match sheet.id().0.as_str() {
                "sill" if up => Anchor::View { view: "front".into(), frame: upright() },
                "frame" => Anchor::View { view: "plan".into(), frame: aside },
                _ => continue,
            };
        }
        r.pad.command(Command::Load { book: book.to_json() }).unwrap();
        r.cmd(r#"{"do":"select","sheet":"sill"}"#);
        let at = |x: f64, y: f64| format!("[{},{}]", x * MM, y * MM);
        let square = |[a, b, c, d]: [f64; 4]| format!(r#"{{"corners":[{},{}]}}"#, at(a, b), at(c, d));
        for [a, b] in [[at(-200.0, 0.0), at(100.0, 0.0)], [at(-50.0, -150.0), at(-50.0, 150.0)]] {
            call(&mut r, "line", &format!(r#"{{"refs":[{a},{b}]}}"#));
        }
        call(&mut r, "arc", &format!(r#"{{"through":[{},{},{}]}}"#, at(100.0, 0.0), at(142.0, 18.0), at(160.0, 60.0)));
        call(&mut r, "rectangle", &square([-160.0, -110.0, -70.0, -20.0]));
        call(&mut r, "circle", &format!(r#"{{"center":{},"radius":{}}}"#, at(60.0, 80.0), 35.0 * MM));
        call(&mut r, "place_block", &format!(r#"{{"block":"Sash","at":{}}}"#, at(150.0, -80.0)));
        call(&mut r, "text", &format!(r#"{{"start":{},"text":"Hall","height":200}}"#, at(-150.0, 100.0)));
        for (k, (corners, deep)) in SOLIDS.into_iter().enumerate() {
            let outline = call(&mut r, "rectangle", &square(corners));
            call(&mut r, "extrude", &format!(r#"{{"outline":"{outline}","depth":{deep},"name":"Solid {k}"}}"#));
        }
        r.pad.book().to_json()
    })
}

/// Ludwig on the stage in a view, with the command taken in hand, or typed.
fn on(up: bool, view: View, mode: Mode, does: &str) -> Rig {
    let mut r = Rig::new(Catalogue::with(&ENTRIES));
    r.pad.command(Command::Load { book: stage(up).into() }).unwrap();
    r.cmd(r#"{"do":"select","sheet":"sill"}"#);
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.cmd(&format!(r#"{{"do":"mode","mode":"{}"}}"#, mode.id()));
    let k = MM * r.pad.viewport().px_per_unit;
    r.cmd(&format!(r#"{{"do":"zoom","k":{}}}"#, 1.0 / k));
    r.cmd(r#"{"do":"line","open":true}"#);
    r.cmd(&format!(r#"{{"do":"in_view","space":{}}}"#, view != View::Drawing));
    r.cmd(does);
    r
}

fn point(p: Point3) -> String {
    format!("[{},{},{}]", p.x, p.y, p.z)
}

/// The click of the page in 3D (`pointer3d.js`): a place for the step where the tool aims, else what lies there. `solid` is met there.
fn click(r: &mut Rig, view: View, at: Point2, solid: Option<usize>, takes: bool) {
    let Anchor::View { frame, .. } = r.sheet().head.anchor.clone() else { panic!("a figure") };
    let Frame::Plane { u, v, .. } = frame else { panic!("no camera") };
    let out = u.cross(v);
    let eye = if view == View::Aslant { out * 0.8 - v * 0.6 } else { out };
    let deep = solid.map_or(0.0, |k| SOLIDS[k].1);
    let through = frame.to_world(at).unwrap() + out * deep;
    let away = if view == View::Aslant { r#","away":90000"# } else { "" };
    let sight = format!(
        r#""through":{},"eye":{}{away},"mm_per_px":{}"#,
        point(through),
        point(Point3::default() + eye),
        1.0 / r.pad.viewport().px_per_unit
    );
    let (at, out) = (point(through), point(Point3::default() + out));
    if r.pad.chrome().aims {
        let face = if solid.is_some() { format!(r#","face":{{"at":{at},"out":{out}}}"#) } else { String::new() };
        r.cmd(&format!(r#"{{"do":"sight",{sight}{face},"take":false}}"#));
        if takes {
            r.cmd(&format!(r#"{{"do":"sight",{sight}{face},"take":true}}"#));
        }
        return;
    }
    if !takes {
        return;
    }
    let (part, face) = match solid {
        Some(k) => (format!(r#""part":"{}","place":0,"#, solid_id(r, k).0), format!(r#","at":{at},"out":{out}"#)),
        None => Default::default(),
    };
    r.cmd(&format!(r#"{{"do":"part",{part}"more":false,"touch":false,"seen":{{{sight}{face}}}}}"#));
}

fn solid_id(r: &Rig, k: usize) -> PartId {
    let name = format!("Solid {k}");
    r.pad.book().parts.iter().find(|p| p.def.name == name).unwrap().id()
}

fn act(r: &mut Rig, view: View, step: Do) {
    match step {
        Tap(x, y) if view == View::Drawing || !r.pad.chrome().in_space => {
            r.tap(Point2::new(x * MM, y * MM));
        }
        Hover(x, y) if view == View::Drawing || !r.pad.chrome().in_space => r.hover(Point2::new(x * MM, y * MM)),
        Tap(x, y) | Hover(x, y) => click(r, view, Point2::new(x * MM, y * MM), None, matches!(step, Tap(..))),
        Solid(k) => {
            let [a, b, c, d] = SOLIDS[k].0;
            // The left side of the first and the right one of the second are clear of the other.
            let at = Point2::new([a, c][k] * MM, (b + d) / 2.0 * MM);
            if view == View::Drawing {
                r.tap(at);
            } else {
                // A step that looks for no solid takes the place on the drawing.
                let solid = Some(k).filter(|_| !r.pad.chrome().aims);
                click(r, view, at, solid, true);
            }
        }
        Type(text) => typed(r, text),
        Key(key) => {
            let _ = r.pad.command(json::from_str(&format!(r#"{{"do":"{key}"}}"#)).unwrap());
        }
    }
}

/// With each number to a hundredth: a place on a drawing comes by way of the screen.
fn rounded(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(at) = rest.find(|c: char| c.is_ascii_digit()) {
        let at = if rest[..at].ends_with('-') { at - 1 } else { at };
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let end = rest[1..].find(|c: char| !(c.is_ascii_digit() || c == '.')).map_or(rest.len(), |n| n + 1);
        let end = if rest[end..].starts_with("e-") {
            end + 2 + rest[end + 2..].find([' ', ',', ')']).unwrap_or(0)
        } else {
            end
        };
        match rest[..end].parse::<f64>() {
            Ok(n) if rest[..end].contains('.') => out.push_str(&format!("{}", (n * 100.0).round() / 100.0 + 0.0)),
            _ => out.push_str(&rest[..end]),
        }
        rest = &rest[end..];
    }
    out + rest
}

/// What the book holds and what was said last, without the names that only count.
fn stands(r: &Rig) -> Vec<String> {
    let book = r.pad.book();
    let mut names = BTreeMap::new();
    let mut out = Vec::new();
    for sheet in &book.sheets {
        names.insert(sheet.id().0, format!("sheet {}", names.len()));
        for item in sheet.live() {
            names.insert(item.meta.id.clone(), format!("item {}", names.len()));
            out.push(format!("{} {:?} {:?}", sheet.head.name, item.body, item.place));
        }
    }
    out.extend(book.parts.iter().filter(|p| !p.meta.deleted).map(|p| format!("{:?}", p.def)));
    let chrome = r.pad.chrome();
    // On a drawing it adds where it shows.
    let said = chrome.notice.map(|n| n.text.replace(": it shows in 3D", ""));
    out.push(format!("says {said:?}"));
    out.push(format!("in hand {} on {}", chrome.current, r.sheet().head.name));
    let named =
        |line: String| names.iter().fold(rounded(&line), |line, (id, name)| line.replace(&format!("{id:?}"), name));
    out.into_iter().map(named).collect()
}

/// The commands of 2D and 3D that a hand works with, and which of them stay flat.
fn commands() -> Vec<(Mode, &'static str, Seen)> {
    // Sketch lies flat itself: it goes over what is in view.
    let all = tools().into_iter().filter(|(mode, t)| *mode != Mode::Sketch && t.id != "select");
    all.map(|(mode, t)| (mode, t.id, t.cmd.needs.seen)).collect()
}

/// What picks a face or an edge of a solid, which a drawing does not have.
const OF_SOLIDS: [&str; 2] = ["work_plane", "move_drawing"];

/// What changes the line itself on a drawing, where a click takes the outline, and how the solid stands in 3D, where a click takes the
/// solid. Both leave the solid at the same place, and `in_space/both.rs` has the two picked together.
const PARTED: [&str; 6] = ["stretch", "move", "copy", "mirror", "scale", "array"];

/// What asks how high it goes: seen aslant that goes up with the pointer, where a drawing takes how far away it is (PLAN 2.28). So there
/// the hand ends before that click; `in_space/height.rs` says what the click does.
const UP: [&str; 6] = ["extrude", "loft", "box", "cylinder", "cone", "helix"];

fn asks_how_high(r: &Rig) -> bool {
    matches!(talk(r).step, Step::Own("Height" | "Depth"))
}

/// Where the hands of one kind of view part from the drawing, up to the end of the command.
fn parted(up: bool, hands: &[(&str, &[Do])]) -> Vec<String> {
    let mut apart = Vec::new();
    for (mode, id, _) in
        commands().into_iter().filter(|(_, id, seen)| !matches!(seen, Seen::Flat(_)) && !OF_SOLIDS.contains(id))
    {
        let does = format!(r#"{{"do":"run","id":"{id}"}}"#);
        for way in 0..ways(&talk(&on(up, View::Drawing, mode, &does))) {
            for (hand, steps) in hands {
                if ["body", "pair"].contains(hand) && PARTED.contains(&id) {
                    continue;
                }
                let mut lasts = steps.len();
                let [drawing, straight, aslant] = [View::Drawing, View::Straight, View::Aslant].map(|view| {
                    let mut r = on(up, view, mode, &does);
                    (0..way).for_each(|_| act(&mut r, view, Key("cycle")));
                    let mut each = Vec::new();
                    for &step in &steps[..lasts] {
                        let points = matches!(step, Tap(..) | Hover(..) | Solid(_));
                        if view == View::Aslant && points && UP.contains(&id) && asks_how_high(&r) {
                            break;
                        }
                        act(&mut r, view, step);
                        each.push(stands(&r));
                        if view == View::Drawing && r.pad.chrome().current != id {
                            break;
                        }
                    }
                    lasts = each.len();
                    each
                });
                for (view, there) in [("straight", straight), ("aslant", aslant)] {
                    let Some(at) = drawing.iter().zip(&there).position(|(a, b)| a != b) else { continue };
                    let only = |a: &[String], b: &[String]| {
                        let more: Vec<_> = a.iter().filter(|line| !b.contains(line)).cloned().collect();
                        more.join(" | ").chars().take(260).collect::<String>()
                    };
                    let (a, b) = (&drawing[at], &there[at]);
                    apart.push(format!(
                        "{id} {way} {hand} {view} at {:?}\n   drawing {}\n   3D      {}",
                        steps[at],
                        only(a, b),
                        only(b, a)
                    ));
                    break;
                }
            }
        }
    }
    apart
}

fn same(up: bool, hands: &[(&str, &[Do])]) {
    let apart = parted(up, hands);
    assert!(apart.is_empty(), "{} hands part:\n{}", apart.len(), apart.join("\n"));
}

#[test]
fn places_and_lines_on_a_plan_are_the_same_in_3d() {
    same(false, &HANDS[..2]);
}

#[test]
fn shapes_on_a_plan_are_the_same_in_3d() {
    same(false, &HANDS[2..4]);
}

#[test]
fn solids_and_corners_on_a_plan_are_the_same_in_3d() {
    same(false, &HANDS[4..]);
}

#[test]
fn places_and_lines_on_an_upright_view_are_the_same_in_3d() {
    same(true, &HANDS[..2]);
}

#[test]
fn shapes_on_an_upright_view_are_the_same_in_3d() {
    same(true, &HANDS[2..4]);
}

#[test]
fn solids_and_corners_on_an_upright_view_are_the_same_in_3d() {
    same(true, &HANDS[4..]);
}

/// Every command does something in 3D with one of the hands, or it stands here with why none of them can.
#[test]
fn every_command_does_something_in_3d() {
    const NONE: [&str; 0] = [];
    let mut idle = Vec::new();
    for (mode, id, seen) in commands() {
        if matches!(seen, Seen::Flat(_)) {
            continue;
        }
        let does = format!(r#"{{"do":"run","id":"{id}"}}"#);
        let began = stands(&on(false, View::Aslant, mode, r#"{"do":"cancel"}"#));
        let works = HANDS.iter().any(|(_, steps)| {
            let mut r = on(false, View::Aslant, mode, &does);
            steps.iter().any(|&step| {
                act(&mut r, View::Aslant, step);
                let now = stands(&r);
                now[..now.len() - 2] != began[..began.len() - 2] || r.pad.chrome().line.told > 0
            })
        });
        if !works && !NONE.contains(&id) {
            idle.push(id);
        }
    }
    assert!(idle.is_empty(), "{idle:?}");
}

/// By key, by word and by the rail a command is in hand the same, in the view one is in, or it says why it cannot be.
#[test]
fn a_command_stays_in_the_view_or_says_why_not() {
    let mut wrong = Vec::new();
    for up in [false, true] {
        for (mode, id, seen) in commands() {
            let name = table::find(id).map_or(id, |cmd| cmd.name);
            let ask = [
                format!(r#"{{"do":"run","id":"{id}"}}"#),
                format!(r#"{{"do":"pick","tool":"{id}"}}"#),
                format!(r#"{{"do":"typed","text":"{name}"}}"#),
            ];
            let state = ask.each_ref().map(|does| {
                let r = on(up, View::Aslant, mode, does);
                let now = r.pad.chrome();
                let faces = match &r.sheet().head.anchor {
                    Anchor::View { frame, .. } => frame.faces(),
                    _ => None,
                };
                let typed = now.line.said.last().filter(|_| does.contains("typed")).map(|s| s.text.clone());
                let said = now.notice.map(|n| n.text).or(typed.filter(|t| t != name));
                (now.current, now.in_space, faces, said)
            });
            let (current, space, faces, said) = &state[0];
            let why = |why: &str| said.as_ref().is_some_and(|s| s.contains(why));
            let right = match seen {
                Seen::Anywhere => *space && said.is_none(),
                Seen::Flat(reason) => !space && why(reason),
                Seen::Plan(reason) => *space && *faces == Some(true) && up == why(reason),
            };
            // A name of another mode is answered with where it works.
            let elsewhere = state[2].3.as_ref().is_some_and(|s| s.contains(" works in "));
            let same = state[1] == state[0] && (elsewhere || state[2] == state[0]);
            if !right || *current != id || !same {
                wrong.push(format!("{id} up {up}: {state:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}:\n{}", wrong.len(), wrong.join("\n"));
}
