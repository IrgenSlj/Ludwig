//! Scissors through paper (PLAN A2): the pieces have the paper's whole area, and each point of it lies in one of them.

use ludwig_math::area::{polygon_area, winding};
use ludwig_math::vec::Point2;
use ludwig_plane::snip::{Ring, line, outline, snip};
use proptest::prelude::*;

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn ring(points: &[(f64, f64)]) -> Ring {
    points.iter().map(|&(x, y)| (p(x, y), false)).collect()
}

fn points(ring: &Ring) -> Vec<Point2> {
    ring.iter().map(|c| c.0).collect()
}

fn area(piece: &[Ring]) -> f64 {
    piece.iter().map(|r| polygon_area(&points(r))).sum()
}

fn has(piece: &[Ring], q: Point2) -> bool {
    piece.iter().filter(|r| winding(&points(r), q).is_some_and(|n| n != 0)).count() % 2 == 1
}

fn square() -> Ring {
    ring(&[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)])
}

/// The square with a square window in its middle.
fn frame() -> Vec<Ring> {
    vec![square(), ring(&[(4.0, 4.0), (4.0, 6.0), (6.0, 6.0), (6.0, 4.0)])]
}

fn areas(pieces: &[Vec<Ring>]) -> Vec<f64> {
    pieces.iter().map(|x| (area(x) * 1e6).round() / 1e6).collect()
}

#[test]
fn a_line_right_across_makes_two() {
    let two = snip(&[square()], &[p(3.0, -1.0), p(3.0, 11.0)], false, true);
    assert_eq!(areas(&two), [70.0, 30.0], "the larger first");
    // The new edge is torn on both, and no other.
    for piece in &two {
        assert_eq!(piece.len(), 1);
        let torn: Vec<_> =
            (0..4).filter(|&i| piece[0][i].1).map(|i| [piece[0][i].0, piece[0][(i + 1) % 4].0]).collect();
        assert_eq!(torn.len(), 1);
        assert!(torn[0].iter().all(|q| q.x == 3.0), "{torn:?}");
    }
}

#[test]
fn a_line_that_stops_inside_cuts_nothing() {
    for to in [p(3.0, 9.0), p(-4.0, -1.0)] {
        assert!(snip(&[square()], &[p(3.0, -1.0), to], false, false).is_empty());
    }
    // Into the window and no further leaves one piece.
    assert!(snip(&frame(), &[p(5.0, -1.0), p(5.0, 5.0)], false, false).is_empty());
}

#[test]
fn a_frame_cut_through_its_window_falls_in_two() {
    let two = snip(&frame(), &[p(5.0, -1.0), p(5.0, 11.0)], false, false);
    assert_eq!(areas(&two), [48.0, 48.0]);
    assert!(two.iter().all(|x| x.len() == 1), "neither has a window left");
    // Beside the window, the larger piece keeps it.
    let two = snip(&frame(), &[p(2.0, -1.0), p(2.0, 11.0)], false, false);
    assert_eq!(areas(&two), [76.0, 20.0]);
    assert_eq!([two[0].len(), two[1].len()], [2, 1]);
}

#[test]
fn a_line_in_and_out_makes_as_many_as_it_should() {
    let zigzag = [p(2.0, -1.0), p(2.0, 11.0), p(5.0, 11.0), p(5.0, -1.0), p(8.0, -1.0), p(8.0, 11.0)];
    assert_eq!(areas(&snip(&[square()], &zigzag, false, false)), [30.0, 30.0, 20.0, 20.0]);
}

#[test]
fn a_closed_line_cuts_a_window_out() {
    let hole = [p(3.0, 3.0), p(7.0, 3.0), p(7.0, 7.0), p(3.0, 7.0)];
    let two = snip(&[square()], &hole, true, false);
    assert_eq!(areas(&two), [84.0, 16.0]);
    assert_eq!(two[0].len(), 2);
    // Round the window that is there, the disc keeps it.
    let two = snip(&frame(), &hole, true, false);
    assert_eq!(areas(&two), [84.0, 12.0]);
    assert_eq!(two[1].len(), 2);
    // Over the edge, it bites; begun inside or outside, the same.
    let bite = [p(8.0, 3.0), p(12.0, 3.0), p(12.0, 7.0), p(8.0, 7.0)];
    for turn in 0..4 {
        let mut line = bite;
        line.rotate_left(turn);
        assert_eq!(areas(&snip(&[square()], &line, true, false)), [92.0, 8.0]);
    }
}

