//! What is seen of bodies from one side, and what they hide.

use crate::rig::{arc, circle, moved, prism, rect, round_prism, straight};
use ludwig_kernel::{Body, Draft, Join, Scene, Seen, Unseen, join, seen};
use ludwig_math::area::Span;
use ludwig_math::effort::Effort;
use ludwig_math::free::{Free, Way};
use ludwig_math::transform::{Frame, Transform};
use ludwig_math::vec::{Dir3, Point2, Point3, Vec2, Vec3};
use proptest::prelude::*;

const HERE: Transform = Transform::IDENTITY;

/// Seen along y from the front: x to the right and z up. What lies before `y` is cut away.
fn front(y: f64) -> Frame {
    Frame::new(Point3::new(0.0, y, 0.0), -Dir3::Y, Some(Dir3::X))
}

fn body(d: &Draft) -> Body {
    Body::new(d.clone()).unwrap()
}

/// A box from corner to corner.
fn block(x: [f64; 2], y: [f64; 2], z: [f64; 2]) -> Body {
    body(&prism(&rect(x[0], y[0], x[1], y[1]), &[], z[0], z[1] - z[0]))
}

fn look(bodies: &[&Body], at: &Frame) -> Vec<Seen> {
    let all: Vec<_> = bodies.iter().map(|b| (*b, HERE)).collect();
    seen(&all, at).unwrap()
}

/// Each line as its ends to a thousandth of a mm, the lower first, and whether it is hidden.
fn told(lines: &[Seen]) -> Vec<([i64; 4], bool)> {
    let mut all: Vec<_> = lines
        .iter()
        .map(|l| {
            let mut e = l.ends.map(|p| [p.x, p.y].map(|v| (v * 1000.0).round() as i64 / 1000));
            ludwig_math::sorted::sort_by(&mut e, Ord::cmp);
            ([e[0][0], e[0][1], e[1][0], e[1][1]], l.hidden)
        })
        .collect();
    ludwig_math::sorted::sort_by(&mut all, Ord::cmp);
    all
}

fn long(lines: &[Seen], hidden: bool) -> f64 {
    lines.iter().filter(|l| l.hidden == hidden && l.span == Span::Line).map(|l| l.ends[0].distance(l.ends[1])).sum()
}

#[test]
fn a_box_is_four_lines_and_hides_its_back() {
    let b = block([0.0, 40.0], [5.0, 25.0], [0.0, 30.0]);
    let all = look(&[&b], &front(0.0));
    let sides = [([0, 0, 0, 30], false), ([0, 0, 40, 0], false), ([0, 30, 40, 30], false), ([40, 0, 40, 30], false)];
    assert_eq!(told(&all), sides);
    // From the corner three upright edges are seen and the fourth is hidden behind the nearest.
    let way = Dir3::new(Vec3::new(1.0, -3.0, 0.0)).unwrap();
    let all = look(&[&b], &Frame::new(Point3::new(100.0, -300.0, 0.0), way, None));
    let upright =
        |hidden| all.iter().filter(|l| l.hidden == hidden && (l.ends[0].x - l.ends[1].x).abs() < 1e-9).count();
    // Of the four edges above and below, the far two lie behind the near two.
    assert_eq!((all.len(), upright(false), upright(true)), (3 + 1 + 2 + 2, 3, 1), "{:?}", told(&all));
}

#[test]
fn one_box_hides_a_part_of_another() {
    let near = block([10.0, 20.0], [0.0, 5.0], [0.0, 10.0]);
    let far = block([0.0, 40.0], [10.0, 20.0], [0.0, 30.0]);
    let all = look(&[&near, &far], &front(-1.0));
    let far: Vec<_> = all.iter().filter(|l| l.body == 1).cloned().collect();
    // Its foot is in line with the near one's, which is nearer and so the one drawn.
    let want = [
        ([0, 0, 0, 30], false),
        ([0, 0, 10, 0], false),
        ([0, 30, 40, 30], false),
        ([20, 0, 40, 0], false),
        ([40, 0, 40, 30], false),
    ];
    assert_eq!(told(&far), want);
    // Set higher, the near box hides nothing of the outline, and set over the edge a part of it.
    let raised = block([30.0, 50.0], [0.0, 5.0], [5.0, 10.0]);
    let two = look(&[&raised, &body(&prism(&rect(0.0, 10.0, 40.0, 20.0), &[], 0.0, 30.0))], &front(-1.0));
    let side: Vec<_> =
        two.iter().filter(|l| l.body == 1 && l.ends.iter().all(|p| (p.x - 40.0).abs() < 1e-9)).cloned().collect();
    assert_eq!(told(&side), [([40, 0, 40, 5], false), ([40, 5, 40, 10], true), ([40, 10, 40, 30], false)]);
}

