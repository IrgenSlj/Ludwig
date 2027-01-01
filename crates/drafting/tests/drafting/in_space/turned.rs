//! Rotate, Mirror, Align and Scale take the lines of all drawings along with the solids (2.25, V437), as long as each stays in a plane of
//! its own drawing: it turns there, and lies as high over it as the command has it.

use super::away::{FACE, UP, open, pick_all, three, undo};
use super::lines::{click, picked, window};
use super::{enter, notice, part, run, sight, typed};
use crate::rig::Rig;
use crate::rig::framed::{commit, sid};
use ludwig_book::edit::Edit;
use ludwig_book::model::ItemId;
use ludwig_book::{Point3, Vec3, extent, figures};
use ludwig_math::sorted::sort_by;

/// The three lines, by the drawing each lies on, as they are drawn there.
const DRAWINGS: [&str; 3] = ["front", "frame", "sill"];
/// Where each of them begins and ends in the model, and where the picked post stands.
const WAS: [[i64; 6]; 3] = [[0, 0, 1000, 4000, 0, 1000], [0, 2000, 0, 4000, 2000, 0], [0, 3000, 0, 4000, 3000, 0]];
const POST: [i64; 3] = [4000, 0, 0];

/// The middle of the picked post and its foot, whole mm: as it stands in the model, wherever its outline lies.
fn post(r: &Rig) -> [i64; 3] {
    let (book, part) = (r.pad.book(), part(r, "Post"));
    let place = &part.def.places[1];
    let along = |way| extent::along(book, part, place.pose, way).unwrap();
    let [[x0, x1], [y0, y1], [z, _]] =
        [Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0), Vec3::new(0.0, 0.0, 1.0)].map(along);
    [(x0 + x1) / 2.0, (y0 + y1) / 2.0, z].map(|n| n.round() as i64)
}

/// The lines longer than 1.5 m, which the frame has none of, from the end that is further left or lower, whole mm.
fn lie(r: &Rig) -> Vec<[i64; 6]> {
    let whole = |p: Point3| [p.x, p.y, p.z].map(|n| n.round() as i64);
    let ends = |line: figures::Drawn| {
        let [a, b] = line.edges[0];
        let mut ends = [whole(a), whole(b)];
        sort_by(&mut ends, |a, b| a.cmp(b));
        let [[a, b, c], [d, e, f]] = ends;
        [a, b, c, d, e, f]
    };
    let long = |line: &figures::Drawn| line.edges.iter().any(|[a, b]| a.distance(*b) > 1500.0);
    let mut all: Vec<_> = figures::drawn(r.pad.book(), false).into_iter().filter(long).map(ends).collect();
    sort_by(&mut all, |a, b| a.cmp(b));
    all
}

/// Each line that is there on its own drawing.
fn on_each(r: &Rig) -> [usize; 3] {
    DRAWINGS.map(|sheet| r.pad.book().sheet(&sid(sheet)).unwrap().live().count())
}

fn sorted(mut all: Vec<[i64; 6]>) -> Vec<[i64; 6]> {
    sort_by(&mut all, |a, b| a.cmp(b));
    all
}

/// Picks all three and the post: by clicks, or by one window that it takes them with.
fn pick(r: &mut Rig, by_window: bool) {
    if by_window {
        window(r, [4100.0, 3100.0], [1500.0, -100.0], &[1]);
        assert_eq!(picked(r), (3, vec![1]), "{}", notice(r));
    } else {
        pick_all(r, true);
    }
}

/// The lines alone: of one solid in many places each command asks whether all of them go.
fn pick_lines(r: &mut Rig) {
    pick_all(r, true);
    click(r, FACE[0], Some((1, FACE)), true);
    assert_eq!(picked(r), (3, vec![]));
}

fn steps(r: &mut Rig, id: &str, all: &[&str]) {
    run(r, id);
    for text in all {
        typed(r, text);
    }
}

/// Lines that lie so, and where the post stands then.
type Gone = ([[i64; 6]; 3], [i64; 3]);

