//! Commands that work on one drawing, with things of several picked in 3D (2.25): they say so in one sentence and let nothing go. Where all
//! of it lies on one, that comes in hand. A group is such a thing: a click on one of it takes all of it, solids too.

use super::away::{UP, open, three, undo};
use super::lines::{click, click_on, picked};
use super::{call, enter, notice, part, run};
use crate::rig::Rig;

const NEAR: [f64; 3] = [1000.0, 2000.0, 0.0];
const BESIDE: [f64; 3] = [1000.0, 7000.0, 0.0];
/// The south face of the box, which stands behind the lines.
const SIDE: [[f64; 3]; 2] = [[250.0, 9000.0, 200.0], [0.0, -1.0, 0.0]];

/// The three lines of the other tests, and a box on the same drawing as the nearest of them.
fn all() -> Rig {
    let mut r = three();
    r.cmd(r#"{"do":"in_view","space":false}"#);
    call(&mut r, "box", r#"{"name":"Box","corners":[[0,9000],[500,9500]],"height":500}"#);
    r.in_3d();
    click(&mut r, BESIDE, None, false);
    assert_eq!(picked(&r), (0, vec![]));
    r
}

/// A click on the box, in 3D.
fn on_box(r: &mut Rig, more: bool) {
    let place = part(r, "Box").def.places.iter().next().unwrap().id.0;
    click_on(r, "Box", SIDE[0], Some((place, SIDE)), more);
}

/// How many things are picked, lines and solids.
fn held(r: &Rig) -> usize {
    let (lines, solids) = picked(r);
    lines + solids.len()
}

fn in_hand(r: &Rig) -> String {
    r.pad.active_sheet().0.clone()
}

#[test]
fn lines_of_two_drawings_are_refused_by_a_command_of_one() {
    for (id, name) in [("join", "Join"), ("offset", "Offset"), ("group", "Group"), ("to_back", "Send to back")] {
        let mut r = all();
        click(&mut r, NEAR, None, false);
        click(&mut r, UP, None, true);
        let was = r.pad.revision();
        run(&mut r, id);
        assert_eq!(notice(&mut r), format!("They lie on 2 drawings: {name} works on one"));
        assert_eq!((picked(&r).0, r.pad.revision()), (2, was), "{id}: they stay picked");
        assert_eq!(r.pad.chrome().current, "select", "{id} did not begin");
    }
}

#[test]
fn a_command_that_waits_for_its_lines_says_it_and_waits_on() {
    let mut r = all();
    run(&mut r, "join");
    click(&mut r, NEAR, None, false);
    click(&mut r, UP, None, false);
    enter(&mut r);
    assert_eq!(notice(&mut r), "They lie on 2 drawings: Join works on one");
    assert_eq!((picked(&r).0, r.pad.chrome().current), (2, "join"));
    click(&mut r, UP, None, false);
    assert_eq!(picked(&r).0, 1, "a click lets the one go");
}

#[test]
fn what_draws_something_new_begins_whatever_is_picked() {
    let mut r = all();
    click(&mut r, NEAR, None, false);
    click(&mut r, UP, None, true);
    run(&mut r, "circle");
    assert_eq!(r.pad.chrome().current, "circle", "{}", notice(&mut r));
}

#[test]
fn a_box_and_a_line_are_a_group_and_a_click_on_either_takes_both() {
    for from in ["frame", "front"] {
        let mut r = all();
        click(&mut r, NEAR, None, false);
        on_box(&mut r, true);
        assert_eq!(held(&r), 2);
        if from == "front" {
            // Another drawing comes in hand, and what is picked stays so.
            open(&mut r, "front");
            r.in_3d();
        }
        run(&mut r, "group");
        assert_eq!((in_hand(&r).as_str(), held(&r)), ("frame", 2), "{from}: {}", notice(&mut r));
        for solid in [true, false] {
            click(&mut r, BESIDE, None, false);
            assert_eq!(held(&r), 0);
            if solid {
                on_box(&mut r, false)
            } else {
                click(&mut r, NEAR, None, false)
            }
            assert_eq!(held(&r), 2, "{from}, on the box: {solid}");
        }
        click(&mut r, BESIDE, None, false);
        on_box(&mut r, false);
        on_box(&mut r, false);
        assert_eq!(held(&r), 1, "once more takes the box alone");
        click(&mut r, BESIDE, None, false);
        on_box(&mut r, false);
        run(&mut r, "ungroup");
        click(&mut r, BESIDE, None, false);
        on_box(&mut r, false);
        assert_eq!(held(&r), 1, "it is no group any more");
        undo(&mut r);
        undo(&mut r);
        on_box(&mut r, false);
        assert_eq!(held(&r), 1, "nor after one step back for each");
    }
}