#[test]
fn a_door_shows_the_wall_behind_it_through_it() {
    let wall =
        join(&block([0.0, 40.0], [0.0, 2.0], [0.0, 30.0]), &block([10.0, 20.0], [-1.0, 3.0], [-1.0, 21.0]), Join::Cut);
    let wall = wall.unwrap().body;
    let post = block([14.0, 16.0], [10.0, 12.0], [0.0, 25.0]);
    let all = look(&[&wall, &post], &front(-5.0));
    let post: Vec<_> = all.iter().filter(|l| l.body == 1).cloned().collect();
    let want = [
        ([14, 0, 14, 21], false),
        ([14, 0, 16, 0], false),
        ([14, 21, 14, 25], true),
        ([14, 25, 16, 25], true),
        ([16, 0, 16, 21], false),
        ([16, 21, 16, 25], true),
    ];
    assert_eq!(told(&post), want);
}

#[test]
fn a_column_is_its_outline_and_no_seam() {
    // The seams of the two halves lie at the sides or, turned, in front.
    for degrees in [0.0, 90.0, 37.0] {
        let turn = Transform::rotation(Point3::ORIGIN, Dir3::Z, degrees);
        let pin = body(&moved(round_prism(&circle(0.0, 0.0, 5.0), &[], 0.0, 30.0), &turn));
        let all = look(&[&pin], &front(-10.0));
        let mut upright: Vec<f64> =
            all.iter().filter(|l| (l.ends[0].x - l.ends[1].x).abs() < 1e-6).map(|l| l.ends[0].x).collect();
        ludwig_math::sorted::sort_by(&mut upright, f64::total_cmp);
        assert_eq!(upright.len(), 2, "{degrees}: {:?}", told(&all));
        assert!((upright[0] + 5.0).abs() < 1e-9 && (upright[1] - 5.0).abs() < 1e-9);
        assert!(all.iter().all(|l| !l.hidden), "{degrees}: {:?}", told(&all));
        assert!((long(&all, false) - 80.0).abs() < 1e-6, "{}", long(&all, false));
    }
}

#[test]
fn a_hole_seen_from_above_is_round_and_from_the_side_hidden() {
    let plate =
        body(&round_prism(&crate::rig::straight(&rect(0.0, 0.0, 40.0, 20.0)), &[circle(20.0, 10.0, 5.0)], 0.0, 8.0));
    let top = Frame::new(Point3::new(0.0, 0.0, 50.0), Dir3::Z, Some(Dir3::X));
    let all = look(&[&plate], &top);
    let round: Vec<_> = all.iter().filter(|l| l.span != Span::Line).collect();
    assert!(
        !round.is_empty()
            && round
                .iter()
                .all(|l| !l.hidden && matches!(l.span, Span::Arc { center, .. } if center == Point2::new(20.0, 10.0)))
    );
    assert_eq!(all.len(), 4 + round.len());
    let all = look(&[&plate], &front(-1.0));
    assert_eq!(told(&all).iter().filter(|l| l.1).map(|l| l.0).collect::<Vec<_>>(), [[15, 0, 15, 8], [25, 0, 25, 8]]);
}

