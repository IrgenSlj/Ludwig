use ludwig_math::tol::{EXTENT, Tol};
use ludwig_math::vec::{Point2, Vec2};
use ludwig_plane::build::{circle_diameter, circle_path, circle_through};
use ludwig_plane::curve::{Circle, Curve, Refusal};
use ludwig_plane::path::Path;
use std::f64::consts::TAU;

const TOL: Tol = Tol::RESOLUTION;
const ORIGIN: Point2 = Point2::ORIGIN;

#[test]
fn the_three_constructions_agree_on_a_known_circle() {
    let c = Point2::new(-7.0, 3.0);
    let r = 5.0;
    let east = c + Vec2::new(r, 0.0);
    let west = c - Vec2::new(r, 0.0);
    let bottom = c - Vec2::new(0.0, r);
    let expected = Circle::new(c, r, TOL).unwrap();
    assert_eq!(circle_diameter(east, west, TOL), Ok(expected));
    assert_eq!(circle_diameter(west, east, TOL), Ok(expected));
    assert_eq!(circle_through([east, bottom, west], TOL), Ok(expected));
}

#[test]
fn the_circumcircle_uses_local_coordinates_and_has_stable_permutations() {
    for center in [ORIGIN, Point2::new(9_000_000.0, -9_000_000.0)] {
        for k in [0.125, 1.0, 128.0] {
            let [a, b, c] = [(5.0, 0.0), (-3.0, 4.0), (0.0, -5.0)].map(|(x, y)| center + Vec2::new(x, y) * k);
            let want = Circle::new(center, 5.0 * k, TOL).unwrap();
            for points in [[a, b, c], [a, c, b], [b, a, c], [b, c, a], [c, a, b], [c, b, a]] {
                assert_eq!(circle_through(points, TOL), Ok(want));
            }
        }
    }
}

#[test]
fn a_shallow_but_resolved_arc_yields_its_large_circle() {
    let a = Point2::new(-1.0, 0.0);
    let b = Point2::new(0.0, 1e-6);
    let c = Point2::new(1.0, 0.0);
    let got = circle_through([a, b, c], TOL).unwrap();
    let radius = (1.0 + b.y * b.y) / (2.0 * b.y);
    assert!((got.radius() - radius).abs() < TOL.mm());
    assert!(got.center().distance(Point2::new(0.0, b.y - radius)) < TOL.mm());
}

#[test]
fn refuses_collinearity_coincident_points_and_circles_beyond_model_space() {
    let a = Point2::new(-1.0, 0.0);
    let b = Point2::new(1.0, 0.0);
    assert_eq!(circle_through([a, ORIGIN, b], TOL), Err(Refusal::Degenerate));
    assert_eq!(circle_through([a, a, b], TOL), Err(Refusal::Degenerate));
    assert_eq!(circle_diameter(a, a, TOL), Err(Refusal::Degenerate));
    let invalid = Point2::new(f64::NAN, 1.0);
    assert_eq!(circle_through([a, invalid, b], TOL), Err(Refusal::OutOfSpace));
    assert_eq!(circle_diameter(a, invalid, TOL), Err(Refusal::OutOfSpace));
    assert_eq!(circle_through([a, Point2::new(0.0, 1e-10), b], TOL), Err(Refusal::OutOfSpace));
    let a = Point2::new(EXTENT, -1.0);
    let b = Point2::new(EXTENT, 1.0);
    assert_eq!(circle_diameter(a, b, TOL), Err(Refusal::OutOfSpace));
}

#[test]
fn a_closed_circle_path_preserves_shared_ends_winding_and_length() {
    for center in [ORIGIN, Point2::new(EXTENT - 8.0, 37.0), Point2::new(2.0, -EXTENT + 8.0)] {
        let c = Circle::new(center, 8.0, TOL).unwrap();
        let path = circle_path(&c, TOL).unwrap();
        let [Curve::Arc(first), Curve::Arc(second)] = path.curves() else { panic!("two semicircles") };
        assert_eq!(first.start(), center + Vec2::new(8.0, 0.0));
        assert_eq!(first.end(), center - Vec2::new(8.0, 0.0));
        assert_eq!(first.end(), second.start());
        assert_eq!(first.start(), second.end());
        assert!(first.ccw() && second.ccw() && path.closed());
        assert_eq!(first.length() + second.length(), TAU * c.radius());
        let arcs = Path::new(path.start(), &path.spans().collect::<Vec<_>>(), TOL).unwrap();
        assert_eq!(arcs.curves(), path.curves());
        assert_eq!(arcs.circle(), None);
        assert_eq!(path.circle(), Some(c));
    }
}
