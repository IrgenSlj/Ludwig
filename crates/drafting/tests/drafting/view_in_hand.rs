//! A mode is keys and nothing else (2.21, V411): the view in hand, a drawing or 3D, is a fact of its own. The switch and a typed
//! command change the keys alone, and a view that is touched changes none.

use crate::rig::Rig;
use crate::rig::framed::framed;
use crate::rig::line::typed;

fn ludwig() -> Rig {
    let mut r = framed();
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.cmd(r#"{"do":"select","sheet":"frame"}"#);
    r
}

fn in_view(r: &mut Rig, space: bool) {
    r.cmd(&format!(r#"{{"do":"in_view","space":{space}}}"#));
}

/// The keys, and whether 3D is the view in hand.
fn stands(r: &Rig) -> (String, bool) {
    let now = r.pad.chrome();
    (now.prefs.mode.clone().unwrap_or_default(), now.in_space)
}

/// A click in 3D where the line of sight, from high at the south, comes through this point.
fn click(r: &mut Rig, [x, y, z]: [f64; 3]) {
    r.cmd(&format!(
        r#"{{"do":"sight","through":[{x},{y},{z}],"eye":[0,-0.6,0.8],"away":9000,"mm_per_px":2,"take":true}}"#
    ));
}

#[test]
fn the_switch_changes_the_keys_and_no_view_and_a_view_no_keys() {
    let mut r = ludwig();
    for space in [true, false] {
        in_view(&mut r, space);
        for mode in ["design", "3d", "design"] {
            r.cmd(&format!(r#"{{"do":"mode","mode":"{mode}"}}"#));
            assert_eq!(stands(&r), (mode.to_owned(), space));
            in_view(&mut r, !space);
            assert_eq!(stands(&r), (mode.to_owned(), !space), "a view that is touched leaves the keys");
            in_view(&mut r, space);
        }
    }
}

#[test]
fn a_typed_command_of_the_drawing_leaves_3d_in_hand() {
    let mut r = ludwig();
    in_view(&mut r, true);
    r.cmd(r#"{"do":"mode","mode":"3d"}"#);
    typed(&mut r, "line");
    assert_eq!((stands(&r), r.pad.chrome().current), (("design".to_owned(), true), "line"));
}

#[test]
fn with_the_keys_of_2d_a_line_is_drawn_in_3d_by_clicks() {
    let mut r = ludwig();
    in_view(&mut r, true);
    r.cmd(r#"{"do":"mode","mode":"design"}"#);
    r.cmd(r#"{"do":"run","id":"line"}"#);
    assert!(r.pad.chrome().aims, "a click in 3D is a place for the line");
    let before = r.drawn().len();
    click(&mut r, [1000.0, 5000.0, 0.0]);
    click(&mut r, [4000.0, 5000.0, 0.0]);
    assert_eq!(r.drawn().len(), before + 1);
    assert_eq!(stands(&r), ("design".to_owned(), true));
}