/// A line says how far behind the plane of the view it lies, where that is one depth all along it.
#[test]
fn a_line_says_how_deep_it_lies() {
    let b = block([0.0, 40.0], [5.0, 25.0], [0.0, 30.0]);
    let depths = |lines: &[Seen]| lines.iter().map(|l| l.depth).collect::<Vec<_>>();
    assert_eq!(depths(&look(&[&b], &front(0.0))), [Some(-5.0); 4]);
    // From the corner the upright edges do, and what goes away from the eye says none.
    let way = Dir3::new(Vec3::new(1.0, -3.0, 0.0)).unwrap();
    for line in look(&[&b], &Frame::new(Point3::new(100.0, -300.0, 0.0), way, None)) {
        let upright = (line.ends[0].x - line.ends[1].x).abs() < 1e-9;
        assert_eq!(line.depth.is_some(), upright, "{line:?}");
        assert!(line.depth.is_none_or(|d| d < 0.0), "{line:?}");
    }
    // The outline of a column lies as deep as its middle, and its ends are as deep as they are round.
    let column = body(&round_prism(&circle(20.0, 10.0, 5.0), &[], 0.0, 8.0));
    let all = look(&[&column], &front(0.0));
    assert!(all.iter().any(|l| l.depth.is_some_and(|d| (d + 10.0).abs() < 1e-9)), "{all:?}");
    for line in all {
        let upright = (line.ends[0].x - line.ends[1].x).abs() < 1e-9;
        assert_eq!(line.depth.is_some(), upright, "{line:?}");
    }
}

#[test]
fn a_smooth_joint_is_no_line() {
    // A wall with a round end: straight sides running on into a half circle.
    let ring = vec![
        ((0.0, 0.0), ludwig_math::area::Span::Line),
        ((30.0, 0.0), arc(30.0, 5.0, true)),
        ((30.0, 10.0), ludwig_math::area::Span::Line),
        ((0.0, 10.0), ludwig_math::area::Span::Line),
    ];
    let wall = body(&round_prism(&ring, &[], 0.0, 20.0));
    let mut all = told(&look(&[&wall], &front(-1.0)));
    all.retain(|l| l.0[0] == l.0[2]);
    assert_eq!(all, [([0, 0, 0, 20], false), ([35, 0, 35, 20], false)]);
}

#[test]
fn what_lies_before_the_plane_is_cut_away() {
    let room =
        join(&block([0.0, 40.0], [0.0, 30.0], [0.0, 30.0]), &block([2.0, 38.0], [2.0, 28.0], [2.0, 28.0]), Join::Cut);
    let room = room.unwrap().body;
    let all = look(&[&room, &block([10.0, 12.0], [5.0, 6.0], [2.0, 9.0])], &front(15.0));
    // The back wall inside, and nothing of the post in front; the outline is the cut's own.
    let seen: Vec<_> = told(&all).into_iter().filter(|l| !l.1).map(|l| l.0).collect();
    assert_eq!(seen, Vec::<[i64; 4]>::new(), "the back corners lie behind the cut's inner line");
    let post = block([10.0, 12.0], [20.0, 21.0], [2.0, 9.0]);
    let all = look(&[&room, &post], &front(15.0));
    let seen: Vec<_> = told(&all).into_iter().filter(|l| !l.1).map(|l| l.0).collect();
    assert_eq!(seen, [[10, 2, 10, 9], [10, 9, 12, 9], [12, 2, 12, 9]]);
}

#[test]
fn a_corner_the_plane_just_touches_from_behind_is_no_line() {
    let b = block([0.0, 10.0], [0.0, 10.0], [0.0, 30.0]);
    let wall = block([-50.0, 50.0], [40.0, 45.0], [-10.0, 60.0]);
    let way = Dir3::new(Vec3::new(1.0, 1.0, 0.0)).unwrap();
    let side = Dir3::new(Vec3::new(1.0, -1.0, 0.0)).unwrap();
    // The upright lines of the box over its far corner, where the plane leaves this much of it.
    let corner = |rest: f64| {
        let at = Frame::new(Point3::new(10.0, 10.0, 0.0) - way * rest, -way, Some(side));
        let over = |l: &&Seen| l.body == 0 && l.ends.iter().all(|p| p.x.abs() < 1e-3);
        look(&[&b, &wall], &at).iter().filter(over).map(|l| l.hidden).collect::<Vec<_>>()
    };
    // Up to twice the width at which two lines are one, there is nothing to part.
    for rest in [-1e-3, -5e-6, 0.0, 5e-6, 2e-5, 9e-5] {
        assert_eq!(corner(rest), [], "{rest}");
    }
    // Where more of it is left, the cut hides the corner; of a whole box the near corner lies on the same line.
    for (rest, hidden) in [(2e-4, true), (1.0, true), (100.0, false)] {
        assert_eq!(corner(rest), [hidden], "{rest}");
    }
}

