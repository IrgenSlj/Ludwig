//! Move edge (L3): the hand's two picks and the call make one path, one undo takes it back, and what is kept on the
//! edges follows.

use crate::rig::line::typed;
use crate::rig::p;
use crate::rig::{Rig, path};
use ludwig_book::json;
use ludwig_book::model::{Body, Dimension, ItemId};
use ludwig_book::paint::Geom;
use ludwig_drafting::ENTRIES;
use ludwig_plane::curve::Curve;
use ludwig_plane::path::Path;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::gesture::Phase;
use ludwig_sketchbook::tool::catalogue::Catalogue;

/// The rig with an opening from (-190, -80) to (-60, -20), drawn counter-clockwise: its jambs are the spans 1 and 3.
fn opening() -> (Rig, ItemId) {
    let mut r = Rig::new(Catalogue::with(&ENTRIES));
    let id = run(&mut r, "rectangle", r#"{"corners":[[-190,-80],[-60,-20]]}"#).unwrap();
    (r, id)
}

/// Calls a row and commits it: the first item made, or the one changed.
fn run(rig: &mut Rig, op: &str, data: &str) -> Result<ItemId, String> {
    let proposal = rig.pad.call(op, &json::parse(data).unwrap(), vec![]).map_err(|e| e.to_string())?;
    let made = proposal.made().next().map(|(id, ..)| id.clone());
    let item = made.unwrap_or_else(|| proposal.changed[0].id.clone());
    let (base, id) = (proposal.base, proposal.id.clone());
    rig.pad.commit_proposal(base, &id).unwrap();
    Ok(item)
}

fn edges(id: &ItemId, spans: &[usize], by: f64) -> String {
    let names: Vec<String> = spans.iter().map(|n| format!(r#"{{"item":"{}","span":{n}}}"#, id.0)).collect();
    format!(r#"{{"edges":[{}],"by":{by}}}"#, names.join(","))
}

fn geometry(rig: &Rig, id: &ItemId) -> Path {
    path(rig.sheet().item(id).unwrap()).clone()
}

fn width(rig: &Rig, id: &ItemId) -> (f64, f64) {
    let path = geometry(rig, id);
    let xs: Vec<f64> = path.spans().map(|s| s.to().x).collect();
    (xs.iter().copied().fold(f64::INFINITY, f64::min), xs.iter().copied().fold(f64::NEG_INFINITY, f64::max))
}

fn pointed(rig: &mut Rig, at: Point2) {
    let at = rig.pad.viewport().to_screen(at);
    rig.ev(Phase::Move, at);
}

#[test]
fn an_opening_widens_about_its_centre_by_hand_and_by_call_in_one_undo() {
    let ((mut typed, id), (mut hand, same)) = (opening(), opening());
    assert_eq!(id, same);
    let was = geometry(&typed, &id);
    let measure = format!(
        r#"{{"a":{{"on":"end","curve":{{"item":"{0}"}},"t":0}},"b":{{"on":"end","curve":{{"item":"{0}"}},"t":1}},"line":[-125,-100],"text":"11"}}"#,
        id.0
    );
    for r in [&mut typed, &mut hand] {
        run(r, "dimension", &measure).unwrap();
    }
    assert_eq!(run(&mut typed, "move_edge", &edges(&id, &[1, 3], 10.0)).unwrap(), id);
    assert_eq!(width(&typed, &id), (-200.0, -50.0));

    hand.cmd(r#"{"do":"pick","tool":"move_edge"}"#);
    hand.cmd(r#"{"do":"cycle"}"#);
    hand.pick(p(-60.0, -45.0));
    assert_eq!(geometry(&hand, &id), was, "the first pick only chooses the edge");
    hand.cmd(r#"{"do":"text","text":"10"}"#);
    pointed(&mut hand, p(-30.0, -45.0));
    let draft = hand.pad.take_scene().draft.unwrap();
    let Geom::Path { path: preview, .. } = &draft.parts[0].geom else { panic!("a path in the preview") };
    assert_eq!(preview, &geometry(&typed, &id));
    assert_eq!(draft.hidden.len(), 1, "the path as it was is out of sight");
    hand.pick(p(-30.0, -45.0));
    assert_eq!(geometry(&hand, &id), geometry(&typed, &id), "the same bits by hand and by call");

    let spread = |r: &Rig| {
        let of = |i: &ludwig_book::model::Item| if let Body::Dimension(d) = &i.body { Some(d.clone()) } else { None };
        let d: Dimension = r.sheet().items.iter().filter(|i| !i.meta.deleted).find_map(of).unwrap();
        (d.a.x, d.b.x, d.unresolved)
    };
    assert_eq!(
        (spread(&hand), spread(&typed)),
        ((-200.0, -50.0, false), (-200.0, -50.0, false)),
        "it follows both jambs"
    );
    hand.cmd(r#"{"do":"undo"}"#);
    assert_eq!((geometry(&hand, &id), spread(&hand)), (was, (-190.0, -60.0, false)), "one undo takes back all of it");
}

/// A distance typed for the edge in hand and Enter move it outward, and with a minus sign inward (V440, V444).
#[test]
fn a_typed_distance_goes_outward_and_with_a_minus_inward() {
    let ((mut hand, id), (mut called, _)) = (opening(), opening());
    let was = geometry(&hand, &id);
    for (at, by, wide) in
        [(-60.0, 10.0, (-190.0, -50.0)), (-50.0, -25.0, (-190.0, -75.0)), (-190.0, 10.0, (-200.0, -75.0))]
    {
        let span = if at == -190.0 { 3 } else { 1 };
        run(&mut called, "move_edge", &edges(&id, &[span], by)).unwrap();
        hand.cmd(r#"{"do":"pick","tool":"move_edge"}"#);
        hand.pick(p(at, -45.0));
        typed(&mut hand, &by.to_string());
        assert_eq!(width(&hand, &id), wide, "{by}: {:?}", hand.pad.chrome().notice);
        assert_eq!(geometry(&hand, &id), geometry(&called, &id), "the same bits by hand and by call");
    }
    for _ in 0..3 {
        hand.cmd(r#"{"do":"undo"}"#);
    }
    assert_eq!(geometry(&hand, &id), was);
}

/// Typed before there is an edge, the distance waits for one: Enter then takes it outward, and a click still says the side.
#[test]
fn a_distance_typed_first_waits_for_the_edge() {
    for (enter, wide) in [(true, -50.0), (false, -70.0)] {
        let (mut r, id) = opening();
        r.cmd(r#"{"do":"pick","tool":"move_edge"}"#);
        typed(&mut r, "10");
        r.pick(p(-60.0, -45.0));
        assert_eq!(width(&r, &id), (-190.0, -60.0), "it waits");
        if enter {
            typed(&mut r, "")
        } else {
            r.pick(p(-100.0, -45.0))
        }
        assert_eq!(width(&r, &id), (-190.0, wide), "{:?}", r.pad.chrome().notice);
    }
}

#[test]
fn an_edge_follows_the_pointer_and_lands_on_what_it_points_at() {
    let (mut r, id) = opening();
    let beam = geometry(&r, &ItemId("beam".into())).start().x;
    r.cmd(r#"{"do":"pick","tool":"move_edge"}"#);
    r.pick(p(-60.0, -45.0));
    r.pick(p(beam + 1.0, -30.0));
    let (left, right) = width(&r, &id);
    assert!(left == -190.0 && (right - beam).abs() < 1e-12, "the jamb stands on the beam, not beside it: {right}");
    r.cmd(r#"{"do":"undo"}"#);
    // Escape lets the edge go; the next pick chooses again.
    r.cmd(r#"{"do":"pick","tool":"move_edge"}"#);
    r.pick(p(-60.0, -45.0));
    r.cmd(r#"{"do":"cancel"}"#);
    assert_eq!(width(&r, &id), (-190.0, -60.0));
}

#[test]
fn out_is_out_whichever_way_the_path_was_drawn() {
    let mut r = Rig::new(Catalogue::with(&ENTRIES));
    for refs in ["[[0,-60],[40,-60],[40,-20],[0,-20]]", "[[0,-20],[40,-20],[40,-60],[0,-60]]"] {
        let id = run(&mut r, "polyline", &format!(r#"{{"refs":{refs},"closed":true}}"#)).unwrap();
        run(&mut r, "move_edge", &edges(&id, &[1, 3], 5.0)).unwrap();
        assert_eq!(width(&r, &id), (-5.0, 45.0), "{refs}");
        run(&mut r, "move_edge", &edges(&id, &[1], -5.0)).unwrap();
        assert_eq!(width(&r, &id), (-5.0, 40.0), "{refs}");
    }
}

#[test]
fn a_refusal_names_the_edge_and_leaves_the_sheet() {
    let (mut r, id) = opening();
    let bent = run(&mut r, "polyline", r#"{"refs":[[0,0],[10,0],[30,0],[30,-20]],"closed":true}"#).unwrap();
    let before = r.pad.book().to_json();
    let cases = [
        (edges(&id, &[1], -130.0), "edge 0: would fold over"),
        (edges(&id, &[1, 3], -70.0), "edge 0: would fold over"),
        (edges(&bent, &[0], 3.0), "edge 1: runs on in line"),
        (edges(&ItemId("arc".into()), &[0], 3000.0), "edge 0: would fold over"),
        (edges(&id, &[7], 3.0), "picked span is missing"),
        (edges(&id, &[1], 0.0), "above or below zero"),
        (r#"{"edges":[],"by":3}"#.into(), "at least one edge"),
        (
            format!(r#"{{"edges":[{{"item":"{}","span":1}},{{"item":"{}","span":0}}],"by":3}}"#, id.0, bent.0),
            "runs on in line",
        ),
    ];
    for (args, why) in cases {
        let got = run(&mut r, "move_edge", &args).unwrap_err();
        assert!(got.contains(why), "{args}: {got}");
    }
    assert_eq!(r.pad.book().to_json(), before);
}

/// The radius of the circle or arc a path is.
fn radius(rig: &Rig, id: &ItemId) -> f64 {
    let path = geometry(rig, id);
    let Some(Curve::Arc(arc)) = path.curves().first() else { panic!("{path:?}") };
    arc.radius()
}

#[test]
fn a_circle_and_an_arc_go_about_their_centres_by_hand_and_by_call() {
    for (row, args, on, out) in [
        ("circle", r#"{"center":[-120,-60],"radius":20}"#, p(-100.0, -60.0), 5.0),
        ("arc", r#"{"start":[-100,-60],"center":[-120,-60],"end":[-120,-40],"ccw":true}"#, p(-100.0, -60.0), -5.0),
        ("arc", r#"{"start":[-120,-40],"center":[-120,-60],"end":[-100,-60],"ccw":false}"#, p(-100.0, -60.0), 5.0),
    ] {
        let mut r = Rig::new(Catalogue::with(&ENTRIES));
        let id = run(&mut r, row, args).unwrap();
        run(&mut r, "move_edge", &edges(&id, &[0], out)).unwrap();
        assert_eq!(radius(&r, &id), 25.0, "{row}: {}", path(r.sheet().item(&id).unwrap()).closed());
        r.cmd(r#"{"do":"undo"}"#);
        r.cmd(r#"{"do":"pick","tool":"move_edge"}"#);
        r.cmd(r#"{"do":"text","text":"5"}"#);
        r.pick(on);
        r.pick(p(-60.0, -60.0));
        assert_eq!(radius(&r, &id), 25.0, "{row} by hand");
        assert_eq!(geometry(&r, &id).circle().is_some(), row == "circle", "a circle stays one");
    }
}
