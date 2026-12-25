use crate::rig::{Rig, path};
use ludwig_book::json;
use ludwig_book::paint::Geom;
use ludwig_drafting::ENTRIES;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::gesture::Phase;
use ludwig_sketchbook::pad::{Check, Command};
use ludwig_sketchbook::tool::catalogue::Catalogue;

fn tap(rig: &mut Rig, p: Point2) {
    let at = rig.pad.viewport().to_screen(p);
    rig.ev(Phase::Down, at);
    rig.ev(Phase::Up, at);
    rig.t += 700.0;
    rig.pad.tick(rig.t);
}

#[test]
fn pointer_and_typed_shapes_agree_with_preview_and_reopen() {
    for (tool, alternate, points, count) in [
        ("rectangle", false, vec![(-160., -180.), (-80., -100.)], 4),
        ("rectangle", true, vec![(-160., -180.), (-100., -160.), (-160., -100.)], 4),
        ("polygon", false, vec![(-160., -180.), (-80., -100.)], 9),
        ("polygon", true, vec![(-160., -180.), (-80., -100.)], 9),
    ] {
        let mut hand = Rig::new(Catalogue::with(&ENTRIES));
        hand.cmd(&format!(r#"{{"do":"pick","tool":"{tool}"}}"#));
        if alternate {
            hand.cmd(r#"{"do":"cycle"}"#);
        }
        if tool == "polygon" {
            hand.cmd(r#"{"do":"text","text":"9"}"#);
        }
        let points: Vec<_> = points.into_iter().map(|(x, y)| hand.at(x, y)).collect();
        let (witness, prior) = points.split_last().unwrap();
        for p in prior {
            tap(&mut hand, *p);
        }
        hand.ev(Phase::Move, hand.pad.viewport().to_screen(*witness));
        let preview = hand.take_draft().unwrap();
        assert!(hand.drawn().is_empty());

        tap(&mut hand, *witness);
        let drawn = hand.drawn();
        let drawn = path(&drawn[0]);
        assert!(drawn.closed());
        assert_eq!(drawn.curves().len(), count);
        assert!(preview.iter().any(|part| matches!(&part.geom, Geom::Path { path, .. } if path == drawn)));

        let refs = json::to_string(&points);
        let args = match (tool, alternate) {
            ("rectangle", false) => format!(r#"{{"corners":{refs}}}"#),
            ("rectangle", true) => format!(r#"{{"side_height":{refs}}}"#),
            ("polygon", false) => format!(r#"{{"sides":{count},"vertex":{refs}}}"#),
            _ => format!(r#"{{"sides":{count},"side_midpoint":{refs}}}"#),
        };
        let mut typed = Rig::new(Catalogue::with(&ENTRIES));
        let length = drawn.curves().iter().map(|c| c.length()).sum();
        let proposal =
            typed.pad.call(tool, &json::parse(&args).unwrap(), vec![Check::Length { item: 0, length }]).unwrap();
        assert!(proposal.ok());
        let (base, id) = (proposal.base, proposal.id.clone());
        typed.pad.commit_proposal(base, &id).unwrap();
        assert_eq!(path(&typed.drawn()[0]), drawn);

        typed.pad.command(Command::Load { book: hand.pad.book().to_json() }).unwrap();
        assert_eq!(path(&typed.drawn()[0]), drawn);
        hand.cmd(r#"{"do":"undo"}"#);
        assert!(hand.drawn().is_empty());
        hand.cmd(r#"{"do":"redo"}"#);
        assert_eq!(path(&hand.drawn()[0]), drawn);
    }
}

#[test]
fn invalid_arguments_and_incomplete_side_count_preserve_the_book() {
    let mut rig = Rig::new(Catalogue::with(&ENTRIES));
    let before = rig.pad.book().to_json();
    for (id, args) in [
        ("rectangle", r#"{"corners":[[0,0],[0,9]]}"#),
        ("rectangle", r#"{"side_height":[[0,0],[10,10],[3,3]]}"#),
        ("rectangle", r#"{"corners":[[0,0],{"on":"middle","curve":{"item":"missing"}}]}"#),
        ("polygon", r#"{"sides":2,"vertex":[[0,0],[1,1]]}"#),
        ("polygon", r#"{"sides":6.5,"vertex":[[0,0],[1,1]]}"#),
        ("polygon", r#"{"sides":65536,"vertex":[[0,0],[1,1]]}"#),
        ("polygon", r#"{"sides":6,"vertex":[[0,0],[1,1]],"side_midpoint":[[0,0],[0,1]]}"#),
    ] {
        assert!(rig.pad.call(id, &json::parse(args).unwrap(), vec![]).is_err());
        assert_eq!(rig.pad.book().to_json(), before);
    }
    rig.cmd(r#"{"do":"pick","tool":"polygon"}"#);
    let centre = rig.at(-170., -180.);
    let witness = rig.at(-80., -100.);
    tap(&mut rig, centre);
    rig.cmd(r#"{"do":"text","text":""}"#);
    tap(&mut rig, witness);
    assert_eq!(rig.pad.book().to_json(), before);

    rig.cmd(r#"{"do":"text","text":"5"}"#);
    tap(&mut rig, witness);
    assert_eq!(path(&rig.drawn()[0]).curves().len(), 5);
}

#[test]
fn rectangle_resolves_curve_references_in_typed_millimetres() {
    let mut rig = Rig::new(Catalogue::with(&ENTRIES));
    let args = json::parse(
        r#"{"corners":[{"on":"end","curve":{"item":"wall"},"t":0},{"on":"end","curve":{"item":"beam"},"t":1}]}"#,
    )
    .unwrap();
    let proposal = rig.pad.call("rectangle", &args, vec![]).unwrap();
    let (base, id) = (proposal.base, proposal.id.clone());
    rig.pad.commit_proposal(base, &id).unwrap();
    let drawn = rig.drawn();
    assert_eq!(path(&drawn[0]).start(), rig.at(-200., 0.));
    assert_eq!(path(&drawn[0]).curves()[1].at(1.), rig.at(-50., 150.));
}