#[test]
fn a_leaning_round_part_is_seen_with_ellipses_for_its_ends() {
    let lean = Transform::rotation(Point3::ORIGIN, Dir3::X, 20.0);
    let pin = body(&round_prism(&circle(0.0, 0.0, 5.0), &[], 0.0, 30.0));
    let lines = seen(&[(&pin, lean)], &front(-50.0)).unwrap();
    let (sin, cos) = 20.0_f64.to_radians().sin_cos();
    close(long(&lines, false), 60.0 * cos);
    // The end that faces the eye is seen whole, half of the other lies behind the side.
    let oval = |hidden: bool| -> f64 {
        let own = |l: &&Seen| l.hidden == hidden;
        let one = |l: &Seen| match l.span {
            Span::Free { way: way @ Way::Ellipse { long, ratio, .. } } => {
                close(long.length(), 5.0);
                close(ratio, sin);
                Free::through(l.ends[0], way, l.ends[1]).length()
            }
            _ => 0.0,
        };
        lines.iter().filter(own).map(one).sum()
    };
    let half = Way::Ellipse { center: Point2::ORIGIN, long: Vec2::new(5.0, 0.0), ratio: sin, ccw: true };
    let whole = 2.0 * Free::through(Point2::new(5.0, 0.0), half, Point2::new(-5.0, 0.0)).length();
    close(oval(false), 1.5 * whole);
    close(oval(true), 0.5 * whole);
}

/// A stair of round treads from the side of its slope (X24): all its rims are ellipses, and each lies over most of the others.
#[test]
fn a_view_that_would_take_minutes_is_refused_at_once() {
    let tread = body(&round_prism(&circle(0.0, 0.0, 900.0), &[], 0.0, 40.0));
    let eye = Frame::new(Point3::new(0.0, -9_000.0, 0.0), Dir3::new(Vec3::new(0.3, -1.0, 0.7)).unwrap(), None);
    let stair = |n: u32| {
        let at = |i: u32| Transform::translation(Vec3::new(2.0 * f64::from(i), 0.0, 3.0 * f64::from(i)));
        seen(&(0..n).map(|i| (&tread, at(i))).collect::<Vec<_>>(), &eye)
    };
    assert!(stair(20).is_ok());
    let from = std::time::Instant::now();
    assert_eq!(stair(1_200), Err(Unseen::Much));
    assert!(from.elapsed().as_secs_f64() < 10.0, "{:?}", from.elapsed());
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-6, "{a} for {b}");
}

/// `cargo test --release -p ludwig-kernel --test kernel seen::a_building -- --ignored --nocapture`
#[test]
#[ignore = "a measurement"]
fn a_building_of_a_thousand_parts() {
    let slab = block([0.0, 40_000.0], [0.0, 20_000.0], [0.0, 300.0]);
    let wall = block([0.0, 3_000.0], [0.0, 200.0], [300.0, 3_000.0]);
    let pin = body(&round_prism(&circle(0.0, 0.0, 200.0), &[], 300.0, 2_700.0));
    let mut all = vec![];
    for floor in 0..10 {
        let at =
            |x: i32, y: i32| Transform::translation(Vec3::new(f64::from(x), f64::from(y), 3_000.0 * f64::from(floor)));
        all.push((&slab, at(0, 0)));
        all.extend((0..60).map(|i| (&wall, at(4_000 * (i % 10) + 377 * (i / 10), 3_000 * (i / 10) + 500))));
        all.extend((0..40).map(|i| (&pin, at(4_000 * (i % 10) + 250 + 291 * (i / 10), 5_000 * (i / 10) + 2_000))));
    }
    let from = std::time::Instant::now();
    let lines = seen(&all, &front(-1_000.0)).unwrap();
    let hidden = lines.iter().filter(|l| l.hidden).count();
    println!("{} parts: {} lines, {hidden} of them hidden, in {:?}", all.len(), lines.len(), from.elapsed());
}

