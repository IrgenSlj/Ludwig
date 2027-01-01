//! Lines picked in a 3D view (2.22): by a click, before the face they lie on and never behind it; with the solids after them; and by a
//! window. The view looks from the south, aslant, as in the tests beside this one.

use super::{corner, notice, part, posts, run, sight, stands, typed};
use crate::rig::Rig;

/// What the page says of a point of the view, where a face lies there.
fn seen([x, y, z]: [f64; 3], face: Option<[[f64; 3]; 2]>) -> String {
    let point = |[x, y, z]: [f64; 3]| format!("[{x},{y},{z}]");
    let face = face.map(|[at, out]| format!(r#","at":{},"out":{}"#, point(at), point(out))).unwrap_or_default();
    format!(r#"{{"through":[{x},{y},{z}],"eye":[0,-0.6,0.8],"away":9000,"mm_per_px":2{face}}}"#)
}

pub(super) fn click(r: &mut Rig, at: [f64; 3], solid: Option<(u32, [[f64; 3]; 2])>, more: bool) {
    click_on(r, "Post", at, solid, more);
}

/// The same where the solid in sight there has this name.
pub(super) fn click_on(r: &mut Rig, name: &str, at: [f64; 3], solid: Option<(u32, [[f64; 3]; 2])>, more: bool) {
    let id = part(r, name).id().0;
    let on = solid.map(|(place, _)| format!(r#""part":"{id}","place":{place},"#)).unwrap_or_default();
    let seen = seen(at, solid.map(|s| s.1));
    r.cmd(&format!(r#"{{"do":"part",{on}"more":{more},"touch":false,"seen":{seen}}}"#));
}

/// A window from one corner to the other of the ground, seen from right above.
pub(super) fn window(r: &mut Rig, [x0, y0]: [f64; 2], [x1, y1]: [f64; 2], places: &[u32]) {
    let post = part(r, "Post").id().0;
    let solids: Vec<_> = places.iter().map(|p| format!(r#"{{"part":"{post}","place":{p}}}"#)).collect();
    let corner = |[x, y]: [f64; 2]| format!(r#"{{"through":[{x},{y},0],"eye":[0,0,1],"mm_per_px":2}}"#);
    let corners = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]].map(corner).join(",");
    // On the screen y runs down.
    let [from, to] = [[x0, -y0], [x1, -y1]].map(|[x, y]| format!("[{x},{y}]"));
    r.cmd(&format!(
        r#"{{"do":"parts","parts":[{}],"window":{{"from":{from},"to":{to},"corners":[{corners}]}}}}"#,
        solids.join(",")
    ));
}

/// The things that are selected, by where they lie, and the solids that are picked, by their place.
pub(super) fn picked(r: &Rig) -> (usize, Vec<u32>) {
    let now = r.pad.chrome();
    (now.status.selected, now.solids.iter().filter_map(|s| s.place).collect())
}

/// The posts, and a line on the ground beside them from 0 to 4000, 2000 further back.
pub(super) fn with_a_line() -> Rig {
    let mut r = posts();
    r.cmd(r#"{"do":"in_view","space":false}"#);
    super::call(&mut r, "line", r#"{"refs":[[0,2000],[4000,2000]]}"#);
    r.in_3d();
    r
}

/// How many lines lie there.
fn lines(r: &Rig) -> usize {
    let there = |edge: &[super::Point3; 2]| edge.iter().all(|p| p.y == 2000.0);
    let drawn = ludwig_book::figures::drawn(r.pad.book(), false);
    drawn.iter().filter(|line| line.edges.iter().any(there)).count()
}

#[test]
fn a_line_is_picked_by_a_click_and_a_solid_takes_its_place() {
    let mut r = with_a_line();
    click(&mut r, [1000.0, 2010.0, 0.0], None, false);
    assert_eq!(picked(&r), (1, vec![]), "10 mm aside is 5 px here");
    let shows = r.pad.space().expect("it is marked in 3D");
    assert!(shows.edges.iter().flatten().all(|p| p.y == 2000.0 && p.z == 0.0), "{:?}", shows.edges);
    let face = [[3000.0, -40.0, 200.0], [0.0, -1.0, 0.0]];
    click(&mut r, face[0], Some((0, face)), false);
    assert_eq!(picked(&r), (0, vec![0]), "one selection: the line is let go");
    click(&mut r, [1000.0, 2000.0, 0.0], None, false);
    assert_eq!(picked(&r), (1, vec![]), "and the solid for the line");
    click(&mut r, [1000.0, 5000.0, 0.0], None, false);
    assert_eq!(picked(&r), (0, vec![]), "a click beside all lets it go");
}

#[test]
fn a_line_behind_a_wall_is_not_picked_and_one_on_its_face_is_before_it() {
    let mut r = with_a_line();
    // A face stands before the line, looking south.
    let before = [[1000.0, 1700.0, 400.0], [0.0, -1.0, 0.0]];
    click(&mut r, before[0], Some((1, before)), false);
    assert_eq!(picked(&r), (0, vec![1]), "the line of sight comes to the line behind it");
    // The line lies on a floor that is met there.
    let floor = [[1000.0, 2000.0, 0.0], [0.0, 0.0, 1.0]];
    click(&mut r, floor[0], Some((1, floor)), false);
    assert_eq!(picked(&r), (1, vec![]));
    click(&mut r, floor[0], Some((1, floor)), false);
    assert_eq!(picked(&r), (0, vec![1]), "once more takes what lies under it");
    r.cmd(r#"{"do":"cycle"}"#);
    assert_eq!(picked(&r), (1, vec![]), "and Tab goes round");
}

/// The look Lines paints no faces (V448): the page tells the solids behind, and no face that hides the line.
#[test]
fn where_no_faces_are_painted_each_click_goes_one_deeper() {
    let mut r = with_a_line();
    let post = part(&r, "Post").id().0;
    let there = |at: [f64; 3], behind: &str| {
        let seen = seen(at, None);
        let seen = seen.strip_suffix('}').unwrap();
        format!(
            r#"{{"do":"part","part":"{post}","place":0,"more":false,"touch":false,"seen":{seen},"behind":[{behind}]}}}}"#
        )
    };
    let behind = format!(r#"{{"part":"{post}","place":1}}"#);
    let on_line = there([1000.0, 2000.0, 0.0], &behind);
    for (turn, want) in [(1, vec![]), (0, vec![0]), (0, vec![1]), (1, vec![])] {
        r.cmd(&on_line);
        assert_eq!(picked(&r), (turn, want), "the line, the solid before it and the one behind, and round again");
    }
    let beside = there([1000.0, 5000.0, 0.0], &behind);
    r.cmd(&beside);
    assert_eq!(picked(&r), (0, vec![0]));
    r.cmd(r#"{"do":"cycle"}"#);
    assert_eq!(picked(&r), (0, vec![1]), "Tab goes on as a click does");
    r.cmd(&there([1000.0, 5000.0, 0.0], ""));
    assert_eq!(picked(&r), (0, vec![0]), "with nothing behind it there is one");
}

/// Of a post at place 0 whose face is met, with the posts at these places behind it.
fn covering(r: &Rig, hidden: &[u32], more: bool) -> String {
    let post = part(r, "Post").id().0;
    let met = [[3000.0, -40.0, 200.0], [0.0, -1.0, 0.0]];
    let seen = seen(met[0], Some(met));
    let hidden: Vec<_> = hidden.iter().map(|p| format!(r#"{{"part":"{post}","place":{p}}}"#)).collect();
    let seen = format!(r#"{},"hidden":[{}]}}"#, seen.strip_suffix('}').unwrap(), hidden.join(","));
    format!(r#"{{"do":"part","part":"{post}","place":0,"more":{more},"touch":false,"seen":{seen}}}"#)
}

const TAB: &str = r#"{"do":"run","id":"cycle","key":"tab"}"#;
const BACK: &str = r#"{"do":"run","id":"cycle_back","key":"shift+tab"}"#;

/// Where faces are painted a click stays on the first solid, and Tab goes on to what it covers (V511).
#[test]
fn tab_goes_on_to_the_solids_that_the_first_one_covers() {
    let mut r = with_a_line();
    let on = covering(&r, &[2, 1], false);
    for _ in 0..2 {
        r.cmd(&on);
        assert_eq!(picked(&r), (0, vec![0]), "a click takes the one in front, and once more");
        assert!(!r.pad.chrome().covered);
    }
    let says = |r: &Rig| r.pad.chrome().talk.wants.to_string();
    assert_eq!(says(&r), "Post · 1 of 3 · Tab for the next");
    for (key, place, nth) in [(TAB, 2, 2), (TAB, 1, 3), (TAB, 0, 1), (BACK, 1, 3), (BACK, 2, 2), (BACK, 0, 1)] {
        r.cmd(key);
        assert_eq!(picked(&r), (0, vec![place]));
        assert_eq!(says(&r), format!("Post · {nth} of 3 · Tab for the next"));
        assert_eq!(r.pad.chrome().covered, place != 0, "it shows through what covers it");
    }
    r.cmd(TAB);
    r.cmd(&on);
    assert_eq!(picked(&r), (0, vec![0]), "a click begins in front again");
    r.cmd(&covering(&r, &[], false));
    assert_ne!(says(&r), "Post · 1 of 1 · Tab for the next", "with nothing behind it there is no next");
}

#[test]
fn what_was_picked_with_shift_stays_as_tab_goes_on() {
    let mut r = with_a_line();
    click(&mut r, [1000.0, 5000.0, 0.0], Some((3, [[6000.0, -40.0, 200.0], [0.0, -1.0, 0.0]])), false);
    r.cmd(&covering(&r, &[3, 2], true));
    assert_eq!(picked(&r), (0, vec![3, 0]));
    r.cmd(TAB);
    assert_eq!(picked(&r), (0, vec![3, 2]), "the one that is picked already is passed over, and not let go");
    r.cmd(BACK);
    assert_eq!(picked(&r), (0, vec![3, 0]));
}

#[test]
fn tab_has_its_key_in_3d_alone_while_something_lies_behind() {
    let mut r = with_a_line();
    let keys = |r: &Rig| {
        let has = |chord: &str| r.pad.chrome().keys.iter().any(|k| k.chord == chord);
        [has("tab"), has("shift+tab")]
    };
    r.cmd(r#"{"do":"mode","mode":"3d"}"#);
    r.cmd(&covering(&r, &[], false));
    assert_eq!(keys(&r), [false, false]);
    r.cmd(&covering(&r, &[1], false));
    assert_eq!(keys(&r), [true, true]);
}

#[test]
fn a_window_takes_the_lines_inside_it_or_those_it_touches() {
    let mut r = with_a_line();
    window(&mut r, [-100.0, 2100.0], [4100.0, 1900.0], &[]);
    assert_eq!(picked(&r), (1, vec![]), "to the right: what lies wholly inside");
    window(&mut r, [100.0, 2100.0], [4100.0, 1900.0], &[]);
    assert_eq!(picked(&r), (0, vec![]), "an end of it lies outside");
    window(&mut r, [600.0, 2100.0], [500.0, 1900.0], &[]);
    assert_eq!(picked(&r), (1, vec![]), "to the left: what it touches");
    window(&mut r, [-100.0, 2100.0], [4100.0, 1900.0], &[0, 1]);
    assert_eq!(picked(&r), (1, vec![0, 1]), "lines and solids in one window");
}

#[test]
fn delete_takes_a_line_that_was_picked_in_3d_and_undo_brings_it_back() {
    let mut r = with_a_line();
    let (before, posts) = (lines(&r), stands(&r).len());
    assert_eq!(before, 1);
    click(&mut r, [1000.0, 2000.0, 0.0], None, false);
    r.cmd(r#"{"do":"run","id":"delete"}"#);
    assert_eq!((lines(&r), stands(&r).len()), (0, posts));
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(lines(&r), 1);
}

#[test]
fn a_command_that_asks_for_its_things_takes_lines_in_3d() {
    let mut r = with_a_line();
    super::run(&mut r, "move");
    click(&mut r, [1000.0, 2000.0, 0.0], None, false);
    click(&mut r, [1000.0, 5000.0, 0.0], None, false);
    assert_eq!(picked(&r).0, 1, "a click beside lets nothing go");
    super::enter(&mut r);
    for place in ["0,0", "0,500"] {
        r.cmd(&format!(r#"{{"do":"typed","text":"{place}"}}"#));
    }
    assert_eq!(lines(&r), 0, "it went 500 further back");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(lines(&r), 1);
}

#[test]
fn a_line_of_another_drawing_brings_that_drawing_in_hand() {
    let mut r = with_a_line();
    let was = r.pad.active_sheet().clone();
    r.cmd(r#"{"do":"select","sheet":"sill"}"#);
    r.in_3d();
    click(&mut r, [1000.0, 2000.0, 0.0], None, false);
    assert_eq!((r.pad.active_sheet().clone(), picked(&r)), (was, (1, vec![])));
    assert!(r.pad.chrome().in_space, "and 3D stays the view in hand");
}

/// Both ends of the line that was picked and of its copies, wherever they lie in the model, whole mm.
fn lie(r: &Rig) -> Vec<[[i64; 3]; 2]> {
    let at = |p: &super::Point3| [p.x, p.y, p.z].map(|n| n.round() as i64);
    let drawn = ludwig_book::figures::drawn(r.pad.book(), false).into_iter().flat_map(|line| line.edges);
    drawn.map(|[a, b]| [at(&a), at(&b)]).filter(|[a, b]| (b[0] - a[0]).abs() == 4000).collect()
}

#[test]
fn a_line_is_moved_up_in_the_model_and_nothing_else_of_it_changes() {
    let was = [[0, 2000, 0], [4000, 2000, 0]];
    for by_hand in [false, true] {
        let mut r = with_a_line();
        assert_eq!(lie(&r), [was]);
        click(&mut r, [1000.0, 2000.0, 0.0], None, false);
        run(&mut r, "move");
        if by_hand {
            corner(&mut r, [4000.0, 0.0, 0.0]);
            sight(&mut r, [4000.0, 0.0, 500.0], true, false);
            let shows = r.pad.space().expect("the line shows where it goes").edges;
            assert!(!shows.is_empty() && shows.iter().flatten().all(|p| (p.y, p.z) == (2000.0, 500.0)), "{shows:?}");
            corner(&mut r, [4000.0, 0.0, 500.0]);
        } else {
            typed(&mut r, "0,0,0");
            typed(&mut r, "0,0,500");
        }
        assert_eq!(lie(&r), [[[0, 2000, 500], [4000, 2000, 500]]], "by hand: {by_hand}");
        assert!(notice(&mut r).contains("Moved 500 mm up"), "{}", notice(&mut r));
        r.cmd(r#"{"do":"undo"}"#);
        assert_eq!(lie(&r), [was]);
    }
}

#[test]
fn copies_of_a_line_go_up_in_the_model_each_as_far_again() {
    let mut r = with_a_line();
    click(&mut r, [1000.0, 2000.0, 0.0], None, false);
    run(&mut r, "copy");
    corner(&mut r, [4000.0, 0.0, 0.0]);
    typed(&mut r, "copies 3");
    corner(&mut r, [4000.0, 0.0, 500.0]);
    let heights: Vec<i64> = lie(&r).iter().map(|[a, _]| a[2]).collect();
    assert_eq!(heights, [0, 500, 1000, 1500]);
}
