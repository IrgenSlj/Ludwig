use crate::rig::{Rig, on, path, typed};
use ludwig_book::json;
use ludwig_drafting::ENTRIES;
use ludwig_drafting::refs::{Ref, TOL};
use ludwig_plane::curve::Curve;
use ludwig_plane::snap::On;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::gesture::Phase;
use ludwig_sketchbook::pad::{Check, Command};
use ludwig_sketchbook::tool::catalogue::Catalogue;

const START: &str = r#"{"on":"end","curve":{"item":"wall"},"t":1}"#;
const END: &str = r#"{"on":"end","curve":{"item":"arc"},"t":1}"#;
const CENTER: &str = r#"{"on":"centre","curve":{"item":"arc"}}"#;

#[test]
fn pointer_arcs_match_typed_geometry_after_reopen() {
    for mode in 0..4 {
        let mut hand = Rig::new(Catalogue::with(&ENTRIES));
        hand.cmd(r#"{"do":"pick","tool":"arc"}"#);
        for _ in 0..mode {
            hand.cmd(r#"{"do":"cycle"}"#);
        }
        let curves = hand.curves();
        let start = curves.resolve(&Ref::On(On::End { curve: on("wall", 0), t: 1.0 }), TOL).unwrap();
        let end = curves.resolve(&Ref::On(On::End { curve: on("arc", 0), t: 1.0 }), TOL).unwrap();
        let center = curves.resolve(&typed()[2], TOL).unwrap();
        let (points, args) = match mode {
            0 => ([start, center, end], format!(r#"{{"through":[{START},{CENTER},{END}]}}"#)),
            1 | 2 => (
                [start, center, end],
                format!(r#"{{"start":{START},"center":{CENTER},"end":{END},"ccw":{}}}"#, mode == 1),
            ),
            _ => {
                let (a, b, bow) = (hand.at(-160.0, -180.0), hand.at(-80.0, -180.0), hand.at(-120.0, -100.0));
                (
                    [a, b, bow],
                    format!(
                        r#"{{"start":{},"end":{},"radius":{},"side":"left"}}"#,
                        json::to_string(&a),
                        json::to_string(&b),
                        a.distance(b) * 0.5
                    ),
                )
            }
        };
        let tap = |hand: &mut Rig, p: Point2| {
            let at = hand.pad.viewport().to_screen(p);
            hand.ev(Phase::Down, at);
            hand.ev(Phase::Up, at);
            hand.t += 700.0;
            hand.pad.tick(hand.t);
        };
        tap(&mut hand, points[0]);
        tap(&mut hand, points[1]);
        hand.ev(Phase::Move, hand.pad.viewport().to_screen(points[2]));
        assert!(hand.take_draft().is_some_and(|p| !p.is_empty()));
        assert!(hand.drawn().is_empty());
        tap(&mut hand, points[2]);
        let drawn = hand.drawn();
        assert_eq!(drawn.len(), 1);
        let drawn = path(&drawn[0]);
        let [Curve::Arc(arc)] = drawn.curves() else { panic!("one analytic arc") };

        let mut typed = Rig::new(Catalogue::with(&ENTRIES));
        let proposal = typed
            .pad
            .call("arc", &json::parse(&args).unwrap(), vec![Check::Length { item: 0, length: arc.length() }])
            .unwrap();
        assert!(proposal.ok());
        let (base, id) = (proposal.base, proposal.id.clone());
        typed.pad.commit_proposal(base, &id).unwrap();
        assert_eq!(path(&typed.drawn()[0]), drawn);
        assert!(drawn.circle().is_none());

        typed.pad.command(Command::Load { book: hand.pad.book().to_json() }).unwrap();
        assert_eq!(path(&typed.drawn()[0]), drawn);
        hand.cmd(r#"{"do":"undo"}"#);
        assert!(hand.drawn().is_empty());
        hand.cmd(r#"{"do":"redo"}"#);
        assert_eq!(path(&hand.drawn()[0]), drawn);
    }
}

#[test]
fn invalid_arcs_are_refused_without_edits() {
    let mut rig = Rig::new(Catalogue::with(&ENTRIES));
    let before = rig.pad.book().to_json();
    for args in [
        r#"{"through":[[0,0],[1,1],[2,2]]}"#,
        r#"{"through":[[0,0],[1,1]]}"#,
        r#"{"start":[0,0],"end":[2,0],"radius":0.9,"side":"left"}"#,
        r#"{"start":[0,0],"end":[2,0],"radius":1,"side":"up"}"#,
        r#"{"start":[0,0],"end":[2,0],"center":[0,1],"ccw":false}"#,
        r#"{"start":[0,0],"end":[2,0],"center":[1,1],"ccw":false,"radius":3}"#,
    ] {
        assert!(rig.pad.call("arc", &json::parse(args).unwrap(), vec![]).is_err());
        assert_eq!(rig.pad.book().to_json(), before);
    }
}
