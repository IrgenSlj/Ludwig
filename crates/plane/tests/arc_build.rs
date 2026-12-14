use ludwig_math::tol::{EXTENT, Tol};
use ludwig_math::vec::Point2;
use ludwig_plane::build::{Side, arc_radius, arc_through, circle_through};
use ludwig_plane::curve::{Arc, Curve, Refusal};
use std::f64::consts::PI;

const TOL: Tol = Tol::RESOLUTION;

#[test]
fn the_middle_witness_selects_short_or_long_sweep_and_reversal() {
    let a = Point2::new(5.0, 0.0);
    let b = Point2::new(0.0, 5.0);
    let short = arc_through(a, Point2::new(3.0, 4.0), b, TOL).unwrap();
    let long = arc_through(a, Point2::new(0.0, -5.0), b, TOL).unwrap();
    assert!((short.sweep() - PI / 2.0).abs() <= 1e-14);
    assert!((long.sweep() + 3.0 * PI / 2.0).abs() <= 1e-14);
    assert_eq!((short.start(), short.end()), (a, b));
    assert_eq!((long.start(), long.end()), (a, b));
    assert_eq!(long.reversed(), arc_through(b, Point2::new(0.0, -5.0), a, TOL).unwrap());
    assert_eq!(Arc::new(Point2::ORIGIN, a, b, true, TOL), Ok(short));
}

#[test]
fn an_arc_may_fit_close_to_the_boundary_even_when_its_full_circle_does_not() {
    let a = Point2::new(EXTENT - 1.0, 5.0);
    let b = Point2::new(EXTENT - 6.0, 0.0);
    let c = Point2::new(EXTENT - 1.0, -5.0);
    let arc = arc_through(a, b, c, TOL).unwrap();
    assert_eq!(arc.center(), Point2::new(EXTENT - 1.0, 0.0));
    assert_eq!(circle_through([a, b, c], TOL), Err(Refusal::OutOfSpace));
}

#[test]
fn radius_chooses_the_minor_arc_on_either_side_or_an_exact_half_turn() {
    let a = Point2::new(9000000.0 - 3.0, -9000000.0);
    let b = Point2::new(9000000.0 + 3.0, -9000000.0);
    for (side, sign) in [(Side::Left, 1.0), (Side::Right, -1.0)] {
        let arc = arc_radius(a, b, 5.0, side, TOL).unwrap();
        assert_eq!(arc.radius(), 5.0);
        assert_eq!(arc.at(0.5), Point2::new(9000000.0, -9000000.0 + sign));
        assert_eq!(arc.ccw(), side == Side::Right);
        let half = arc_radius(a, b, 3.0, side, TOL).unwrap();
        assert_eq!(half.sweep().abs(), PI);
        assert_eq!(half.at(0.5), Point2::new(9000000.0, -9000000.0 + sign * 3.0));
    }
}

#[test]
fn a_shallow_arc_reaches_its_witness_and_impossible_arcs_are_refused() {
    let a = Point2::new(-1.0, 0.0);
    let b = Point2::new(0.0, 1e-6);
    let c = Point2::new(1.0, 0.0);
    let arc = arc_through(a, b, c, TOL).unwrap();
    assert!(arc.sweep().abs() < 1e-4);
    assert!(Curve::Arc(arc).point_on(b, TOL).is_some());
    assert_eq!(arc_through(a, Point2::ORIGIN, c, TOL), Err(Refusal::Degenerate));
    assert_eq!(arc_radius(a, c, 0.5, Side::Left, TOL), Err(Refusal::OffCircle));
    assert_eq!(arc_radius(a, a, 1.0, Side::Left, TOL), Err(Refusal::Degenerate));
    assert_eq!(arc_radius(a, c, f64::INFINITY, Side::Left, TOL), Err(Refusal::OutOfSpace));
}
