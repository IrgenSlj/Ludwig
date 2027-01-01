//! Move edge on a solid with a hole (3.15): one side of its outline and of its hole move together, so the ring keeps its width, by
//! call, by hand on the figure and through a view, with the same bits and as one step.

use crate::one_place::{call, propose};
use crate::rig::line::typed;
use crate::rig::{Rig, p, path};
use crate::through::{far, iid, rig};
use ludwig_book::paint::Geom;
use ludwig_plane::path::Path;
use ludwig_sketchbook::gesture::Phase;

/// The flat frame as a solid, 110 wide at its sides, with a round hole in its opening that is a path and no more.
fn ring() -> Rig {
    let mut r = rig();
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    call(&mut r, "extrude", r#"{"outline":"outline","holes":["opening"],"depth":60,"name":"Frame"}"#);
    r
}

fn drawn(r: &Rig, id: &str) -> Path {
    let figure = r.pad.book().sheets.iter().find(|s| s.id().0 == "frame").unwrap();
    path(figure.item(&iid(id)).unwrap()).clone()
}

/// The left and the right of the outline, then of the opening.
fn sides(r: &Rig) -> [(f64, f64); 2] {
    ["outline", "opening"].map(|id| {
        let xs: Vec<f64> = drawn(r, id).spans().map(|s| s.to().x).collect();
        (xs.iter().copied().fold(f64::INFINITY, f64::min), xs.iter().copied().fold(f64::NEG_INFINITY, f64::max))
    })
}

const WAS: [(f64, f64); 2] = [(0.0, 1200.0), (110.0, 1090.0)];
const WIDER: [(f64, f64); 2] = [(0.0, 1300.0), (110.0, 1190.0)];

fn called() -> Rig {
    let mut r = ring();
    call(&mut r, "move_edge", r#"{"edges":[{"item":"outline","span":1},{"item":"opening","span":1}],"by":100}"#);
    r
}

/// The tool in hand with the ring's other edge going along.
fn taken(r: &mut Rig) {
    for cmd in [r#"{"do":"pick","tool":"move_edge"}"#, r#"{"do":"cycle"}"#, r#"{"do":"cycle"}"#] {
        r.cmd(cmd);
    }
}

fn notice(r: &Rig) -> String {
    format!("{:?}", r.pad.chrome().notice)
}

#[test]
fn a_call_moves_edges_of_several_paths_in_one_step() {
    let mut r = called();
    assert_eq!(sides(&r), WIDER);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(sides(&r), WAS);
    // One that cannot move holds all of them, and is named.
    let folds = r#"{"edges":[{"item":"outline","span":1},{"item":"opening","span":1}],"by":-1000}"#;
    let why = propose(&mut r, "move_edge", folds).unwrap_err();
    assert!(why.contains("edge 0 of opening: would fold over"), "{why}");
    assert_eq!(sides(&r), WAS);
}

#[test]
fn by_hand_the_other_edge_of_the_ring_goes_along() {
    let wanted = called();
    for at in [p(1200.0, 700.0), p(1090.0, 700.0)] {
        let mut r = ring();
        taken(&mut r);
        r.pick(at);
        typed(&mut r, "100");
        assert_eq!(sides(&r), WIDER, "{}", notice(&r));
        for id in ["outline", "opening"] {
            assert_eq!(drawn(&r, id), drawn(&wanted, id), "the same bits by hand and by call");
        }
        r.cmd(r#"{"do":"undo"}"#);
        assert_eq!(sides(&r), WAS, "one undo takes back both");
    }
}

#[test]
fn through_a_view_both_are_shown_before_they_are_kept() {
    let mut r = ring();
    let page = r.pad.book().sheets.iter().find(|s| s.item(&iid("far")).is_some()).unwrap().id().0;
    r.cmd(&format!(r#"{{"do":"select","sheet":"{page}"}}"#));
    taken(&mut r);
    r.cmd(r#"{"do":"text","text":"100"}"#);
    r.pick(far(1200.0, 700.0));
    r.ev(Phase::Move, r.pad.viewport().to_screen(far(1500.0, 700.0)));
    let draft = r.pad.take_scene().draft.unwrap();
    let right = |path: &Path| path.spans().map(|s| s.to().x).fold(f64::NEG_INFINITY, f64::max);
    let shown = draft.parts.iter().filter_map(|part| match &part.geom {
        Geom::Path { path, .. } => Some(right(path)),
        _ => None,
    });
    let shown: Vec<i64> = shown.map(|x| x.round() as i64).collect();
    assert!(shown.contains(&1300) && shown.contains(&1190), "both as they would be: {shown:?}");
    assert!(!shown.contains(&1200) && !shown.contains(&1090), "and not as they are: {shown:?}");
    r.pick(far(1500.0, 700.0));
    assert_eq!(sides(&r), WIDER, "{}", notice(&r));
}

#[test]
fn an_edge_without_a_ring_says_so() {
    let mut r = rig();
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    taken(&mut r);
    r.pick(p(1200.0, 700.0));
    typed(&mut r, "100");
    assert!(notice(&r).contains("bounds no solid with a hole along it"), "{}", notice(&r));
    assert_eq!(sides(&r), WAS);
}

#[test]
fn a_round_ring_keeps_its_width_too() {
    let mut r = rig();
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    let mut ids = Vec::new();
    for radius in [500, 400] {
        call(&mut r, "circle", &format!(r#"{{"center":[4000,700],"radius":{radius}}}"#));
        ids.push(r.drawn().pop().unwrap().meta.id);
    }
    let [outer, inner] = &ids[..] else { unreachable!() };
    call(&mut r, "extrude", &format!(r#"{{"outline":"{outer}","holes":["{inner}"],"depth":60,"name":"Pipe"}}"#));
    taken(&mut r);
    r.pick(p(4400.0, 700.0));
    typed(&mut r, "-50");
    let radii = [outer, inner].map(|id| drawn(&r, id).circle().unwrap().radius());
    assert_eq!(radii, [450.0, 350.0], "{}", notice(&r));
}