/// Whether the line of sight through a place on the view, from a depth on, meets any of the boxes.
fn covered(boxes: &[[[f64; 2]; 3]], x: f64, z: f64, y: f64) -> bool {
    let within = |[a, b]: [f64; 2], v: f64| v > a && v < b;
    boxes.iter().any(|b| within(b[0], x) && within(b[2], z) && b[1][0] < y - 1e-6)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(300))]

    /// Boxes in whole numbers, so that sides line up and touch often: every visible line has a free side, every hidden one
    /// has none, no two lines lie on each other, and all that shows of every box is drawn.
    #[test]
    fn boxes_that_line_up(
        sizes in prop::collection::vec((0..8i8, 1..5i8, 0..8i8, 1..4i8, 0..6i8, 1..5i8), 1..7), quarter in 0..4u8,
    ) {
        let span = |a: i8, l: i8| [f64::from(a), f64::from(a + l)];
        let boxes: Vec<[[f64; 2]; 3]> = sizes.iter().map(|s| [span(s.0, s.1), span(s.2, s.3), span(s.4, s.5)]).collect();
        // The same model turned with the eye gives the same view.
        let turn = Transform::rotation(Point3::new(3.0, 4.0, 0.0), Dir3::Z, 90.0 * f64::from(quarter));
        let bodies: Vec<Body> = boxes.iter().map(|b| block(b[0], b[1], b[2])).collect();
        let all: Vec<_> = bodies.iter().map(|b| (b, turn)).collect();
        let at = front(-1.0);
        let eye = Frame::new(turn.apply_point(at.origin), turn.apply_dir(at.z()), Some(turn.apply_dir(at.x())));
        let lines = seen(&all, &eye).unwrap();
        for l in &lines {
            let b = boxes[l.body];
            // The line is the front of its box, or the back where nothing of the box itself is before it.
            let m = l.ends[0].lerp(l.ends[1], 0.4871);
            let d = l.ends[1] - l.ends[0];
            let w = d.perp() * (1e-3 / d.length());
            let sides = [m + w, m - w];
            let front = sides.map(|q| covered(&boxes, q.x, q.y, b[1][0]));
            prop_assert_eq!(front[0] && front[1], l.hidden, "{:?} of {:?}", l, &boxes);
            for o in lines.iter().filter(|o| !std::ptr::eq(*o, l)) {
                let e = o.ends[1] - o.ends[0];
                let t = (m - o.ends[0]).dot(e) / e.length_squared();
                let on = (0.0..=1.0).contains(&t) && o.ends[0].lerp(o.ends[1], t).distance(m) < 1e-6;
                prop_assert!(!on || d.cross(e).abs() > 1e-6, "{:?} lies on {:?}", l, o);
            }
        }
        // Every place on the front outline of each box that is not covered lies on a visible line.
        for b in &boxes {
            for (x, z, wx, wz) in [(b[0][0], 0.5 * (b[2][0] + b[2][1]) + 0.1, 1e-3, 0.0), (0.5 * (b[0][0] + b[0][1]) + 0.1, b[2][1], 0.0, 1e-3)] {
                if covered(&boxes, x - wx, z - wz, b[1][0]) && covered(&boxes, x + wx, z + wz, b[1][0]) {
                    continue;
                }
                let p = Point2::new(x, z);
                let there = |l: &Seen| {
                    let e = l.ends[1] - l.ends[0];
                    let t = (p - l.ends[0]).dot(e) / e.length_squared();
                    !l.hidden && (0.0..=1.0).contains(&t) && l.ends[0].lerp(l.ends[1], t).distance(p) < 1e-6
                };
                prop_assert!(lines.iter().any(there), "no line at {:?} of {:?}", p, &boxes);
            }
        }
    }
}

#[test]
fn a_small_change_finds_only_the_lines_over_it_again() {
    let wall = block([0.0, 900.0], [0.0, 200.0], [0.0, 3_000.0]);
    let row = |n: u32| (n, &wall, Transform::translation(Vec3::new(1_000.0 * f64::from(n), 0.0, 0.0)));
    let mut all: Vec<_> = (0..100).map(row).collect();
    let mut scene = Scene::new(&front(-1_000.0));
    let first = scene.look(&all).unwrap();
    assert_eq!((first.len(), scene.anew()), (400, 100 * 8), "each edge of each wall that is no point from here");
    assert_eq!((scene.look(&all).unwrap(), scene.anew()), (first, 0), "nothing has changed");
    // One is taken out: nothing else lies where it stood.
    let gone = all.remove(40);
    assert_eq!((scene.look(&all).unwrap().len(), scene.anew()), (396, 0));
    // Put before two others, it hides a part of both. The upright edge of each that is not behind it stays as it was.
    all.push((1_000, gone.1, Transform::translation(Vec3::new(10_500.0, -500.0, 0.0))));
    let lines = scene.look(&all).unwrap();
    assert_eq!(scene.anew(), 8 + 2 * 6);
    assert_eq!(lines, seen(&all.iter().map(|(_, b, at)| (*b, *at)).collect::<Vec<_>>(), &front(-1_000.0)).unwrap());
}

