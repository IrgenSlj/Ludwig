//! Line and polyline called with their references as JSON (docs/PLANE.md 3.2b, D5): a proposal, then its commit,
//! makes what the hand's picks make, to the bit, ids and pens included.

mod rig;

use ludwig_drafting::ENTRIES;
use ludwig_drafting::refs::{Ref, TOL};
use ludwig_plane::guide::Guide;
use ludwig_plane::snap::On;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::json::{self, Value};
use ludwig_sketchbook::model::{Body, Item};
use ludwig_sketchbook::pad::{Check, PadError};
use ludwig_sketchbook::tool::catalogue::Catalogue;
use rig::{Rig, bits, on, path, typed};

fn rig() -> Rig {
    Rig::new(Catalogue::with(&ENTRIES))
}

/// [`rig::typed`] as a program writes it.
const TYPED: &str = r#"{"on":"end","curve":{"item":"wall"},"t":0},
    {"on":"intersection","a":{"item":"wall"},"b":{"item":"beam","span":0},"t1":0.5,"t2":0.5},
    {"on":"centre","curve":{"item":"arc"}},
    {"on":"end","curve":{"item":"beam"},"t":1}"#;

fn args(text: &str) -> Value {
    json::parse(text).unwrap()
}

/// Calls a row and commits its proposal.
fn call(r: &mut Rig, id: &str, text: &str, checks: Vec<Check>) -> bool {
    let p = r.pad.call(id, &args(text), checks).unwrap();
    let (base, ok) = (p.base, p.ok());
    r.pad.commit_proposal(base).unwrap();
    ok
}

fn same(hand: &[Item], called: &[Item]) {
    assert_eq!(hand.len(), called.len());
    for (h, c) in hand.iter().zip(called) {
        assert_eq!(h.meta.id, c.meta.id);
        assert_eq!(h.pen(), c.pen());
        assert_eq!(bits(path(h)), bits(path(c)), "{}", h.meta.id);
        let scale = |i: &Item| match &i.body {
            Body::Path(p) => p.scale.to_bits(),
            _ => unreachable!(),
        };
        assert_eq!(scale(h), scale(c));
    }
}

