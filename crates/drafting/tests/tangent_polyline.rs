mod rig;

use ludwig_drafting::ENTRIES;
use ludwig_plane::curve::Curve;
use ludwig_sketchbook::json;
use ludwig_sketchbook::model::Body;
use ludwig_sketchbook::pad::Command;
use ludwig_sketchbook::tool::catalogue::Catalogue;
use rig::{Rig, path};

#[test]
fn a_hand_drawn_line_arc_arc_chain_matches_the_typed_chain() {
    let mut rig = Rig::new(Catalogue::with(&ENTRIES));
    let mut points = [(-190.0, -240.0), (-150.0, -240.0), (-110.0, -200.0), (-200.0, 0.0)].map(|(x, y)| rig.at(x, y));
    let before = rig.pad.book().to_json();
    let endpoint = r#"{"on":"end","curve":{"item":"wall"},"t":0}"#;
    let reference = json::from_str(endpoint).unwrap();
    points[3] = rig.curves().resolve(&reference, ludwig_drafting::refs::TOL).unwrap();
    let [a, b, c] = [points[0], points[1], points[2]].map(|p| json::to_string(&p));
    let args = json::parse(&format!(r#"{{"refs":[{a},{b},{c},{endpoint}],"tangent_ends":[2,3]}}"#)).unwrap();
    let proposal = rig.pad.call("polyline", &args, vec![]).unwrap();
    let Body::Path(expected) = proposal.made().next().unwrap().1 else { panic!("exact polyline") };
    let expected = expected.path.clone();
    rig.cmd(r#"{"do":"pick","tool":"polyline"}"#);
    rig.drag(points[0], points[0]);
    rig.drag(points[1], points[1]);
    rig.cmd(r#"{"do":"cycle"}"#);
    rig.drag(points[2], points[2]);
    rig.drag(points[3], points[3]);
    assert!(rig.take_draft().is_some_and(|p| !p.is_empty()));
    assert_eq!(rig.pad.book().to_json(), before);
    rig.cmd(r#"{"do":"finish"}"#);
    let drawn = rig.drawn();
    assert_eq!(drawn.len(), 1);
    let actual = path(&drawn[0]);
    assert_eq!(*actual, expected);
    assert!(matches!(actual.curves(), [Curve::Seg(_), Curve::Arc(_), Curve::Arc(_)]));
    for pair in actual.curves().windows(2) {
        assert_eq!(pair[0].at(1.0), pair[1].at(0.0));
        assert!(pair[0].tangent(1.0).dot(pair[1].tangent(0.0)) > 1.0 - 1e-14);
    }
    let saved = rig.pad.book().to_json();
    rig.cmd(r#"{"do":"undo"}"#);
    assert!(rig.drawn().is_empty());
    rig.pad.command(Command::Load { book: saved }).unwrap();
    assert_eq!(*path(&rig.drawn()[0]), expected);
}

#[test]
fn a_tangent_closing_span_and_invalid_choices_are_handled_by_the_same_batch() {
    let mut rig = Rig::new(Catalogue::with(&ENTRIES));
    let before = rig.pad.book().to_json();
    let args = json::parse(r#"{"refs":[[0,0],[10,0],[10,10]],"closed":true,"tangent_ends":[3]}"#).unwrap();
    let proposal = rig.pad.call("polyline", &args, vec![]).unwrap();
    let Body::Path(body) = proposal.made().next().unwrap().1 else { panic!("exact polyline") };
    assert!(body.path.closed());
    assert!(matches!(body.path.curves(), [Curve::Seg(_), Curve::Seg(_), Curve::Arc(_)]));
    for args in [
        r#"{"refs":[[0,0],[2,0],[2,2]],"tangent_ends":[1]}"#,
        r#"{"refs":[[0,0],[2,0],[2,2]],"tangent_ends":[2,2]}"#,
        r#"{"refs":[[0,0],[2,0],[2,2]],"tangent_ends":[3]}"#,
        r#"{"refs":[[0,0],[2,0],[4,0]],"tangent_ends":[2]}"#,
    ] {
        assert!(rig.pad.call("polyline", &json::parse(args).unwrap(), vec![]).is_err());
    }
    assert_eq!(rig.pad.book().to_json(), before);
}