/// A closed line whose one edge leaves the paper over a notch and comes back: the way round is all the others.
#[test]
fn a_closed_line_out_and_in_on_one_edge() {
    let u =
        ring(&[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (6.0, 10.0), (6.0, 5.0), (4.0, 5.0), (4.0, 10.0), (0.0, 10.0)]);
    let round = [p(1.0, 1.0), p(9.0, 1.0), p(9.0, 7.0), p(1.0, 7.0)];
    for turn in 0..4 {
        let mut line = round;
        line.rotate_left(turn);
        assert_eq!(areas(&snip(std::slice::from_ref(&u), &line, true, false)), [46.0, 44.0]);
    }
}

#[test]
fn a_line_through_corners_and_along_an_edge_is_safe() {
    assert_eq!(areas(&snip(&[square()], &[p(-1.0, -1.0), p(11.0, 11.0)], false, false)), [50.0, 50.0]);
    for along in [[p(-1.0, 0.0), p(11.0, 0.0)], [p(-1.0, 10.0), p(11.0, 10.0)], [p(11.0, 10.0), p(-1.0, 10.0)]] {
        assert!(snip(&[square()], &along, false, false).is_empty(), "{along:?}");
    }
}

#[test]
fn a_hand_that_crosses_its_own_line_is_put_right() {
    // The ends of an outline cross: what falls out is the loop, counter-clockwise, without the tails.
    let drawn = [p(-1.0, 0.0), p(10.0, 0.0), p(10.0, 10.0), p(0.0, 10.0), p(0.0, -1.0)];
    let out = outline(&drawn).unwrap();
    assert_eq!((polygon_area(&out), out.len()), (100.0, 4));
    let mut back = drawn;
    back.reverse();
    assert_eq!(polygon_area(&outline(&back).unwrap()), 100.0);
    assert!(outline(&[p(0.0, 0.0), p(5.0, 0.0), p(9.0, 0.0)]).is_none(), "nothing in it");
    // A small knot in a long line goes; a line that comes round to itself is a closed one.
    let knot = [p(0.0, 0.0), p(50.0, 0.0), p(51.0, 1.0), p(49.0, 1.0), p(51.0, -1.0), p(100.0, 0.0)];
    let (open, closed) = line(&knot, 0.5);
    assert!(!closed && open.first() == Some(&knot[0]) && open.last() == Some(&knot[5]));
    let round = [p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0), p(0.0, 10.0), p(0.0, 0.3)];
    assert!(line(&round, 0.5).1);
    assert!(!line(&round, 0.1).1);
}

/// A star-shaped paper about the origin, now and then with a window in it.
fn paper() -> impl Strategy<Value = Vec<Ring>> {
    let round = |radii: Vec<f64>, k: f64, way: f64| -> Ring {
        let n = radii.len() as f64;
        let at = |(i, r): (usize, f64)| {
            let a = way * std::f64::consts::TAU * i as f64 / n;
            (p(k * r * a.cos(), k * r * a.sin()), false)
        };
        radii.into_iter().enumerate().map(at).collect()
    };
    (prop::collection::vec(2.5..10.0f64, 5..30), prop::option::of(prop::collection::vec(4.0..10.0f64, 5..12))).prop_map(
        move |(outer, hole)| {
            let hole = hole.map(|h| round(h, 0.25, -1.0));
            [Some(round(outer, 1.0, 1.0)), hole].into_iter().flatten().collect()
        },
    )
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(400))]

    #[test]
    fn the_pieces_are_the_paper(
        rings in paper(),
        drawn in prop::collection::vec((-12.0..12.0f64, -12.0..12.0f64), 2..14),
        spots in prop::collection::vec((-10.0..10.0f64, -10.0..10.0f64), 40),
        near in prop::sample::select(vec![0.0, 40.0]),
    ) {
        let drawn: Vec<Point2> = drawn.into_iter().map(|(x, y)| p(x, y)).collect();
        let (cut, closed) = line(&drawn, near);
        let pieces = snip(&rings, &cut, closed, true);
        prop_assert!(pieces.len() != 1);
        if pieces.is_empty() {
            return Ok(());
        }
        let total: f64 = pieces.iter().map(|x| area(x)).sum();
        prop_assert!((total - area(&rings)).abs() < 1e-9 * area(&rings));
        for piece in &pieces {
            prop_assert!(area(piece) > 0.0 && polygon_area(&points(&piece[0])) > 0.0);
        }
        for (x, y) in spots {
            let q = p(x, y);
            let on = pieces.iter().filter(|x| has(x, q)).count();
            prop_assert_eq!(on, usize::from(has(&rings, q)), "{:?}", q);
        }
    }
}
