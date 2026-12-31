//! One selection (2.23): a line and a solid picked together, in whichever view, go to one command and come back with one undo.

use super::lines::{click, picked, window, with_a_line};
use super::{call, enter, notice, part, run, stands, tap, typed};
use crate::rig::Rig;
use ludwig_book::figures;
use ludwig_math::sorted::sort_by;

const LINE: [f64; 3] = [1000.0, 2000.0, 0.0];
/// The south face of the post at the second place.
const FACE: [[f64; 3]; 2] = [[4000.0, -40.0, 200.0], [0.0, -1.0, 0.0]];

fn post(r: &mut Rig, more: bool) {
    click(r, FACE[0], Some((1, FACE)), more);
}

/// Whether this is the line, wherever it stands: no other of the drawing is 4 m long.
fn is_it(line: &figures::Drawn) -> bool {
    line.edges.iter().any(|[a, b]| (a.distance(*b) - 4000.0).abs() < 1.0)
}

/// Both ends of the line and of every copy of it, whole mm.
fn lines(r: &Rig) -> Vec<[[i64; 2]; 2]> {
    let at = |p: &ludwig_book::Point3| [p.x, p.y].map(|n| n.round() as i64);
    let ends = |line: figures::Drawn| {
        let mut ends = [at(&line.edges.first().unwrap()[0]), at(&line.edges.last().unwrap()[1])];
        sort_by(&mut ends, |a, b| a.cmp(b));
        ends
    };
    let mut all: Vec<_> = figures::drawn(r.pad.book(), false).into_iter().filter(is_it).map(ends).collect();
    sort_by(&mut all, |a, b| a.cmp(b));
    all
}

fn held() -> Rig {
    let mut r = with_a_line();
    click(&mut r, LINE, None, false);
    post(&mut r, true);
    assert_eq!(picked(&r), (1, vec![1]), "with Shift the post is beside the line");
    r
}

const WAS: [[i64; 2]; 2] = [[0, 2000], [4000, 2000]];