#[test]
fn each_command_takes_the_lines_of_all_drawings_and_the_post_in_one_step() {
    let all: [(&str, &[&str], Gone); 7] = [
        // Over a line along x: what is upright on the front goes to its other side, as high as it was.
        (
            "mirror",
            &["0,1000", "4000,1000"],
            (
                [[0, 2000, 1000, 4000, 2000, 1000], [0, 0, 0, 4000, 0, 0], [0, -1000, 0, 4000, -1000, 0]],
                [4000, 2000, 0],
            ),
        ),
        // Over one along y it is mirrored on the front.
        (
            "mirror",
            &["500,0", "500,1000"],
            (
                [[-3000, 0, 1000, 1000, 0, 1000], [-3000, 2000, 0, 1000, 2000, 0], [-3000, 3000, 0, 1000, 3000, 0]],
                [-3000, 0, 0],
            ),
        ),
        (
            "rotate",
            &["500,1000", "180"],
            (
                [[-3000, 2000, 1000, 1000, 2000, 1000], [-3000, 0, 0, 1000, 0, 0], [-3000, -1000, 0, 1000, -1000, 0]],
                [-3000, 2000, 0],
            ),
        ),
        (
            "scale",
            &["0,0", "2"],
            ([[0, 0, 2000, 8000, 0, 2000], [0, 4000, 0, 8000, 4000, 0], [0, 6000, 0, 8000, 6000, 0]], [8000, 0, 0]),
        ),
        (
            "scale",
            &["0,1000", "0.5"],
            ([[0, 500, 500, 2000, 500, 500], [0, 1500, 0, 2000, 1500, 0], [0, 2000, 0, 2000, 2000, 0]], [2000, 500, 0]),
        ),
        // Moved, and moved with half a turn.
        (
            "align",
            &["0,0", "0,500", "1000,0", "1000,500"],
            (
                [[0, 500, 1000, 4000, 500, 1000], [0, 2500, 0, 4000, 2500, 0], [0, 3500, 0, 4000, 3500, 0]],
                [4000, 500, 0],
            ),
        ),
        (
            "align",
            &["0,0", "0,500", "1000,0", "-1000,500"],
            (
                [[-4000, 500, 1000, 0, 500, 1000], [-4000, -1500, 0, 0, -1500, 0], [-4000, -2500, 0, 0, -2500, 0]],
                [-4000, 500, 0],
            ),
        ),
    ];
    for (id, said, (lines, to)) in all {
        for by_window in [false, true] {
            let mut r = three();
            let were = on_each(&r);
            pick(&mut r, by_window);
            steps(&mut r, id, said);
            let what = format!("{id} {said:?}, by a window: {by_window}: {}", notice(&mut r));
            assert_eq!(lie(&r), sorted(lines.to_vec()), "{what}");
            assert_eq!(post(&r), to, "{what}");
            assert_eq!(on_each(&r), were, "each on the drawing it was on: {what}");
            undo(&mut r);
            assert_eq!((lie(&r), post(&r)), (WAS.to_vec(), POST), "one Undo: {what}");
        }
    }
}

/// The front's line leaves its plane in these: it goes to the view that looks the way its plane does then, and one that stays level where no
/// view looks so goes to the drawing in hand, as high over it as it is (2.53). All the rest turns with it.
#[test]
fn what_leaves_its_plane_goes_to_another_drawing() {
    for (id, said, name, to) in [
        ("rotate", ["0,0", "90"], "Right", [0, 0, 1000, 0, 4000, 1000]),
        ("rotate", ["0,0", "1"], "frame", [0, 0, 1000, 3999, 70, 1000]),
        ("mirror", ["0,0", "1000,1000"], "Left", [0, 0, 1000, 0, 4000, 1000]),
    ] {
        let mut r = three();
        let were = on_each(&r);
        pick_all(&mut r, true);
        steps(&mut r, id, &said);
        assert!(lie(&r).contains(&to), "{id} {said:?}: {:?}", lie(&r));
        assert_eq!(lie(&r).len(), 3, "each once: {id} {said:?}");
        assert_eq!(on_each(&r)[0], were[0] - 1, "{id} {said:?}");
        let on = notice(&mut r);
        assert!(on.contains(&format!("the line went to {name}")), "{id} {said:?}: {on}");
        undo(&mut r);
        assert_eq!((lie(&r), post(&r), on_each(&r)), (WAS.to_vec(), POST, were), "one Undo: {id} {said:?}");
    }
}

/// It shows where it goes before that is kept.
#[test]
fn what_leaves_its_plane_shows_on_the_way() {
    let mut r = three();
    click(&mut r, UP, None, false);
    open(&mut r, "frame");
    r.in_3d();
    steps(&mut r, "mirror", &["0,0"]);
    sight(&mut r, [1000.0, 1000.0, 0.0], true, false);
    let edges = r.pad.space().unwrap().edges;
    let far = |[a, b]: &[Point3; 2]| {
        (a.distance(Point3::new(0.0, 0.0, 1000.0)), b.distance(Point3::new(0.0, 4000.0, 1000.0)))
    };
    assert!(edges.iter().any(|edge| far(edge).0 < 1e-6 && far(edge).1 < 1e-6), "{edges:?}");
}