/// What stands behind glass is seen through it. Glass that is cut hides what is behind the cut, as any body.
#[test]
fn a_clear_body_hides_nothing_but_where_it_is_cut() {
    let (pane, wall) = (block([0.0, 4.0], [2.0, 2.1], [0.0, 3.0]), block([1.0, 2.0], [5.0, 6.0], [1.0, 2.0]));
    let clear = |key: (u8, bool)| key.1;
    let all = |glass: bool| [((0, glass), &pane, HERE), ((1, false), &wall, HERE)];
    let mut scene = Scene::new(&front(0.0));
    let of_wall = |lines: &[Seen], hidden| lines.iter().filter(|l| l.body == 1 && l.hidden == hidden).count();
    let shut = scene.look_through(&all(false), clear).unwrap();
    assert_eq!((of_wall(&shut, false), of_wall(&shut, true)), (0, 4));
    let open = scene.look_through(&all(true), clear).unwrap();
    assert_eq!((of_wall(&open, false), of_wall(&open, true)), (4, 0), "found again when it became glass");
    assert_eq!(Scene::new(&front(0.0)).look_through(&all(true), clear).unwrap(), open);
    assert_eq!(scene.look_through(&all(false), clear).unwrap(), shut);

    // From the back the wall stands before the glass, whose lines run round it.
    let back = Frame::new(Point3::new(0.0, 10.0, 0.0), Dir3::Y, Some(-Dir3::X));
    let lines = Scene::new(&back).look_through(&all(true), clear).unwrap();
    assert!(lines.iter().all(|l| !l.hidden) && lines.len() == 8, "{lines:?}");
    let cut = Scene::new(&front(2.05)).look_through(&all(true), clear).unwrap();
    assert_eq!((of_wall(&cut, false), of_wall(&cut, true)), (0, 4));
}

/// A wide floor reaches past an edge that moves a little: of all that stands on it and hangs under it only what lies at that
/// edge is found again.
#[test]
fn a_moved_edge_is_looked_at_and_not_the_whole_body() {
    let floor = |wide: f64| block([0.0, wide], [0.0, 9_000.0], [0.0, 200.0]);
    let (before, after) = (floor(40_000.0), floor(40_010.0));
    let post = block([0.0, 100.0], [0.0, 100.0], [-500.0, 900.0]);
    let at = |i: u32| Vec3::new(1_000.0 + 1_000.0 * f64::from(i % 38), 1_000.0 * f64::from(1 + i / 38), 0.0);
    let posts = (0..38 * 8).map(|i| (2 + i, &post, Transform::translation(at(i))));
    let mut all: Vec<_> = std::iter::once((0, &before, HERE)).chain(posts).collect();
    let above = Frame::new(Point3::new(0.0, 0.0, 700.0), Dir3::Z, Some(Dir3::X));
    let mut scene = Scene::new(&above);
    scene.look(&all).unwrap();
    all[0] = (1, &after, HERE);
    let lines = scene.look(&all).unwrap();
    assert_eq!(lines, seen(&all.iter().map(|(_, b, at)| (*b, *at)).collect::<Vec<_>>(), &above).unwrap());
    assert_eq!(scene.anew(), 8, "the edges of the floor alone, above and below");
}

