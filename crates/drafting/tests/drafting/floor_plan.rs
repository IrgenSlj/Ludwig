//! Floor plan (X12): the parts cut level over the drawing in hand, by a click, by a number typed and by call alike.

use crate::rig::Rig;
use crate::rig::framed::{commit, framed, sid};
use ludwig_book::Point3;
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::json;
use ludwig_book::model::{Anchor, Definition, How, ItemId, PartId};
use ludwig_book::placed::{Seen, seen_as};
use ludwig_book::section::{HIDDEN_LAYER, views};
use ludwig_sketchbook::Point2;

/// The flat frame's figure in hand, and the frame as a part.
fn rig() -> Rig {
    let mut r = framed();
    r.cmd(r#"{"do":"sheet_state","sheet":"sill","hidden":true}"#);
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    let def = Definition {
        name: "Frame".into(),
        of: sid("frame"),
        outline: ItemId("outline".into()),
        holes: vec![],
        how: How::Depth(90.0),
        places: vec![Frame::plan(Point3::default())].into(),
        with: vec![],
        finish: Default::default(),
        halves: vec![],
        about: Default::default(),
    };
    commit(&mut r, vec![Edit::AddPart { id: PartId("frame".into()), def }]);
    r
}

fn call(r: &mut Rig, args: &str) -> Result<(), String> {
    let made = r.pad.call("floor_plan", &json::parse(args).unwrap(), vec![]).map_err(|e| e.to_string())?;
    let (base, id) = (made.base, made.id.clone());
    r.pad.commit_proposal(base, &id).map(drop).map_err(|e| e.to_string())
}

fn made(r: &Rig) -> Vec<(String, Frame)> {
    views(r.pad.book()).map(|(s, frame, _)| (s.head.name.clone(), *frame)).collect()
}

fn at(height: f64) -> Frame {
    Frame::plan(Point3::new(0.0, 0.0, height))
}

fn notice(r: &Rig) -> String {
    r.pad.chrome().notice.map(|n| n.text).unwrap_or_default()
}

#[test]
fn a_click_a_number_and_a_call_cut_the_same_plan() {
    let mut hand = rig();
    let drawn = hand.pad.book().sheet(&sid("frame")).unwrap().items.clone();
    hand.cmd(r#"{"do":"pick","tool":"floor_plan"}"#);
    hand.pick(Point2::new(600.0, 100.0));
    assert_eq!(made(&hand), [("Floor plan 1".into(), at(1000.0))], "a metre over the drawing: {}", notice(&hand));
    let sheet = views(hand.pad.book()).next().unwrap().0;
    assert_eq!(seen_as(sheet), Some(Seen::Plan));
    assert_eq!(hand.pad.active_sheet(), &sheet.id(), "a hand goes on with the plan it made (2.13)");
    assert_eq!(notice(&hand), "Floor plan 1 is made and open");
    assert_eq!(hand.pad.book().sheet(&sid("frame")).unwrap().items, drawn, "the drawn outlines stay");
    assert!(
        hand.pad.book().layer_named(HIDDEN_LAYER, None).is_none(),
        "a plan has no hidden lines, so no layer of them"
    );
    let mut called = rig();
    call(&mut called, "{}").unwrap();
    assert_eq!(made(&called), made(&hand));
    assert_eq!(called.pad.active_sheet(), &sid("frame"), "a call opens nothing");
    hand.cmd(r#"{"do":"undo"}"#);
    assert!(made(&hand).is_empty(), "one undo takes it back");
    assert_eq!(hand.pad.active_sheet(), &sid("frame"), "and the hand is on the drawing again");

    // In the command line: its short name, then the height.
    let mut typed = rig();
    typed.cmd(r#"{"do":"line","open":true}"#);
    typed.cmd(r#"{"do":"typed","text":"fp"}"#);
    typed.cmd(r#"{"do":"typed","text":"1200"}"#);
    assert_eq!(made(&typed), [("Floor plan 1".into(), at(1200.0))], "{}", notice(&typed));
    let mut called = rig();
    call(&mut called, r#"{"level":1200,"name":"Ground floor"}"#).unwrap();
    assert_eq!(made(&called), [("Ground floor".into(), at(1200.0))]);
}

/// V398: a hand asks for one from the list of drawings, whatever is open: it is cut over the plan that the parts are drawn on.
#[test]
fn from_a_page_or_a_section_a_hand_cuts_over_the_parts_own_plan() {
    let mut r = rig();
    r.cmd(r#"{"do":"new_sheet","kind":"paper"}"#);
    r.cmd(r#"{"do":"pick","tool":"floor_plan"}"#);
    r.pick(Point2::new(100.0, 100.0));
    assert_eq!(made(&r), [("Floor plan 1".into(), at(1000.0))], "{}", notice(&r));
    let from = |r: &mut Rig, sheet: &str| {
        r.cmd(&format!(r#"{{"do":"select","sheet":"{sheet}"}}"#));
        r.cmd(r#"{"do":"pick","tool":"floor_plan"}"#);
        r.pick(Point2::new(100.0, 100.0));
    };
    let cut = views(r.pad.book()).next().unwrap().0.id();
    from(&mut r, &cut.0);
    assert_eq!(made(&r).len(), 1, "a cut plan is refused, as its height would be over its own plane");
    assert!(notice(&r).contains("open the one the parts are drawn on"), "{}", notice(&r));
    let front = r.pad.call("view", &json::parse(r#"{"standing":"section_front"}"#).unwrap(), vec![]).unwrap();
    let (base, id) = (front.base, front.id.clone());
    r.pad.commit_proposal(base, &id).unwrap();
    let section = views(r.pad.book()).find(|(s, ..)| seen_as(s) == Some(Seen::Section)).unwrap().0.id();
    from(&mut r, &section.0);
    let plans = made(&r).into_iter().filter(|(_, frame)| *frame == at(1000.0)).count();
    assert_eq!(plans, 2, "from a section: {}", notice(&r));
}

#[test]
fn it_says_why_there_is_no_plan() {
    let mut r = rig();
    call(&mut r, r#"{"name":"Ground floor"}"#).unwrap();
    let why = call(&mut r, r#"{"name":"Ground floor"}"#).unwrap_err();
    assert!(why.contains("a floor plan needs a name no sheet has"), "{why}");
    // On a cut one there is nothing to stand on: its own plane hangs in the air.
    let cut = views(r.pad.book()).next().unwrap().0.id();
    r.cmd(&format!(r#"{{"do":"select","sheet":"{}"}}"#, cut.0));
    let why = call(&mut r, "{}").unwrap_err();
    assert!(why.contains("open the one the parts are drawn on"), "{why}");
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    commit(&mut r, vec![Edit::DeletePart { id: PartId("frame".into()) }]);
    let why = call(&mut r, "{}").unwrap_err();
    assert!(why.contains("no part to cut yet"), "{why}");
    r.cmd(r#"{"do":"pick","tool":"floor_plan"}"#);
    r.pick(Point2::new(600.0, 100.0));
    assert!(notice(&r).contains("no part to cut yet"), "{}", notice(&r));
}

/// 2.65: a book made by calls has no drawn plan, only the outlines its solids stand on. A call from any sheet cuts over those.
#[test]
fn a_book_with_only_outlines_gets_its_plan_by_one_call() {
    let mut r = rig();
    let text = r.pad.book().to_json();
    let view = r.pad.book().sheet(&sid("frame")).unwrap().head.anchor.clone();
    let Anchor::View { view, .. } = view else { panic!("a figure") };
    let text = text.replace(&format!("\"{view}\""), "\"outlines:frame\"");
    r.cmd(&format!(r#"{{"do":"load","book":{}}}"#, json::to_string(&text)));
    call(&mut r, "{}").unwrap();
    assert_eq!(made(&r), [("Floor plan 1".into(), at(1000.0))]);
    let cut = views(r.pad.book()).next().unwrap().0.id();
    r.cmd(&format!(r#"{{"do":"select","sheet":"{}"}}"#, cut.0));
    let why = call(&mut r, "{}").unwrap_err();
    let on = r.pad.book().sheet(&sid("frame")).unwrap().head.name.clone();
    assert!(why.ends_with(&format!("open the one the parts are drawn on: {on}")), "{why}");
    r.cmd(r#"{"do":"new_sheet","kind":"paper"}"#);
    call(&mut r, r#"{"level":1200}"#).unwrap();
    assert!(made(&r).contains(&("Floor plan 2".into(), at(1200.0))), "{:?}", made(&r));
}