/// With nothing of the drawing in hand among them, and no solid.
#[test]
fn a_line_of_the_front_alone_is_mirrored_turned_and_scaled() {
    for (id, said, to) in [
        ("mirror", ["0,1000", "4000,1000"], [0, 2000, 1000, 4000, 2000, 1000]),
        ("rotate", ["0,0", "180"], [-4000, 0, 1000, 0, 0, 1000]),
        ("scale", ["0,0", "2"], [0, 0, 2000, 8000, 0, 2000]),
    ] {
        let mut r = three();
        click(&mut r, UP, None, false);
        open(&mut r, "frame");
        r.in_3d();
        steps(&mut r, id, &said);
        assert!(lie(&r).contains(&to), "{id}: {:?}, {}", lie(&r), notice(&mut r));
        assert_eq!(lie(&r).len(), 3, "{id}: no more and no less");
    }
}

#[test]
fn the_originals_stay_on_every_drawing_where_a_copy_is_asked_for() {
    for (id, said) in
        [("mirror", &["0,1000", "4000,1000"][..]), ("rotate", &["0,1000", "180"]), ("scale", &["0,0", "2"])]
    {
        let mut r = three();
        let were = on_each(&r);
        pick_lines(&mut r);
        run(&mut r, id);
        typed(&mut r, said[0]);
        if id == "mirror" {
            r.cmd(r#"{"do":"cycle"}"#);
        } else {
            typed(&mut r, "copy");
        }
        typed(&mut r, said[1]);
        let now = on_each(&r);
        assert!(WAS.iter().all(|line| lie(&r).contains(line)), "{id}: {:?}, {}", lie(&r), notice(&mut r));
        assert_eq!(lie(&r).len(), 6, "{id}: {}", notice(&mut r));
        assert!(now.iter().zip(were).all(|(now, was)| *now > was), "{id}: {were:?}, {now:?}");
        undo(&mut r);
        assert_eq!((lie(&r), on_each(&r)), (WAS.to_vec(), were), "{id}");
    }
}

/// Along x the front's line gets longer and no higher, and along z it gets higher and no longer.
#[test]
fn a_scale_one_way_is_that_way_in_the_model_on_every_drawing() {
    for (tabs, lines) in [
        (1, [[0, 0, 1000, 8000, 0, 1000], [0, 2000, 0, 8000, 2000, 0], [0, 3000, 0, 8000, 3000, 0]]),
        (2, [[0, 0, 1000, 4000, 0, 1000], [0, 4000, 0, 4000, 4000, 0], [0, 6000, 0, 4000, 6000, 0]]),
        (3, [[0, 0, 2000, 4000, 0, 2000], WAS[1], WAS[2]]),
    ] {
        let mut r = three();
        pick_lines(&mut r);
        run(&mut r, "scale");
        for _ in 0..tabs {
            r.cmd(r#"{"do":"cycle"}"#);
        }
        typed(&mut r, "0,0");
        typed(&mut r, "2");
        assert_eq!(lie(&r), sorted(lines.to_vec()), "{tabs}: {}", notice(&mut r));
    }
}

/// A line that was lifted off its drawing is as far from the point that stays as all else is.
#[test]
fn a_line_over_its_drawing_gets_higher_with_the_scale_and_keeps_its_height_in_a_turn() {
    let lifted = || {
        let mut r = three();
        let line = r.pad.book().sheet(&sid("frame")).unwrap().live().last().unwrap().meta.id.clone();
        commit(&mut r, vec![Edit::Lift { sheet: sid("frame"), id: ItemId(line), high: Some(500.0) }]);
        r.in_3d();
        window(&mut r, [4100.0, 3100.0], [1500.0, -100.0], &[]);
        assert_eq!(picked(&r).0, 3, "{}", notice(&mut r));
        r
    };
    for (id, said, high) in [("scale", ["0,0", "2"], 1000), ("rotate", ["0,0", "180"], 500)] {
        let mut r = lifted();
        steps(&mut r, id, &said);
        assert!(lie(&r).iter().any(|l| l[2] == high && l[1].abs() != 0), "{id}: {:?}, {}", lie(&r), notice(&mut r));
    }
}

#[test]
fn what_turns_shows_on_its_way_whatever_drawing_it_lies_on() {
    let mut r = three();
    pick_all(&mut r, true);
    run(&mut r, "mirror");
    typed(&mut r, "0,1000");
    sight(&mut r, [4000.0, 1000.0, 0.0], false, false);
    let shown = r.pad.space().expect("it shows").edges;
    for [x, y, z, ..] in WAS {
        let there = |e: &[Point3; 2]| e.iter().any(|p| [p.x, p.y, p.z].map(|n| n.round() as i64) == [x, 2000 - y, z]);
        assert!(shown.iter().any(there), "{x}, {y}, {z}: {shown:?}");
    }
    enter(&mut r);
}
