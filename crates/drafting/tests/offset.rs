//! M9.4: offset by pick and by call, one row and one result.

mod rig;

use ludwig_drafting::ENTRIES;
use ludwig_plane::path::Path;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::gesture::Phase;
use ludwig_sketchbook::json;
use ludwig_sketchbook::model::{Item, ItemId};
use ludwig_sketchbook::pad::Command;
use ludwig_sketchbook::paint::Geom;
use ludwig_sketchbook::tool::catalogue::Catalogue;
use rig::{Rig, path};

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn rig() -> Rig {
    Rig::new(Catalogue::with(&ENTRIES))
}

/// Calls a row and commits it: the items made.
fn run(rig: &mut Rig, op: &str, data: &str) -> Vec<ItemId> {
    let proposal = rig.pad.call(op, &json::parse(data).unwrap(), vec![]).unwrap();
    let made = proposal.made().map(|(id, ..)| id.clone()).collect();
    let (base, id) = (proposal.base, proposal.id.clone());
    rig.pad.commit_proposal(base, &id).unwrap();
    made
}

fn refused(rig: &mut Rig, data: &str) -> String {
    let before = rig.pad.book().to_json();
    let why = rig.pad.call("offset", &json::parse(data).unwrap(), vec![]).unwrap_err().to_string();
    assert_eq!(rig.pad.book().to_json(), before);
    why
}

fn geometry<'a>(rig: &'a Rig, id: &ItemId) -> &'a Path {
    path(rig.sheet().item(id).unwrap())
}

/// Every path still on the sheet, the rig's own three aside.
fn all(rig: &Rig) -> Vec<Path> {
    let ours = |i: &&Item| !i.meta.deleted && !["wall", "beam", "arc"].contains(&i.meta.id.as_str());
    rig.sheet().items.iter().filter(ours).map(|i| path(i).clone()).collect()
}

const RECTANGLE: &str = r#"{"corners":[[40,-85],[110,-25]]}"#;

#[test]
fn the_picks_the_preview_and_the_call_make_one_path_and_one_undo() {
    let (mut typed, mut hand) = (rig(), rig());
    let id = run(&mut typed, "rectangle", RECTANGLE).remove(0);
    assert_eq!(run(&mut hand, "rectangle", RECTANGLE)[0], id);
    let source = geometry(&typed, &id).clone();
    let made = run(&mut typed, "offset", &format!(r#"{{"item":"{}","side":"right","distance":15}}"#, id.0));
    let [made] = &made[..] else { panic!("expected one path") };
    assert_eq!(geometry(&typed, made).start(), p(25.0, -10.0));
    assert_eq!(geometry(&typed, made).curves().len(), 4);
    assert_eq!(typed.sheet().item(made).unwrap().pen(), typed.sheet().item(&id).unwrap().pen());

    hand.cmd(r#"{"do":"pick","tool":"offset"}"#);
    hand.pick(p(75.0, -85.0));
    assert_eq!(all(&hand).len(), 1, "the first pick only chooses the path");
    hand.cmd(r#"{"do":"text","text":"15"}"#);
    hand.ev(Phase::Move, hand.pad.viewport().to_screen(p(75.0, -120.0)));
    let draft = hand.pad.take_scene().draft.unwrap();
    let Geom::Path { path: preview, .. } = &draft.parts[0].geom else { panic!("expected path preview") };
    assert_eq!(preview, geometry(&typed, made));
    assert!(draft.hidden.is_empty(), "the source stays in sight");
    hand.pick(p(75.0, -120.0));
    assert_eq!(all(&hand), all(&typed));
    hand.cmd(r#"{"do":"undo"}"#);
    assert_eq!(all(&hand), [source]);
    hand.cmd(r#"{"do":"redo"}"#);
    let book = hand.pad.book().to_json();
    typed.pad.command(Command::Load { book }).unwrap();
    assert_eq!(all(&typed), all(&hand));
}

#[test]
fn tab_goes_through_the_corners_and_the_cursor_gives_the_side() {
    let mut r = rig();
    run(&mut r, "rectangle", RECTANGLE);
    r.cmd(r#"{"do":"pick","tool":"offset"}"#);
    r.pick(p(75.0, -85.0));
    let spans = |r: &mut Rig, at: Point2| {
        r.ev(Phase::Move, r.pad.viewport().to_screen(at));
        let draft = r.pad.take_scene().draft.unwrap();
        let Geom::Path { path, .. } = &draft.parts[0].geom else { panic!("expected path preview") };
        path.curves().len()
    };
    // Miter, round, bevel, and miter again.
    for want in [4, 8, 8, 4] {
        assert_eq!(spans(&mut r, p(75.0, -100.0)), want);
        assert_eq!(spans(&mut r, p(75.0, -60.0)), 4, "inside, every corner is sharp");
        r.cmd(r#"{"do":"cycle"}"#);
    }
}

#[test]
fn each_part_is_an_item_and_a_circle_stays_a_circle() {
    let mut r = rig();
    // Two squares of 40 mm joined by a neck 10 mm wide.
    let bell = r#"{"refs":[[0,0],[40,0],[40,15],[80,15],[80,0],[120,0],[120,40],[80,40],[80,25],[40,25],[40,40],[0,40]],"closed":true}"#;
    let bell = run(&mut r, "polyline", bell).remove(0);
    let parts = run(&mut r, "offset", &format!(r#"{{"item":"{}","side":"left","distance":6}}"#, bell.0));
    assert_eq!(parts.len(), 2);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(all(&r).len(), 1, "one undo takes both");
    let circle = run(&mut r, "circle", r#"{"center":[0,-100],"radius":30}"#).remove(0);
    let inner = run(&mut r, "offset", &format!(r#"{{"item":"{}","side":"left","distance":10}}"#, circle.0)).remove(0);
    assert_eq!(geometry(&r, &inner).circle().map(|c| c.radius()), Some(20.0));
}

#[test]
fn a_refusal_says_why_and_leaves_the_sheet() {
    let mut r = rig();
    let id = run(&mut r, "rectangle", RECTANGLE).remove(0).0;
    let bow = run(&mut r, "polyline", r#"{"refs":[[0,0],[10,10],[10,0],[0,10]],"closed":true}"#).remove(0).0;
    for (args, why) in [
        (format!(r#"{{"item":"{id}","side":"left","distance":30}}"#), "nothing is left at this distance"),
        (format!(r#"{{"item":"{id}","side":"left","distance":0}}"#), "a distance above zero"),
        (format!(r#"{{"item":"{id}","side":"in","distance":5}}"#), "expected left or right"),
        (format!(r#"{{"item":"{id}","side":"left","distance":5,"join":"square"}}"#), "expected miter, round or bevel"),
        (format!(r#"{{"item":"{bow}","side":"left","distance":1}}"#), "crosses or touches itself"),
        (r#"{"item":"nothing","side":"left","distance":5}"#.to_string(), "not on the sheet"),
    ] {
        let got = refused(&mut r, &args);
        assert!(got.contains(why), "{args}: {got}");
    }
}
