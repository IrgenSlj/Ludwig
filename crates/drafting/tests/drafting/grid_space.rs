//! Lines of the grid in a 3D view (DS6): a press on a name chooses its line, a drag that began there moves it on the ground.

use crate::grid_leads::part;
use crate::grid_slide::{places, rig, shift};
use crate::rig::Rig;
use crate::rig::framed::{commit, sid};
use ludwig_book::Point3;
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::model::{Anchor, SheetKind};

/// The hand is on the line called so, `0` for none.
fn name(r: &mut Rig, line: &str) {
    let grid = r.pad.book().live_grid().unwrap();
    let all = grid.def.across.iter().chain(&grid.def.up);
    let on = all.filter(|l| l.name == line).map(|l| format!(r#","grid":"{}","key":{}"#, grid.meta.id, l.key)).next();
    r.cmd(&format!(r#"{{"do":"on_name"{}}}"#, on.unwrap_or_default()));
}

/// The pointer in a view from the south, aslant, 10 m from where its line of sight meets the ground.
fn press(r: &mut Rig, how: &str, [x, y]: [f64; 2]) {
    let (y, z) = (y - 6000.0, 8000.0);
    r.cmd(&format!(r#"{{"do":"sight","through":[{x},{y},{z}],"eye":[0,-0.6,0.8],"away":9000,"mm_per_px":10{how}}}"#));
}

fn on(r: &mut Rig, how: &str, at: [f64; 2]) {
    press(r, &format!(r#","grid":"{how}""#), at);
}

fn chosen(r: &Rig) -> Vec<u32> {
    r.pad.chrome().status.grid_lines.clone()
}

#[test]
fn a_press_on_a_name_chooses_its_line_and_the_next_one_the_whole_grid() {
    let mut r = rig();
    name(&mut r, "2");
    on(&mut r, "tap", [6000.0, -500.0]);
    assert_eq!(chosen(&r).len(), 1);
    on(&mut r, "tap", [6000.0, -500.0]);
    assert!(chosen(&r).is_empty() && r.pad.chrome().status.grid.is_some(), "all of it");
    name(&mut r, "3");
    on(&mut r, "tap", [12000.0, -500.0]);
    let three = chosen(&r);
    assert_eq!(three.len(), 1);
    name(&mut r, "A");
    on(&mut r, "more", [-500.0, 0.0]);
    assert_eq!(chosen(&r).len(), 2, "with Shift one more");
    on(&mut r, "more", [-500.0, 0.0]);
    assert_eq!(chosen(&r), three, "and off again");
}

/// The page sends the press alone: what was picked before goes by it, as on a drawing. With Shift a line comes to lines alone.
#[test]
fn a_press_on_a_name_takes_the_place_of_a_picked_solid() {
    for (how, solids, lines) in [("tap", 0, 1), ("more", 1, 0)] {
        let mut r = rig();
        r.in_3d();
        let post = part(&r, "Post").meta.id.clone();
        r.cmd(&format!(r#"{{"do":"part","part":"{post}","place":0}}"#));
        assert_eq!(r.pad.chrome().solids.len(), 1);
        name(&mut r, "2");
        on(&mut r, how, [6000.0, -500.0]);
        assert_eq!((r.pad.chrome().solids.len(), chosen(&r).len()), (solids, lines), "{how}");
    }
}

#[test]
fn escape_and_a_press_beside_let_the_line_go() {
    for go in [r#"{"do":"cancel"}"#, r#"{"do":"part","part":null}"#] {
        let mut r = rig();
        r.in_3d();
        name(&mut r, "2");
        on(&mut r, "tap", [6000.0, -500.0]);
        assert_eq!(chosen(&r).len(), 1);
        name(&mut r, "0");
        r.cmd(go);
        assert_eq!((chosen(&r).len(), r.pad.chrome().status.grid.clone()), (0, None), "{go}");
    }
}

#[test]
fn a_drag_from_a_name_moves_the_line_over_the_ground() {
    let mut r = rig();
    name(&mut r, "2");
    on(&mut r, "hold", [6000.0, -500.0]);
    on(&mut r, "drag", [6400.0, -700.0]);
    on(&mut r, "drag", [7000.0, -800.0]);
    let now = shift(&r).expect("it is on its way");
    assert!((now.by - 1000.0).abs() < 60.0 && now.along == [1, 1, 0], "{now:?}");
    assert_eq!(places(&r)[1], 6000.0, "nothing is kept yet");
    on(&mut r, "drop", [7000.0, -800.0]);
    assert_eq!(places(&r)[1], 6000.0 + now.by);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(places(&r)[1], 6000.0, "one step");
}

#[test]
fn a_drag_that_is_left_or_goes_to_the_sky_keeps_nothing() {
    for end in ["leave", "drop"] {
        let mut r = rig();
        name(&mut r, "2");
        on(&mut r, "hold", [6000.0, -500.0]);
        on(&mut r, "drag", [7000.0, -500.0]);
        assert!(shift(&r).is_some());
        // The line of sight meets no ground.
        r.cmd(&format!(
            r#"{{"do":"sight","through":[0,0,5000],"eye":[0,-0.9,-0.4359],"away":9000,"mm_per_px":10,"grid":"{end}"}}"#
        ));
        assert_eq!((places(&r)[1], shift(&r)), (6000.0, None), "{end}");
    }
}

#[test]
fn move_with_a_line_chosen_takes_its_place_in_3d() {
    let mut r = rig();
    name(&mut r, "2");
    on(&mut r, "tap", [6000.0, -500.0]);
    r.cmd(r#"{"do":"finish"}"#);
    press(&mut r, "", [7000.0, 2000.0]);
    let by = shift(&r).expect("it follows the pointer").by;
    assert!((by - 1000.0).abs() < 60.0, "{by}");
    // A corner of a solid is the place itself.
    press(&mut r, r#","at":[7123,2000,2500],"take":true"#, [7000.0, 2000.0]);
    assert_eq!(places(&r)[1], 7123.0);
}

#[test]
fn a_plan_above_the_ground_drags_as_one_on_it() {
    let far = |floor: bool| {
        let mut r = rig();
        if floor {
            let frame = Frame::plan(Point3::new(500.0, 0.0, 3000.0));
            let anchor = Anchor::View { view: "plan".into(), frame };
            let kind = SheetKind::Paper;
            commit(&mut r, vec![Edit::AddSheet { id: sid("upper"), name: "Upper".into(), kind, anchor }]);
            r.cmd(r#"{"do":"select","sheet":"upper"}"#);
        }
        name(&mut r, "2");
        on(&mut r, "hold", [6000.0, -500.0]);
        on(&mut r, "drag", [7000.0, -500.0]);
        shift(&r).map(|s| s.by)
    };
    let on_it = far(false);
    assert!(on_it.is_some());
    assert_eq!(far(true), on_it);
}
