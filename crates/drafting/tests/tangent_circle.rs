mod rig;

use core::f64::consts::TAU;
use ludwig_drafting::ENTRIES;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::gesture::Phase;
use ludwig_sketchbook::json::{self, Value};
use ludwig_sketchbook::pad::{Check, Command};
use ludwig_sketchbook::tool::catalogue::Catalogue;
use rig::{Rig, path};

fn rig() -> Rig {
    Rig::new(Catalogue::with(&ENTRIES))
}

fn args(witnesses: [(&str, Point2); 2], radius: f64) -> Value {
    let [(a, pa), (b, pb)] = witnesses;
    json::parse(&format!(
        r#"{{"tangent":[{{"curve":{{"item":"{a}"}},"near":{}}},{{"curve":{{"item":"{b}"}},"near":{}}}],"radius":{}}}"#,
        json::to_string(&pa),
        json::to_string(&pb),
        json::to_string(&radius),
    ))
    .unwrap()
}

#[test]
fn a_checked_tangent_circle_honors_both_sides_and_reopens() {
    for (x, y) in [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
        let mut rig = rig();
        let radius = rig.at(30.0, 0.0).distance(rig.at(0.0, 0.0));
        let picks = [("wall", rig.at(-50.0 + 30.0 * x, 2.0 * y)), ("beam", rig.at(-50.0 + 2.0 * x, 30.0 * y))];
        let before = rig.pad.book().to_json();
        let proposal =
            rig.pad.call("circle", &args(picks, radius), vec![Check { item: 0, length: TAU * radius }]).unwrap();
        assert!(proposal.ok());
        let (base, id) = (proposal.base, proposal.id.clone());
        assert_eq!(rig.pad.book().to_json(), before);
        rig.pad.commit_proposal(base, &id).unwrap();
        let circle = path(&rig.drawn()[0]).circle().unwrap();
        assert!(circle.center().distance(rig.at(-50.0 + 30.0 * x, 30.0 * y)) < 1e-10);
        assert_eq!(circle.radius(), radius);
        let saved = rig.pad.book().to_json();
        rig.cmd(r#"{"do":"undo"}"#);
        assert!(rig.drawn().is_empty());
        rig.pad.command(Command::Load { book: saved }).unwrap();
        assert_eq!(path(&rig.drawn()[0]).circle(), Some(circle));
    }
}

#[test]
fn finite_edges_reject_contacts_on_the_carriers_extensions() {
    let mut rig = rig();
    let before = rig.pad.book().to_json();
    let resolution = rig.at(1.0, 0.0).distance(rig.at(0.0, 0.0));
    let a = args([("wall", rig.at(68.0, 2.0)), ("beam", rig.at(-48.0, 120.0))], 175.0 * resolution);
    let b = args([("wall", rig.at(45.0, 2.0)), ("arc", rig.at(113.0, 0.0))], 20.0 * resolution);
    for request in [a, b] {
        let err = rig.pad.call("circle", &request, vec![]).unwrap_err();
        assert!(err.to_string().contains("no tangent circle"), "{err:?}");
        assert_eq!(rig.pad.book().to_json(), before);
    }
}

#[test]
fn the_contact_can_be_shared_by_a_segment_and_an_arc_endpoint() {
    let mut rig = rig();
    let radius = rig.at(20.0, 0.0).distance(rig.at(0.0, 0.0));
    let request = args([("wall", rig.at(97.0, -2.0)), ("arc", rig.at(102.0, -2.0))], radius);
    let p = rig.pad.call("circle", &request, vec![]).unwrap();
    let (base, id) = (p.base, p.id.clone());
    rig.pad.commit_proposal(base, &id).unwrap();
    let circle = path(&rig.drawn()[0]).circle().unwrap();
    assert!(circle.center().distance(rig.at(100.0, -20.0)) < 1e-10);
}

#[test]
fn equidistant_contacts_require_a_more_specific_pick() {
    let mut rig = rig();
    let center = rig.at(0.0, 60.0);
    let unit = rig.at(1.0, 0.0).distance(rig.at(0.0, 0.0));
    let source = json::parse(&format!(
        r#"{{"center":{},"radius":{}}}"#,
        json::to_string(&center),
        json::to_string(&(30.0 * unit)),
    ))
    .unwrap();
    let p = rig.pad.call("circle", &source, vec![]).unwrap();
    let (base, id) = (p.base, p.id.clone());
    rig.pad.commit_proposal(base, &id).unwrap();
    let name = rig.drawn()[0].meta.id.clone();
    let before = rig.pad.book().to_json();
    let picks = [("wall", rig.at(0.0, 2.0)), (name.as_str(), rig.at(0.0, 28.0))];
    let error = rig.pad.call("circle", &args(picks, 20.0 * unit), vec![]).unwrap_err();
    assert!(error.to_string().contains("ambiguous"), "{error:?}");
    assert_eq!(rig.pad.book().to_json(), before);
    let picks = [("wall", rig.at(30.0, 2.0)), (name.as_str(), rig.at(18.0, 35.0))];
    let p = rig.pad.call("circle", &args(picks, 20.0 * unit), vec![]).unwrap();
    let (base, id) = (p.base, p.id.clone());
    rig.pad.commit_proposal(base, &id).unwrap();
    assert!(rig.drawn().iter().any(|i| path(i).circle().unwrap().center().distance(rig.at(30.0, 20.0)) < 1e-10));
}

#[test]
fn numeric_pointer_radius_previews_and_commits_the_typed_circle() {
    let mut hand = rig();
    let radius = hand.at(27.5, 0.0).distance(hand.at(0.0, 0.0));
    hand.cmd(r#"{"do":"pick","tool":"circle"}"#);
    for _ in 0..3 {
        hand.cmd(r#"{"do":"cycle"}"#);
    }
    let a = hand.at(-20.0, 1.0);
    let b = hand.at(-48.0, 30.0);
    hand.pick(a);
    hand.pick(b);
    let place = hand.at(-10.0, 55.0);
    hand.cmd(r#"{"do":"text","text":"0"}"#);
    hand.pick(place);
    assert!(hand.drawn().is_empty(), "invalid numeric input must block placement");
    hand.cmd(&format!(r#"{{"do":"text","text":"{}"}}"#, json::to_string(&radius)));
    hand.ev(Phase::Move, hand.pad.viewport().to_screen(place));
    assert!(hand.take_draft().is_some_and(|p| p.len() > 2), "circle preview with two contact marks");
    hand.pick(place);
    let drawn = hand.drawn();
    assert_eq!(drawn.len(), 1);

    let mut typed = rig();
    let p = typed.pad.call("circle", &args([("wall", a), ("beam", b)], radius), vec![]).unwrap();
    let (base, id) = (p.base, p.id.clone());
    typed.pad.commit_proposal(base, &id).unwrap();
    assert_eq!(path(&drawn[0]), path(&typed.drawn()[0]));
    hand.cmd(r#"{"do":"undo"}"#);
    assert!(hand.drawn().is_empty());
}
