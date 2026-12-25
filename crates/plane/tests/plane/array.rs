//! M10.1 and 10.2: every copy where its own product or quotient puts it, quarter turns to the bit.

use ludwig_math::tol::Tol;
use ludwig_math::vec::{Point2, Vec2};
use ludwig_plane::array::{Fault, MOST, climb, grid, ring, spiral};
use ludwig_plane::place::Motion;
use proptest::prelude::*;

const T: Tol = Tol::RESOLUTION;

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn places(motions: &[Motion], of: Point2) -> Vec<Point2> {
    motions.iter().map(|m| m.point(of)).collect()
}

#[test]
fn a_grid_fills_its_rows_and_a_single_row_follows_its_spacing() {
    let cells = places(&grid(3, 2, Vec2::new(1200.0, -900.0), T).unwrap(), p(1.0, 2.0));
    assert_eq!(cells, [p(1201.0, 2.0), p(2401.0, 2.0), p(1.0, -898.0), p(1201.0, -898.0), p(2401.0, -898.0)]);
    let slanted = [p(3.0, 4.0), p(6.0, 8.0), p(9.0, 12.0)];
    for (columns, rows) in [(4, 1), (1, 4)] {
        assert_eq!(places(&grid(columns, rows, Vec2::new(3.0, 4.0), T).unwrap(), Point2::ORIGIN), slanted);
    }
    // Ten times 0.1 is one product, not a sum of ten steps that ends at 0.999….
    assert_eq!(places(&grid(11, 1, Vec2::new(0.1, 0.0), T).unwrap(), Point2::ORIGIN)[9], p(1.0, 0.0));
}

#[test]
fn a_ring_shares_a_full_turn_and_ends_a_part_turn_at_its_angle() {
    let c = p(100.0, 50.0);
    // Of eight round a full turn, every second is a quarter turn: exact to the bit.
    let eight = places(&ring(c, 8, 360.0).unwrap(), p(110.0, 53.0));
    assert_eq!([eight[1], eight[3], eight[5]], [p(97.0, 60.0), p(90.0, 47.0), p(103.0, 40.0)]);
    let clockwise = places(&ring(c, 4, -360.0).unwrap(), p(110.0, 53.0));
    assert_eq!(clockwise, [p(103.0, 40.0), p(90.0, 47.0), p(97.0, 60.0)]);
    let quarter = places(&ring(c, 4, 90.0).unwrap(), p(110.0, 50.0));
    assert_eq!(quarter[2], p(100.0, 60.0));
    let half = 0.75f64.sqrt() * 10.0;
    assert!(quarter[0].distance(p(100.0 + half, 55.0)) < 1e-13 && quarter[1].distance(p(105.0, 50.0 + half)) < 1e-13);
}

#[test]
fn places_that_rise_may_stand_over_each_other_and_go_round_more_than_once() {
    assert_eq!(places(&climb(1, 4, Vec2::ZERO).unwrap(), p(1.0, 2.0)), [p(1.0, 2.0); 3]);
    assert_eq!(climb(5, 1, Vec2::new(3.0, 4.0)), grid(5, 1, Vec2::new(3.0, 4.0), T));
    assert_eq!(climb(2, 2, Vec2::new(3.0, 4.0)), Err(Fault::Rising));
    assert_eq!(climb(3, 1, Vec2::new(f64::NAN, 0.0)), Err(Fault::Together));
    let (c, from) = (p(100.0, 50.0), p(110.0, 53.0));
    // Two whole turns are shared evenly: every second of eight is half a turn on. A turn and a half ends there.
    let twice = places(&spiral(c, 8, 720.0).unwrap(), from);
    assert_eq!([twice[0], twice[1], twice[3], twice[6]], [p(97.0, 60.0), p(90.0, 47.0), from, p(103.0, 40.0)]);
    assert_eq!(places(&spiral(c, 7, 540.0).unwrap(), from)[5], p(90.0, 47.0));
    assert_eq!(places(&spiral(c, 3, 0.0).unwrap(), from), [from; 2]);
    assert_eq!(spiral(c, 16, 360.0), ring(c, 16, 360.0));
    assert_eq!((spiral(c, 1, 90.0), spiral(c, 3, f64::NAN)), (Err(Fault::Alone), Err(Fault::Turn)));
}

#[test]
fn numbers_that_make_no_array_are_refused_by_name() {
    let one = Vec2::new(1.0, 1.0);
    for (columns, rows) in [(0, 0), (1, 1), (0, 5)] {
        assert_eq!(grid(columns, rows, one, T), Err(Fault::Alone));
    }
    assert_eq!(grid(101, 100, one, T), Err(Fault::Many));
    assert_eq!(grid(u32::MAX, u32::MAX, one, T), Err(Fault::Many));
    assert_eq!(grid(MOST as u32 + 1, 1, one, T).unwrap().len(), MOST);
    for flat in [Vec2::new(5.0, 0.0), Vec2::new(0.0, 5.0), Vec2::new(f64::NAN, 5.0)] {
        assert_eq!(grid(2, 2, flat, T), Err(Fault::Together));
    }
    assert_eq!(grid(3, 1, Vec2::ZERO, T), Err(Fault::Together));
    assert_eq!(ring(Point2::ORIGIN, 1, 360.0), Err(Fault::Alone));
    assert_eq!(ring(Point2::ORIGIN, 3, 0.0), Err(Fault::Together));
    for turn in [f64::NAN, f64::INFINITY, 360.5, -400.0] {
        assert_eq!(ring(Point2::ORIGIN, 3, turn), Err(Fault::Turn));
    }
}

proptest! {
    /// Round any centre, copies keep their distance from it, neighbours stand equally far apart, and clockwise is the
    /// mirror image of counter-clockwise.
    #[test]
    fn a_ring_is_even(
        x in -1e6..1e6f64, y in -1e6..1e6f64, r in 1.0..1e5f64, n in 2u32..60, degrees in prop_oneof![Just(360.0), 1.0..359.0f64],
    ) {
        let (c, of) = (p(x, y), p(x + r, y));
        let mut all = vec![of];
        all.extend(places(&ring(c, n, degrees).unwrap(), of));
        let step = all[0].distance(all[1]);
        for pair in all.windows(2) {
            prop_assert!((pair[0].distance(pair[1]) - step).abs() < 1e-8);
        }
        for (a, b) in all[1..].iter().zip(places(&ring(c, n, -degrees).unwrap(), of)) {
            prop_assert!((a.distance(c) - r).abs() < 1e-8);
            prop_assert!((a.x - b.x).abs() < 1e-8 && (a.y - c.y + b.y - c.y).abs() < 1e-8);
        }
    }
}