/// From the front the same edge is a face that comes nearer. What stands before it or far behind it, and crosses no edge of
/// it, is seen as before.
#[test]
fn a_face_that_comes_nearer_hides_no_more_than_it_did() {
    let wall = |front: f64| block([0.0, 40_000.0], [front, 5_000.0], [0.0, 3_000.0]);
    let (before, after) = (wall(1_010.0), wall(1_000.0));
    let post = block([0.0, 100.0], [0.0, 100.0], [100.0, 2_900.0]);
    let at = |i: u32| Vec3::new(1_000.0 + 1_000.0 * f64::from(i % 38), 700.0 + 8_000.0 * f64::from(i / 38), 0.0);
    let posts = (0..38 * 2).map(|i| (3 + i, &post, Transform::translation(at(i))));
    let mut all: Vec<_> = std::iter::once((0, &before, HERE)).chain(posts).collect();
    // One reaches from the old place of the face to before the new one.
    let nose = block([500.0, 600.0], [1_005.0, 1_300.0], [500.0, 600.0]);
    all.push((2, &nose, HERE));
    let mut scene = Scene::new(&front(0.0));
    scene.look(&all).unwrap();
    all[0] = (1, &after, HERE);
    let lines = scene.look(&all).unwrap();
    assert_eq!(lines, seen(&all.iter().map(|(_, b, at)| (*b, *at)).collect::<Vec<_>>(), &front(0.0)).unwrap());
    assert_eq!(scene.anew(), 8 + 4, "the wall, and the front of the one that was before it and is in it now");
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    /// Shapes that change where they stand: a floor with a hole, square or round, that may close and open, a wall on it that
    /// grows, a column that gets thicker, a beam under it. Looked at again, a view is equal to the bit to a first look.
    #[test]
    fn a_view_of_shapes_that_change_is_the_view(
        steps in prop::collection::vec((0..7usize, 0..6u8), 1..12), aside in 0..5u8,
    ) {
        // From above, from the front, from a corner, from the front a little from above, and from the side.
        let way = [[0.0, 0.0, 1.0], [0.0, -1.0, 0.0], [1.0, -3.0, 0.0], [0.0, -2.0, 1.0], [-1.0, 0.0, 0.0]];
        let [x, y, z] = way[usize::from(aside)];
        let view = Frame::new(Point3::new(4.0, 2.5, 2.5), Dir3::new(Vec3::new(x, y, z)).unwrap(), None);
        let mut scene = Scene::new(&view);
        let mut by = [0u8; 7];
        for (which, to) in std::iter::once((0, 0)).chain(steps) {
            by[which] = to;
            let [wide, hole, deep, tall, thick, low, corner] = by.map(|n| 0.5 * f64::from(n));
            let holes = match by[1] {
                0 => vec![],
                1 | 2 => vec![circle(3.0, 2.0, 0.5 + 0.25 * hole)],
                3 => vec![straight(&rect(2.0, 1.0, 3.5, 3.0)), circle(6.0, 2.0, 0.5)],
                _ => vec![straight(&rect(2.0, 1.0, 3.0 + 0.5 * hole, 3.0))],
            };
            let outline = match by[6] {
                0 | 1 => rect(0.0, 0.0, 8.0 + wide, 4.0 + deep),
                _ => vec![(0.0, 0.0), (8.0 + wide, 0.0), (8.0 + wide, 3.5), (7.0 + 0.25 * corner, 4.0 + deep), (0.0, 4.0 + deep)],
            };
            let bodies = [
                (0, [by[0], by[1], by[2], by[6]], body(&round_prism(&straight(&outline), &holes, 0.0, 1.0))),
                (1, [by[3], 0, 0, 0], block([1.0, 5.0], [0.5, 1.0], [1.0, 2.0 + tall])),
                (2, [by[4], 0, 0, 0], body(&round_prism(&circle(6.0, 2.0, 0.25 + 0.25 * thick), &[], 1.0, 3.0))),
                (3, [by[5], 0, 0, 0], block([0.5, 7.5], [1.5, 2.5], [-1.0 - low, 0.0])),
            ];
            let all: Vec<_> = bodies.iter().map(|(n, by, b)| ((*n, *by), b, HERE)).collect();
            let plain: Vec<_> = bodies.iter().map(|(_, _, b)| (b, HERE)).collect();
            prop_assert_eq!(scene.look(&all), seen(&plain, &view));
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    /// Boxes and columns that come, go, move and change places, a few at a time: looked at again, a view is equal to the bit
    /// to one that is looked at for the first time, lines, order and all. The plane cuts some of them.
    #[test]
    fn a_view_looked_at_again_is_the_view(
        steps in prop::collection::vec((0..9usize, 0..4u8, (0..8i8, 0..8i8, 0..6i8), 0..5usize), 1..10), aside in 0..3u8,
    ) {
        let kinds = [
            block([0.0, 2.0], [0.0, 2.0], [0.0, 3.0]),
            block([0.0, 6.0], [0.0, 1.0], [0.0, 1.0]),
            block([0.0, 1.0], [0.0, 5.0], [0.0, 4.0]),
            body(&round_prism(&circle(0.0, 0.0, 1.0), &[], 0.0, 4.0)),
            body(&round_prism(&circle(0.0, 0.0, 2.0), &[circle(0.0, 0.0, 1.5)], 1.0, 1.0)),
        ];
        // From the front, from a corner, and from the front a little from above.
        let way = [Vec3::new(0.0, -1.0, 0.0), Vec3::new(1.0, -3.0, 0.0), Vec3::new(0.0, -2.0, 1.0)][usize::from(aside)];
        let view = Frame::new(Point3::new(0.0, 1.5, 0.0), Dir3::new(way).unwrap(), None);
        let mut scene = Scene::new(&view);
        type Key = (usize, [i8; 3]);
        let mut all: Vec<(Key, &Body, Transform)> = vec![];
        for (place, what, (x, y, z), kind) in steps {
            let at = Transform::translation(Vec3::new(f64::from(x), f64::from(y), f64::from(z)));
            let one = ((kind, [x, y, z]), &kinds[kind], at);
            let n = place.min(all.len());
            match what {
                0 if n < all.len() => drop(all.remove(n)),
                1 if n < all.len() => all[n] = one,
                2 if n < all.len() => {
                    let moved = all.remove(n);
                    all.push(moved);
                }
                _ => all.insert(n, one),
            }
            let plain: Vec<_> = all.iter().map(|(_, b, at)| (*b, *at)).collect();
            prop_assert_eq!(scene.look(&all), seen(&plain, &view));
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    /// With little work in one go a view is found in several, and some of its bodies may be others before it is done: what it says then is equal
    /// to the bit to a first look in one go.
    #[test]
    fn a_view_found_a_part_at_a_time_is_the_view(
        steps in prop::collection::vec((0..20usize, (0..12i8, 0..6i8, 0..6i8), 0..3usize, 0..6usize), 1..10), work in 1..4_000u32,
    ) {
        let kinds = [
            block([0.0, 2.0], [0.0, 2.0], [0.0, 3.0]),
            block([0.0, 6.0], [0.0, 1.0], [0.0, 1.0]),
            body(&round_prism(&circle(0.0, 0.0, 1.0), &[], 0.0, 4.0)),
        ];
        let view = Frame::new(Point3::new(0.0, 1.5, 0.0), Dir3::new(Vec3::new(1.0, -3.0, 0.5)).unwrap(), None);
        let at = |[x, y, z]: [i8; 3]| Transform::translation(Vec3::new(f64::from(x), f64::from(y), f64::from(z)));
        let mut scene = Scene::new(&view);
        let mut all: Vec<(_, &Body, _)> =
            (0..20).map(|n| (n % 3, [n as i8, (n % 5) as i8, 0])).map(|key| (key, &kinds[key.0], at(key.1))).collect();
        let no = |_| false;
        for (place, (x, y, z), kind, goes) in steps {
            all[place] = ((kind, [x, y, z]), &kinds[kind], at([x, y, z]));
            let plain: Vec<_> = all.iter().map(|(_, b, at)| (*b, *at)).collect();
            // Not all of them are gone through to the end.
            let some = (0..goes).find_map(|_| scene.look_on(&all, no, &mut Effort::of(work)).unwrap());
            prop_assert!(some.is_none_or(|some| some == seen(&plain, &view).unwrap()));
        }
        let plain: Vec<_> = all.iter().map(|(_, b, at)| (*b, *at)).collect();
        let (mut goes, mut lines) = (0, None);
        while lines.is_none() {
            (goes, lines) = (goes + 1, scene.look_on(&all, no, &mut Effort::of(work)).unwrap());
            prop_assert!(goes < 1_000, "each go does something");
        }
        prop_assert_eq!(lines, Some(seen(&plain, &view).unwrap()));
        prop_assert_eq!(scene.look_on(&all, no, &mut Effort::of(1)).unwrap(), Some(seen(&plain, &view).unwrap()), "done is done");
    }
}
