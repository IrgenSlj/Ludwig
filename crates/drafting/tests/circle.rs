mod rig;

use ludwig_drafting::ENTRIES;
use ludwig_drafting::refs::{Ref, TOL};
use ludwig_plane::curve::Curve;
use ludwig_plane::snap::{self, Ask, Kind, Kinds, On};
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::gesture::Phase;
use ludwig_sketchbook::json;
use ludwig_sketchbook::pad::{Check, Command};
use ludwig_sketchbook::tool::catalogue::Catalogue;
use rig::{Rig, on, path, typed};

#[test]
fn the_three_pointer_constructions_match_typed_proposals() {
    for mode in 0..3 {
        let mut hand = Rig::new(Catalogue::with(&ENTRIES));
        let curves = hand.curves();
        let refs = typed();
        let through = [0, 1, 3].map(|i| curves.resolve(&refs[i], TOL).unwrap());
        hand.cmd(r#"{"do":"pick","tool":"circle"}"#);
        for _ in 0..mode {
            hand.cmd(r#"{"do":"cycle"}"#);
        }
        let count = if mode == 2 { 3 } else { 2 };
        for p in &through[..count - 1] {
            hand.pick(*p);
        }
        let last = through[count - 1];
        hand.ev(Phase::Move, hand.pad.viewport().to_screen(last));
        assert!(hand.take_draft().is_some_and(|p| p.len() > 1), "circle and snap marker preview");
        assert!(hand.drawn().is_empty());
        hand.pick(last);
        let drawn = hand.drawn();
        assert_eq!(drawn.len(), 1);
        let drawn = path(&drawn[0]);
        let circle = drawn.circle().unwrap();

        const WALL: &str = r#"{"on":"end","curve":{"item":"wall"},"t":0}"#;
        const BEAM: &str = r#"{"on":"end","curve":{"item":"beam"},"t":1}"#;
        const CROSS: &str = r#"{"on":"intersection","a":{"item":"wall"},"b":{"item":"beam"},"t1":0.5,"t2":0.5}"#;
        let args = match mode {
            0 => format!(r#"{{"center":{WALL},"radius":{}}}"#, through[0].distance(through[1])),
            1 => format!(r#"{{"diameter":[{WALL},{CROSS}]}}"#),
            _ => format!(r#"{{"through":[{WALL},{CROSS},{BEAM}]}}"#),
        };
        let mut typed = Rig::new(Catalogue::with(&ENTRIES));
        let checks = vec![Check { item: 0, length: circle.length() }];
        let p = typed.pad.call("circle", &json::parse(&args).unwrap(), checks).unwrap();
        assert!(p.ok());
        let (base, id) = (p.base, p.id.clone());
        assert!(typed.drawn().is_empty());
        typed.pad.commit_proposal(base, &id).unwrap();
        assert_eq!(path(&typed.drawn()[0]), drawn);

        // A saved circle retains its analytic carrier through reopen and can be undone as one edit.
        let saved = hand.pad.book().to_json();
        typed.pad.command(Command::Load { book: saved }).unwrap();
        assert_eq!(path(&typed.drawn()[0]), drawn);
        hand.cmd(r#"{"do":"undo"}"#);
        assert!(hand.drawn().is_empty());
        hand.cmd(r#"{"do":"redo"}"#);
        assert_eq!(path(&hand.drawn()[0]), drawn);
    }
}

#[test]
fn circle_references_have_quadrants_and_no_seam_ends_after_mirroring() {
    let mut rig = Rig::new(Catalogue::with(&ENTRIES));
    let args = json::parse(r#"{"center":[100,200],"radius":64}"#).unwrap();
    let p = rig.pad.call("circle", &args, vec![]).unwrap();
    let (base, id) = (p.base, p.id.clone());
    rig.pad.commit_proposal(base, &id).unwrap();
    let name = &rig.drawn()[0].meta.id;
    let args = json::parse(&format!(r#"{{"items":["{name}"],"base":[0,0],"target":[1,0]}}"#)).unwrap();
    let p = rig.pad.call("mirror", &args, vec![]).unwrap();
    let (base, id) = (p.base, p.id.clone());
    rig.pad.commit_proposal(base, &id).unwrap();

    let curves = rig.curves();
    let (i, c) = curves.iter().find(|&(i, _)| curves.key(i) == Some(&on(name, 0))).unwrap();
    let Curve::Circle(c) = c else { panic!("one analytic circle") };
    assert_eq!(c.center(), Point2::new(100.0, -200.0));
    assert_eq!(c.radius(), 64.0);
    assert_eq!(curves.resolve(&Ref::On(On::End { curve: on(name, 0), t: 0.0 }), TOL), None);
    assert_eq!(curves.resolve(&Ref::On(On::Centre { curve: on(name, 1) }), TOL), None);

    let ask =
        Ask { cursor: c.at(0.0), aperture: 1.0, kinds: Kinds::ALL, last: None, grid: None, guides: &[], tol: TOL };
    let snap = snap::snap(&ask, curves.iter()).unwrap();
    assert_eq!(snap.on.kind(), Kind::Quadrant);
    assert_eq!(snap.on, On::Quadrant { curve: i, quarter: 0 });

    let saved = rig.pad.book().to_json();
    let field = format!(r#","circle_radius":{}"#, json::to_string(&64.0));
    let old = saved.replace(&field, "");
    assert_ne!(saved, old);
    rig.pad.command(Command::Load { book: old }).unwrap();
    // A book whose author drew two arcs keeps the references to both individual spans.
    let curves = rig.curves();
    assert!(curves.iter().any(|(i, c)| curves.key(i) == Some(&on(name, 1)) && matches!(c, Curve::Arc(_))));
    let bad = saved.replace(&field, r#","circle_radius":74"#);
    assert!(rig.pad.command(Command::Load { book: bad }).is_err());
}

#[test]
fn invalid_circle_calls_leave_the_book_as_it_was() {
    let mut rig = Rig::new(Catalogue::with(&ENTRIES));
    let before = rig.pad.book().to_json();
    for args in [
        r#"{"center":[0,0],"radius":-1}"#,
        r#"{"diameter":[[1,2],[1,2]]}"#,
        r#"{"through":[[0,0],[1,0],[2,0]]}"#,
        r#"{"through":[[0,0],[1,0]]}"#,
        r#"{"diameter":[[1,2],[5,4]],"radius":7}"#,
    ] {
        assert!(rig.pad.call("circle", &json::parse(args).unwrap(), vec![]).is_err());
        assert_eq!(rig.pad.book().to_json(), before);
    }
}