#[test]
fn with_shift_a_line_and_a_solid_are_picked_together_and_each_is_let_go() {
    let mut r = held();
    click(&mut r, LINE, None, true);
    assert_eq!(picked(&r), (0, vec![1]), "the line alone is let go");
    click(&mut r, LINE, None, true);
    post(&mut r, true);
    assert_eq!(picked(&r), (1, vec![]), "and the solid alone");
    post(&mut r, false);
    assert_eq!(picked(&r), (0, vec![1]), "without Shift it is the one thing picked");
    let mut r = held();
    r.cmd(r#"{"do":"cancel"}"#);
    assert_eq!(picked(&r), (0, vec![]), "Escape lets both go");
}

#[test]
fn both_stay_picked_from_one_view_to_the_other() {
    let mut r = held();
    r.in_2d();
    assert_eq!(picked(&r), (1, vec![1]));
    r.in_3d();
    assert_eq!(picked(&r), (1, vec![1]));
}

#[test]
fn one_move_takes_a_line_and_a_solid_from_either_view_and_one_undo_brings_them_back() {
    for flat in [false, true] {
        let mut r = held();
        if flat {
            r.in_2d();
        }
        run(&mut r, "move");
        typed(&mut r, "0,0");
        typed(&mut r, "0,500");
        assert_eq!(lines(&r), [[[0, 2500], [4000, 2500]]], "flat: {flat}, {}", notice(&mut r));
        assert_eq!(stands(&r), [[0, 0, 0], [1000, 500, 0], [2000, 0, 0], [3000, 0, 0]], "flat: {flat}");
        r.cmd(r#"{"do":"undo"}"#);
        assert_eq!((lines(&r), stands(&r)[1]), (vec![WAS], [1000, 0, 0]), "flat: {flat}");
    }
}

#[test]
fn a_command_that_asks_takes_lines_and_solids_until_enter() {
    let mut r = with_a_line();
    run(&mut r, "move");
    post(&mut r, false);
    click(&mut r, LINE, None, false);
    assert_eq!(picked(&r), (1, vec![1]));
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(picked(&r), (0, vec![1]), "undo lets the last pick go");
    click(&mut r, LINE, None, false);
    enter(&mut r);
    tap(&mut r, [5000.0, 5000.0, 0.0]);
    tap(&mut r, [5000.0, 5500.0, 0.0]);
    assert_eq!((lines(&r), stands(&r)[1]), (vec![[[0, 2500], [4000, 2500]]], [1000, 500, 0]));
}

#[test]
fn a_window_hands_a_command_all_that_lies_in_it() {
    let mut r = with_a_line();
    run(&mut r, "move");
    window(&mut r, [-100.0, 2100.0], [4100.0, 1900.0], &[1, 2]);
    assert_eq!(picked(&r), (1, vec![1, 2]));
    enter(&mut r);
    typed(&mut r, "0,0");
    typed(&mut r, "0,500");
    assert_eq!(
        (lines(&r), stands(&r)[1..3].to_vec()),
        (vec![[[0, 2500], [4000, 2500]]], vec![[1000, 500, 0], [2000, 500, 0]])
    );
}

/// A line has a height of its own (V443), so what is picked together goes up together.
#[test]
fn up_go_the_line_and_the_solid_and_one_undo_brings_both_down() {
    let mut r = held();
    let highs = |r: &Rig| {
        let all = figures::drawn(r.pad.book(), false).into_iter().filter(is_it);
        all.map(|line| line.edges[0][0].z).collect::<Vec<_>>()
    };
    run(&mut r, "move");
    typed(&mut r, "0,0,0");
    typed(&mut r, "0,500,300");
    assert_eq!((lines(&r), stands(&r)[1]), (vec![[[0, 2500], [4000, 2500]]], [1000, 500, 300]));
    assert_eq!(highs(&r), [300.0]);
    assert!(!notice(&mut r).contains("stays"), "{}", notice(&mut r));
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!((lines(&r), stands(&r)[1], highs(&r)), (vec![WAS], [1000, 0, 0], vec![0.0]));
}

/// Both views are in hand at once: a move begun at a high corner in 3D and ended on the drawing goes along, for from above no height shows.
#[test]
fn a_move_from_a_high_corner_that_ends_on_the_drawing_stays_as_high() {
    let mut r = held();
    run(&mut r, "move");
    super::corner(&mut r, [1000.0, 0.0, 400.0]);
    r.cmd(r#"{"do":"in_view","space":false}"#);
    r.pick(super::Point2::new(1000.0, 5500.0));
    let [x, y, z] = stands(&r)[1];
    assert!((x, z) == (1000, 0) && y > 5000, "{x}, {y}, {z}: {}", notice(&mut r));
}

#[test]
fn copy_rotate_and_mirror_take_both() {
    let mut r = held();
    run(&mut r, "copy");
    typed(&mut r, "0,0");
    typed(&mut r, "0,500");
    assert_eq!(lines(&r), [WAS, [[0, 2500], [4000, 2500]]]);
    assert_eq!(stands(&r).last(), Some(&[1000, 500, 0]));
    enter(&mut r);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!((lines(&r).len(), stands(&r).len()), (1, 4));

    let mut r = held();
    run(&mut r, "rotate");
    typed(&mut r, "0,0");
    typed(&mut r, "90");
    assert_eq!(lines(&r), [[[-2000, 0], [-2000, 4000]]]);
    assert_eq!(stands(&r)[1], [0, 1000, 0]);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!((lines(&r), stands(&r)[1]), (vec![WAS], [1000, 0, 0]));
}

#[test]
fn delete_takes_both_away_and_one_undo_brings_them_back() {
    for flat in [false, true] {
        let mut r = held();
        if flat {
            r.in_2d();
        }
        r.cmd(r#"{"do":"run","id":"delete"}"#);
        assert_eq!((lines(&r).len(), stands(&r).len()), (0, 3), "flat: {flat}, {}", notice(&mut r));
        assert_eq!(picked(&r), (0, vec![]));
        r.cmd(r#"{"do":"undo"}"#);
        assert_eq!((lines(&r).len(), stands(&r).len()), (1, 4), "flat: {flat}");
    }
}

#[test]
fn undo_and_redo_keep_what_is_picked_less_what_they_take_away() {
    let mut r = with_a_line();
    r.in_2d();
    call(&mut r, "line", r#"{"refs":[[0,2300],[4000,2300]]}"#);
    r.in_3d();
    click(&mut r, [1000.0, 2300.0, 0.0], None, false);
    post(&mut r, true);
    assert_eq!((picked(&r), lines(&r).len()), ((1, vec![1]), 2));
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!((picked(&r), lines(&r).len()), ((0, vec![1]), 1), "the line is gone, and the solid is picked still");
    r.cmd(r#"{"do":"redo"}"#);
    assert_eq!((picked(&r), lines(&r).len()), ((0, vec![1]), 2));
}

#[test]
fn both_go_on_a_layer_and_the_properties_tell_of_both() {
    let mut r = held();
    let of = r.pad.chosen(true, true).unwrap();
    let told = ludwig_book::json::to_string(&of);
    assert!(told.contains("Solid") && told.contains("Line"), "{told}");
    r.cmd(r#"{"do":"new_layer","name":"Frame"}"#);
    r.cmd(r#"{"do":"run","id":"put_on_layer"}"#);
    r.cmd(r#"{"do":"typed","text":"Frame"}"#);
    let book = r.pad.book();
    let frame = book.live_layers().find(|l| l.def.name == "Frame").unwrap().id();
    let lines: Vec<_> = figures::drawn(book, false).into_iter().filter(is_it).collect();
    let on = |line: &figures::Drawn| book.sheet(&line.sheet)?.item(&line.item)?.on.as_ref().map(|on| on.layer.clone());
    assert!(
        lines.iter().all(|line| on(line).as_ref() == Some(&frame)),
        "{:?}",
        lines.iter().map(on).collect::<Vec<_>>()
    );
    let post = part(&r, "Post");
    let places: Vec<_> = post.def.places.iter().map(|p| post.on_layer(book, p).map(|l| l.id())).collect();
    assert_eq!(places.iter().filter(|on| on.as_ref() == Some(&frame)).count(), 1, "{places:?}");
}

#[test]
fn a_call_names_items_and_parts_together() {
    let mut r = with_a_line();
    let (line, sheet) = figures::drawn(r.pad.book(), false).into_iter().find(is_it).map(|l| (l.item, l.sheet)).unwrap();
    r.cmd(&format!(r#"{{"do":"select","sheet":"{}"}}"#, sheet.0));
    let post = part(&r, "Post").id().0;
    call(
        &mut r,
        "move",
        &format!(r#"{{"items":["{}"],"parts":["{post}"],"place":1,"base":[0,0],"target":[0,500]}}"#, line.0),
    );
    assert_eq!(lines(&r), [[[0, 2500], [4000, 2500]]]);
    assert_eq!(stands(&r)[1], [1000, 500, 0]);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!((lines(&r), stands(&r)[1]), (vec![WAS], [1000, 0, 0]));
}
