//! Revolve (K3b): a figure's closed path is turned about a straight line of the figure, by hand and by call alike.

use crate::rig::Rig;
use crate::rig::framed::{commit, framed, sid};
use ludwig_book::Point3;
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::json;
use ludwig_book::model::{Body, Construction, Definition, How, ItemId, Path, Turn, WHOLE_TURN};
use ludwig_book::paint::Geom;
use ludwig_book::refs::CurveRef;
use ludwig_drafting::refs::{TOL, segment};
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::gesture::Phase;
use ludwig_sketchbook::pad::Request;

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn iid(id: &str) -> ItemId {
    ItemId(id.into())
}

/// The flat frame's figure, with a line left of it and another through it.
fn rig() -> Rig {
    let mut r = framed();
    r.cmd(r#"{"do":"sheet_state","sheet":"sill","hidden":true}"#);
    for (id, x, top) in [("axis", -100.0, 1450.0), ("through", 600.0, 1000.0)] {
        let body = Body::Path(Path::new(segment(p(x, 300.0), p(x, top), TOL).unwrap(), 1.0));
        let pen = r.pad.style().pen;
        commit(&mut r, vec![Edit::Add { sheet: sid("frame"), id: iid(id), pen, layer: None, body }]);
    }
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    r
}

fn call(r: &mut Rig, args: &str) -> Result<String, String> {
    let ask = Request { id: "revolve".into(), args: json::parse(args).unwrap(), checks: vec![], layer: None };
    let said = r.pad.propose(ask).map(|p| p.summary("revolve", "frame")).map_err(|e| e.to_string())?;
    let id = r.pad.proposal().unwrap().id.clone();
    r.pad.commit_proposal(r.pad.revision(), &id).map_err(|e| e.to_string())?;
    Ok(said)
}

fn parts(r: &Rig) -> Vec<Definition> {
    r.pad.book().parts.iter().filter(|p| !p.meta.deleted).map(|p| p.def.clone()).collect()
}

fn notice(r: &Rig) -> String {
    r.pad.chrome().notice.map(|n| n.text).unwrap_or_default()
}

fn step(r: &Rig) -> Option<usize> {
    r.pad.chrome().status.choice.map(|c| c[0])
}

fn about(item: &str, span: usize, degrees: f64) -> How {
    rising(item, span, degrees, 0.0)
}

fn rising(item: &str, span: usize, degrees: f64, rise: f64) -> How {
    How::Turn(Turn { about: CurveRef { item: iid(item), span }, degrees, rise })
}

fn take(r: &mut Rig, degrees: &str) {
    r.cmd(r#"{"do":"pick","tool":"revolve"}"#);
    r.cmd(&format!(r#"{{"do":"text","text":"{degrees}"}}"#));
}

#[test]
fn the_hand_and_the_call_turn_the_same_part_in_one_step() {
    let mut r = rig();
    r.cmd(r#"{"do":"pick","tool":"revolve"}"#);
    assert_eq!(step(&r), Some(0));
    r.pick(p(1200.0, 700.0));
    assert_eq!((step(&r), parts(&r).len()), (Some(1), 0), "{}", notice(&r));
    r.pick(p(-100.0, 1400.0));
    let frame = Definition {
        name: "Part 1".into(),
        of: sid("frame"),
        outline: iid("outline"),
        holes: vec![iid("opening")],
        how: about("axis", 0, WHOLE_TURN),
        places: vec![Frame::plan(Point3::default())].into(),
        with: vec![],
        finish: Default::default(),
        halves: vec![],
        about: Default::default(),
    };
    assert_eq!(parts(&r), std::slice::from_ref(&frame), "{}", notice(&r));
    let mut typed = rig();
    let said = call(&mut typed, r#"{"outline":"outline","axis":{"item":"axis"}}"#).unwrap();
    assert!(said.contains("makes a solid, Part 1, turned 360 degrees about a line with 1 hole"), "{said}");
    assert_eq!(parts(&typed), parts(&r));
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(parts(&r), []);
}

/// The left side of the outline is span 3, and the axis lies beside it.
#[test]
fn a_side_of_the_outline_is_an_axis_and_the_angle_is_typed() {
    let mut r = rig();
    take(&mut r, "-90");
    r.pick(p(1200.0, 700.0));
    r.pick(p(0.0, 700.0));
    assert_eq!(parts(&r)[0].how, about("outline", 3, -90.0), "{}", notice(&r));
    let mut typed = rig();
    let args = r#"{"outline":"outline","axis":{"item":"outline","span":3},"degrees":-90,"holes":[],"name":"Leaf"}"#;
    call(&mut typed, args).unwrap();
    assert_eq!(parts(&typed)[0], Definition { name: "Leaf".into(), holes: vec![], ..parts(&r)[0].clone() });
}

/// Two turns and a half over 4,500 mm, said by the angle or by the 1,800 mm that each turn takes.
#[test]
fn a_part_rises_as_it_turns_by_hand_and_by_call() {
    let wanted = rising("axis", 0, 900.0, 4500.0);
    let by_hand = |said: &[&str]| {
        let mut r = rig();
        r.cmd(r#"{"do":"pick","tool":"revolve"}"#);
        for text in said {
            r.cmd(&format!(r#"{{"do":"typed","text":"{text}"}}"#));
        }
        r.pick(p(1200.0, 700.0));
        r.pick(p(-100.0, 1400.0));
        r
    };
    for said in
        [&["turned 900", "rise 4500"][..], &["rise 4500", "each turn 1800"], &["rise 1", "each turn 1800", "rise 4500"]]
    {
        let r = by_hand(said);
        assert_eq!(parts(&r).first().map(|d| &d.how), Some(&wanted), "{said:?}: {}", notice(&r));
    }
    // How far it goes round, typed last, counts; and the way round stays when a turn's share is typed.
    let r = by_hand(&["rise 4500", "each turn 1800", "turned -90", "each turn 9000"]);
    assert_eq!(parts(&r)[0].how, rising("axis", 0, -180.0, 4500.0), "{}", notice(&r));
    for args in [r#""rise":4500,"degrees":900"#, r#""rise":4500,"pitch":1800"#] {
        let mut r = rig();
        let said = call(&mut r, &format!(r#"{{"outline":"outline","axis":{{"item":"axis"}},{args}}}"#)).unwrap();
        assert!(said.contains("turned 900 degrees about a line and 4500 mm along it"), "{said}");
        assert_eq!(parts(&r)[0].how, wanted);
        // One of the two changes, and the other stays.
        let id = r.pad.book().parts[0].meta.id.clone();
        call(&mut r, &format!(r#"{{"part":"{id}","rise":-3000}}"#)).unwrap();
        assert_eq!(parts(&r)[0].how, rising("axis", 0, 900.0, -3000.0));
        call(&mut r, &format!(r#"{{"part":"{id}","rise":0,"degrees":90}}"#)).unwrap();
        assert_eq!(parts(&r)[0].how, about("axis", 0, 90.0));
    }
    let mut r = rig();
    for (args, why) in [
        (r#""axis":{"item":"axis"},"rise":4500,"degrees":900,"pitch":1800"#, "one of the two"),
        (r#""axis":{"item":"axis"},"pitch":1800"#, "give that too"),
        (r#""axis":{"item":"axis"},"rise":4500,"pitch":0"#, "up to 100 times"),
        (r#""axis":{"item":"axis"},"rise":4500,"degrees":36001"#, "up to 100 times"),
        (r#""axis":{"item":"axis"},"degrees":900"#, "up to 360 degrees"),
        (r#""axis":{"item":"outline","span":3},"rise":4500"#, "touches that line"),
    ] {
        let said = call(&mut r, &format!(r#"{{"outline":"outline",{args}}}"#)).unwrap_err();
        assert!(said.contains(why), "{said}");
    }
    assert_eq!(parts(&r), []);
}

#[test]
fn a_line_drawn_on_a_side_of_the_outline_is_no_puzzle() {
    let mut r = rig();
    let body = Body::Path(Path::new(segment(p(0.0, 0.0), p(0.0, 1450.0), TOL).unwrap(), 1.0));
    let pen = r.pad.style().pen;
    commit(&mut r, vec![Edit::Add { sheet: sid("frame"), id: iid("on_it"), pen, layer: None, body }]);
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    r.cmd(r#"{"do":"pick","tool":"revolve"}"#);
    r.pick(p(0.0, 700.0));
    r.pick(p(0.0, 700.0));
    assert_eq!(parts(&r).len(), 1, "{}", notice(&r));
}

#[test]
fn a_pick_or_a_call_that_cannot_be_turned_says_why() {
    let mut r = rig();
    r.cmd(r#"{"do":"pick","tool":"revolve"}"#);
    r.pick(p(-600.0, 1000.0));
    assert!(notice(&r).contains("closed path"), "{}", notice(&r));
    r.pick(p(1200.0, 700.0));
    r.pick(p(600.0, 800.0));
    assert!(notice(&r).contains("lies on both sides"), "{}", notice(&r));
    r.pick(p(2000.0, 2000.0));
    assert!(notice(&r).contains("straight line"), "{}", notice(&r));
    assert_eq!((step(&r), parts(&r).len()), (Some(1), 0), "the outline is still in hand");
    r.cmd(r#"{"do":"text","text":"400"}"#);
    r.pick(p(-100.0, 1000.0));
    assert!(notice(&r).contains("up to 360 degrees"), "{}", notice(&r));
    r.cmd(r#"{"do":"text","text":""}"#);
    r.pick(p(-100.0, 1000.0));
    assert_eq!(parts(&r)[0].how, about("axis", 0, WHOLE_TURN));

    let mut typed = rig();
    for (args, why) in [
        (r#"{"outline":"outline","axis":{"item":"through"}}"#, "lies on both sides"),
        (r#"{"outline":"outline","axis":{"item":"outline","span":9}}"#, "no straight line"),
        (r#"{"outline":"outline","axis":{"item":"axis"},"degrees":0}"#, "up to 360"),
        (r#"{"outline":"axis","axis":{"item":"axis"}}"#, "no closed path"),
        (r#"{"outline":"outline"}"#, "axis"),
    ] {
        let said = call(&mut typed, args).unwrap_err();
        assert!(said.contains(why), "{said}");
    }
    assert_eq!(parts(&typed), []);
}

/// Over the line the mirror image of the outline is shown: together they are the section of a whole turn.
#[test]
fn a_hover_shows_the_outline_then_its_image_over_the_line() {
    let mut r = rig();
    r.cmd(r#"{"do":"pick","tool":"revolve"}"#);
    // A scene holds a draft only when it changed.
    let mut shown = 0;
    let mut paths = |r: &mut Rig, at: Point2| {
        r.ev(Phase::Move, r.pad.viewport().to_screen(at));
        if let Some(d) = r.pad.take_scene().draft {
            shown = d.parts.iter().filter(|p| matches!(p.geom, Geom::Path { .. })).count();
        }
        shown
    };
    assert_eq!(paths(&mut r, p(1200.0, 700.0)), 2, "outline and hole");
    r.pick(p(1200.0, 700.0));
    assert_eq!(paths(&mut r, p(900.0, 700.0)), 2);
    assert_eq!(paths(&mut r, p(-100.0, 700.0)), 5, "both, their images and the line");
}

/// A construction line is there to turn about: it needs no line drawn over it.
#[test]
fn a_construction_line_is_an_axis_for_the_hand_and_the_call() {
    let with_line = || {
        let mut r = rig();
        let body = Body::Construction(Construction::through(p(-50.0, 100.0), p(-50.0, 900.0), true).unwrap());
        let pen = r.pad.style().pen;
        commit(&mut r, vec![Edit::Add { sheet: sid("frame"), id: iid("guide"), pen, layer: None, body }]);
        r.cmd(r#"{"do":"select","sheet":"frame"}"#);
        r
    };
    let mut r = with_line();
    r.cmd(r#"{"do":"pick","tool":"revolve"}"#);
    r.pick(p(1200.0, 700.0));
    r.pick(p(-50.0, 1700.0));
    assert_eq!(parts(&r).len(), 1, "{}", notice(&r));
    let How::Turn(turn) = &parts(&r)[0].how else { panic!("a turned part") };
    assert_eq!(turn.about.item, iid("guide"));
    let mut typed = with_line();
    call(&mut typed, r#"{"outline":"outline","axis":{"item":"guide"}}"#).unwrap();
    assert_eq!(parts(&typed)[0].how, about("guide", 0, WHOLE_TURN));
}
