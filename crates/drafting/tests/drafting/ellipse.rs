use crate::rig::{Rig, bits, path};
use ludwig_book::json;
use ludwig_drafting::ENTRIES;
use ludwig_plane::path::{Path, Span};
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::gesture::Phase;
use ludwig_sketchbook::tool::catalogue::Catalogue;

fn rig() -> Rig {
    Rig::new(Catalogue::with(&ENTRIES))
}

fn call(r: &mut Rig, id: &str, args: &str) -> Result<(), String> {
    let p = r.pad.call(id, &json::parse(args).unwrap(), vec![]).map_err(|e| format!("{e:?}"))?;
    let (base, id) = (p.base, p.id.clone());
    r.pad.commit_proposal(base, &id).map(drop).map_err(|e| format!("{e:?}"))
}

fn drawn(r: &Rig) -> Path {
    path(r.drawn().last().unwrap()).clone()
}

#[test]
fn three_picks_and_a_call_make_the_same_ellipse() {
    let (a, b) = (Point2::new(150.0, 0.0), Point2::new(190.0, 0.0));
    for (mode, side) in [(0, 25.0), (0, -25.0), (1, 12.0)] {
        let mut hand = rig();
        hand.cmd(r#"{"do":"pick","tool":"ellipse"}"#);
        for _ in 0..mode {
            hand.cmd(r#"{"do":"cycle"}"#);
        }
        let last = Point2::new(170.0, side);
        let (a, b) = (hand.tap(a), hand.tap(b));
        hand.ev(Phase::Move, hand.pad.viewport().to_screen(last));
        assert!(hand.take_draft().is_some() && hand.drawn().is_empty(), "it shows before the last pick");
        let last = hand.tap(last);
        // The first axis lies level, but for the last bits of the screen's pixels.
        let half = (b - a).cross(last - a).abs() / (b - a).length();

        let [a, b] = [a, b].map(|p| json::to_string(&p));
        let ends =
            if mode == 0 { format!(r#""center":{a},"axis_ends":[{b}]"#) } else { format!(r#""axis_ends":[{a},{b}]"#) };
        let mut typed = rig();
        call(&mut typed, "ellipse", &format!(r#"{{{ends},"half_width":{half:?}}}"#)).unwrap();
        assert_eq!(hand.drawn().len(), 1);
        assert_eq!(bits(&drawn(&hand)), bits(&drawn(&typed)));
        let whole = drawn(&typed).ellipse().expect("one ellipse");
        assert!(whole.start().distance(whole.end()) < 1e-9);
        hand.cmd(r#"{"do":"undo"}"#);
        assert!(hand.drawn().is_empty());
    }
}

#[test]
fn an_ellipse_needs_two_axes() {
    let mut r = rig();
    for args in [
        r#"{"center":[0,0],"axis_ends":[[0,0]],"half_width":5}"#,
        r#"{"center":[0,0],"axis_ends":[[9,0]],"half_width":0}"#,
        r#"{"center":[0,0],"axis_ends":[[9,0],[0,9]],"half_width":5}"#,
        r#"{"axis_ends":[[9,0]],"half_width":5}"#,
        r#"{"axis_ends":[],"half_width":5}"#,
    ] {
        assert!(call(&mut r, "ellipse", args).is_err(), "{args}");
    }
    assert!(r.drawn().is_empty());
}

#[test]
fn a_line_trims_an_ellipse_to_one_piece() {
    let mut r = rig();
    call(&mut r, "ellipse", r#"{"center":[150,0],"axis_ends":[[190,0]],"half_width":25}"#).unwrap();
    let id = r.drawn()[0].meta.id.clone();
    call(&mut r, "line", r#"{"refs":[[170,-60],[170,60]]}"#).unwrap();
    // Parts of both halves go, to the right of the line; what is kept on the left is one piece.
    let trim = format!(r#"{{"pick":{{"curve":{{"item":"{id}","span":0}},"near":[189,5]}}}}"#);
    call(&mut r, "trim", &trim).unwrap();
    let free = |p: &Path| p.spans().all(|s| matches!(s, Span::Free { .. }));
    let left: Vec<_> = r.drawn().iter().map(|i| path(i).clone()).filter(free).collect();
    let [kept] = &left[..] else { panic!("{left:?}") };
    let y = 25.0 * 0.75_f64.sqrt();
    for want in [Point2::new(170.0, -y), Point2::new(170.0, y)] {
        assert!([kept.start(), kept.end()].iter().any(|p| p.distance(want) < 1e-6), "{kept:?}");
    }
}