#[test]
fn a_line_called_is_the_hand_to_the_bit() {
    let mut hand = rig();
    let points = ludwig_drafting::refs::points(&hand.curves(), &typed(), TOL).unwrap();
    hand.cmd(r#"{"do":"pick","tool":"line"}"#);
    for &p in points.iter().chain([&points[0]]) {
        hand.pick(p);
    }
    let first = hand.drawn()[0].meta.id.clone();
    let mut called = rig();
    let close = format!(r#",{{"on":"end","curve":{{"item":"{first}"}},"t":0}}"#);
    let wall = points[0].distance(points[1]);
    let checks = vec![Check { item: 0, length: wall }, Check { item: 3, length: points[3].distance(points[0]) }];
    assert!(call(&mut called, "line", &format!(r#"{{"refs":[{TYPED}{close}]}}"#), checks));
    same(&hand.drawn(), &called.drawn());
}

#[test]
fn a_polyline_called_is_the_hand_to_the_bit() {
    let mut hand = rig();
    let points = ludwig_drafting::refs::points(&hand.curves(), &typed(), TOL).unwrap();
    hand.cmd(r#"{"do":"pick","tool":"polyline"}"#);
    for &p in points.iter().chain([&points[0]]) {
        hand.pick(p);
    }
    let mut called = rig();
    call(&mut called, "polyline", &format!(r#"{{"refs":[{TYPED}],"closed":true}}"#), Vec::new());
    same(&hand.drawn(), &called.drawn());
    assert!(path(&called.drawn()[0]).closed());
}

#[test]
fn every_construction_reads_as_the_snap_names_it() {
    let g = |x, deg| Guide { through: Point2::new(x, 2.0), deg };
    let cases = [
        (r#"[1.5,-2]"#, Ref::At(Point2::new(1.5, -2.0))),
        (r#"{"on":"middle","curve":{"item":"wall","span":2}}"#, Ref::On(On::Middle { curve: on("wall", 2) })),
        (
            r#"{"on":"quadrant","curve":{"item":"arc"},"quarter":3}"#,
            Ref::On(On::Quadrant { curve: on("arc", 0), quarter: 3 }),
        ),
        (
            r#"{"on":"perpendicular","curve":{"item":"wall"},"from":[1,2],"t":0.25}"#,
            Ref::On(On::Perpendicular { curve: on("wall", 0), from: Point2::new(1.0, 2.0), t: 0.25 }),
        ),
        (
            r#"{"on":"tangent","curve":{"item":"arc"},"from":[1,2],"t":0.75}"#,
            Ref::On(On::Tangent { curve: on("arc", 0), from: Point2::new(1.0, 2.0), t: 0.75 }),
        ),
        (r#"{"on":"nearest","curve":{"item":"beam"},"t":0.5}"#, Ref::On(On::Nearest { curve: on("beam", 0), t: 0.5 })),
        (
            r#"{"on":"guides","a":{"through":[0,2],"deg":0},"b":{"through":[5,2],"deg":90}}"#,
            Ref::On(On::Guides { a: g(0.0, 0), b: g(5.0, 90) }),
        ),
        (
            r#"{"on":"guide_curve","guide":{"through":[0,2],"deg":45},"curve":{"item":"arc"},"t":0.5}"#,
            Ref::On(On::GuideCurve { guide: g(0.0, 45), curve: on("arc", 0), t: 0.5 }),
        ),
        (
            r#"{"on":"along","guide":{"through":[3,2],"deg":15},"d":12.5}"#,
            Ref::On(On::Along { guide: g(3.0, 15), d: 12.5 }),
        ),
    ];
    for (text, want) in cases {
        assert_eq!(json::from_str::<Ref>(text).unwrap(), want, "{text}");
    }
    let typed: Vec<Ref> = json::from_str(&format!("[{TYPED}]")).unwrap();
    assert_eq!(typed, rig::typed());
    for (text, why) in [
        (r#"{"on":"apex","curve":{"item":"arc"}}"#, "no construction `apex`"),
        (r#"{"on":"quadrant","curve":{"item":"arc"},"quarter":4}"#, "a quarter is 0 to 3"),
        (r#"{"on":"end","curve":{"item":"wall"}}"#, "`t`"),
        (r#"{"on":"along","guide":{"through":[3,2]},"d":1}"#, "guide"),
    ] {
        let e = json::from_str::<Ref>(text).unwrap_err().to_string();
        assert!(e.contains(why), "{text}: {e}");
    }
}

#[test]
fn a_call_that_makes_nothing_says_why() {
    let mut r = rig();
    let refused = |r: &mut Rig, id: &str, text: &str| match r.pad.call(id, &args(text), Vec::new()) {
        Err(PadError::Call(why)) => why,
        other => panic!("{text}: {other:?}"),
    };
    let gone = r#"{"refs":[[0,0],{"on":"middle","curve":{"item":"door"}}]}"#;
    assert_eq!(refused(&mut r, "line", gone), "reference 1 does not resolve on the sheet's curves");
    let twice = r#"{"refs":[[1,1],[2,2],[2,2]]}"#;
    assert_eq!(refused(&mut r, "line", twice), "segment 1 is refused: its ends are the same point");
    let two = r#"{"refs":[[1,1],[2,2]],"closed":true}"#;
    assert_eq!(refused(&mut r, "polyline", two), "too few points");
    assert!(refused(&mut r, "line", r#"{"refs":[[1,1],{"on":"end"}]}"#).contains("refs"));
    assert!(refused(&mut r, "polyline", r#"{"points":[]}"#).contains("refs"));
    assert!(r.drawn().is_empty() && r.pad.proposal().is_none());
}
