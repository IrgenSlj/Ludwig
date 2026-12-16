//! Ludwig's dimension (docs/PLANE.md 12.3): the hand's picks and the call make the same item to the bit, each point
//! kept on the curve its snap named, so a trim or a fillet after it moves the point with its curve and measures
//! it again in the same step.

mod rig;

use ludwig_drafting::ENTRIES;
use ludwig_plane::path::Span;
use ludwig_plane::snap::On;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::json;
use ludwig_sketchbook::model::{Anchor, Body, Dimension, DimensionKind, ItemId, Number};
use ludwig_sketchbook::pad::Command;
use ludwig_sketchbook::scale::whole_mm;
use ludwig_sketchbook::tool::catalogue::Catalogue;
use rig::{Rig, on, path};

/// The rig, its sheet at 1:100 when `scale` says so.
fn rig(scale: Option<f64>) -> Rig {
    let mut r = Rig::new(Catalogue::with(&ENTRIES));
    let mut book = r.pad.book().clone();
    for sheet in &mut book.sheets {
        sheet.head.anchor = Anchor::Page { scale };
    }
    r.pad.command(Command::Load { book: book.to_json() }).unwrap();
    r.cmd(r#"{"do":"pick","tool":"select"}"#);
    r
}

fn call(r: &mut Rig, row: &str, data: &str) -> Result<(), String> {
    let proposal = r.pad.call(row, &json::parse(data).unwrap(), vec![]).map_err(|e| format!("{e:?}"))?;
    let (base, id) = (proposal.base, proposal.id.clone());
    r.pad.commit_proposal(base, &id).unwrap();
    Ok(())
}

fn dimensions(r: &Rig) -> Vec<(ItemId, Dimension)> {
    let sheet = r.sheet();
    let of = |i: &ludwig_sketchbook::model::Item| match &i.body {
        Body::Dimension(d) => Some((ItemId(i.meta.id.clone()), d.clone())),
        _ => None,
    };
    sheet.live().filter_map(of).collect()
}

fn only(r: &Rig) -> Dimension {
    let mut all = dimensions(r);
    assert_eq!(all.len(), 1);
    all.pop().unwrap().1
}

/// The wall's start, the beam's top end, and a line through the beam's foot: linear along x, or aligned.
fn typed(along: bool, text: &str) -> String {
    let along = if along { r#","along":0"# } else { "" };
    format!(
        r#"{{"a":{{"on":"end","curve":{{"item":"wall"}},"t":0}},"b":{{"on":"end","curve":{{"item":"beam"}},"t":1}},"line":{{"on":"end","curve":{{"item":"beam"}},"t":0}}{along}{text}}}"#
    )
}

fn picks(r: &mut Rig, aligned: bool) {
    r.cmd(r#"{"do":"pick","tool":"dimension"}"#);
    r.pick(r.at(-200.0, 0.0));
    r.pick(r.at(-50.0, 150.0));
    if aligned {
        r.cmd(r#"{"do":"cycle"}"#);
    }
    r.pick(r.at(-50.0, -150.0));
}

/// A sheet length at 1:100, as a drawing writes it.
fn at_100(units: f64) -> String {
    whole_mm(units * 100.0)
}

#[test]
fn a_dimension_picked_is_the_call_to_the_bit() {
    for aligned in [false, true] {
        let mut hand = rig(Some(100.0));
        picks(&mut hand, aligned);
        let mut typed_in = rig(Some(100.0));
        call(&mut typed_in, "dimension", &typed(!aligned, "")).unwrap();
        assert_eq!(dimensions(&hand), dimensions(&typed_in), "aligned: {aligned}");

        let d = only(&hand);
        let (a, b) = (hand.at(-200.0, 0.0), hand.at(-50.0, 150.0));
        assert_eq!(
            *d.on,
            [Some(On::End { curve: on("wall", 0), t: 0.0 }), Some(On::End { curve: on("beam", 0), t: 1.0 }), None]
        );
        assert_eq!((d.a, d.b, d.at), (a, b, Some(hand.at(-50.0, -150.0))));
        assert_eq!(d.number, Number::Plain);
        if aligned {
            assert_eq!(d.kind, DimensionKind::Aligned);
            assert_eq!(d.text, at_100(a.distance(b)));
        } else {
            assert_eq!(d.kind, DimensionKind::Linear(ludwig_sketchbook::Vec2::new(1.0, 0.0)));
            assert_eq!(d.text, at_100(b.x - a.x));
        }
    }
}

#[test]
fn on_a_sheet_not_to_scale_the_number_is_typed() {
    let mut typed_in = rig(None);
    let refused = call(&mut typed_in, "dimension", &typed(true, "")).unwrap_err();
    assert!(refused.contains("not to scale"), "{refused}");
    call(&mut typed_in, "dimension", &typed(true, r#","text":" 3000 ""#)).unwrap();

    let mut hand = rig(None);
    picks(&mut hand, false);
    assert_eq!(only(&hand).text, "", "laid with its number open");
    hand.cmd(r#"{"do":"text","text":"3000"}"#);
    hand.cmd(r#"{"do":"pick","tool":"select"}"#);
    assert_eq!(dimensions(&hand), dimensions(&typed_in));
    assert_eq!((only(&hand).text.as_str(), only(&hand).number), ("3000", Number::Typed));
}

#[test]
fn a_dimension_needs_its_points_apart_along_it() {
    let mut r = rig(Some(100.0));
    let level = r#"{"a":{"on":"end","curve":{"item":"beam"},"t":0},"b":{"on":"end","curve":{"item":"beam"},"t":1},"line":[0,0],"along":0}"#;
    assert!(call(&mut r, "dimension", level).unwrap_err().contains("not apart"));
    let lost = r#"{"a":{"on":"end","curve":{"item":"gone"},"t":0},"b":[0,0],"line":[1,1]}"#;
    assert!(call(&mut r, "dimension", lost).unwrap_err().contains("a does not resolve"));
    assert!(dimensions(&r).is_empty());
}

/// The wall dimensioned end to end, aligned, below it.
fn wall_dimensioned() -> Rig {
    let mut r = rig(Some(100.0));
    let data = r#"{"a":{"on":"end","curve":{"item":"wall"},"t":0},"b":{"on":"end","curve":{"item":"wall"},"t":1},"line":{"on":"end","curve":{"item":"beam"},"t":0}}"#;
    call(&mut r, "dimension", data).unwrap();
    r
}

fn wall_ends(r: &Rig) -> (Point2, Point2) {
    let wall = path(r.sheet().item(&ItemId("wall".into())).unwrap());
    let Some(Span::Line { to }) = wall.spans().next() else { panic!("a straight wall") };
    (wall.start(), to)
}

fn point(p: Point2) -> String {
    format!("[{},{}]", p.x, p.y)
}

#[test]
fn a_trim_after_it_moves_the_end_with_the_wall_and_measures_again() {
    let mut r = wall_dimensioned();
    let before = only(&r);
    let near = point(r.at(60.0, 0.0));
    call(
        &mut r,
        "trim",
        &format!(r#"{{"pick":{{"curve":{{"item":"wall"}},"near":{near}}},"boundaries":[{{"item":"beam"}}]}}"#),
    )
    .unwrap();
    let (start, end) = wall_ends(&r);
    let d = only(&r);
    assert_eq!((d.a, d.b), (start, end), "the end follows the wall to the beam");
    assert!(d.b.distance(r.at(-50.0, 0.0)) < 1e-9, "at the beam");
    assert_eq!(d.text, at_100(start.distance(end)));
    assert_eq!(d.on, before.on, "the wall kept its one span, so its end stays kept");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(only(&r), before, "one undo takes back the trim and the dimension's step");
}

#[test]
fn a_fillet_after_it_moves_the_end_to_the_round_and_measures_again() {
    let mut r = wall_dimensioned();
    let before = only(&r);
    let radius = r.at(0.0, 0.0).distance(r.at(20.0, 0.0));
    let (wall, beam) = (point(r.at(-120.0, 0.0)), point(r.at(-50.0, 80.0)));
    let picks = format!(
        r#"{{"picks":[{{"curve":{{"item":"wall"}},"near":{wall}}},{{"curve":{{"item":"beam"}},"near":{beam}}}],"radius":{radius}}}"#
    );
    call(&mut r, "fillet", &picks).unwrap();
    let (start, end) = wall_ends(&r);
    let d = only(&r);
    assert_eq!((d.a, d.b), (start, end), "the end follows the wall to where the round meets it");
    assert!((end.x - (r.at(-50.0, 0.0).x - radius)).abs() < 1e-9);
    assert_eq!(d.text, at_100(start.distance(end)));
    assert_ne!(d.text, before.text);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(only(&r), before);
}
