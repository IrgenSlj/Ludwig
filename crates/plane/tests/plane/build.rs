use ludwig_math::tol::{EXTENT, Tol};
use ludwig_math::vec::{Point2, Vec2};
use ludwig_plane::build::{circle_diameter, circle_path, circle_through, resized, sides};
use ludwig_plane::curve::{Circle, Curve, Refusal};
use ludwig_plane::path::{Path, Span};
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

/// A rectangle from the corner `a` along `side`, then `over`.
fn rectangle(a: Point2, side: Vec2, over: Vec2) -> Path {
    let all = [a + side, a + side + over, a + over, a].map(|to| Span::Line { to });
    Path::new(a, &all, TOL).unwrap()
}

#[test]
fn a_rectangle_takes_other_sides_about_its_middle() {
    let flat = rectangle(Point2::new(100.0, 100.0), Vec2::new(300.0, 0.0), Vec2::new(0.0, 700.0));
    // The same one drawn up first: its first number is still the side along x.
    let upright = rectangle(Point2::new(100.0, 100.0), Vec2::new(0.0, 700.0), Vec2::new(300.0, 0.0));
    for path in [&flat, &upright] {
        assert_eq!(sides(path, TOL), Some([300.0, 700.0]));
        let wide = resized(path, [600.0, 700.0], TOL).unwrap().unwrap();
        assert_eq!(sides(&wide, TOL), Some([600.0, 700.0]));
        let xs = |p: &Path| p.spans().map(|s| s.to().x).collect::<Vec<_>>();
        let doubled: Vec<f64> = xs(path).iter().map(|x| if *x == 100.0 { -50.0 } else { 550.0 }).collect();
        assert_eq!(xs(&wide), doubled, "round sizes stay round, and the corners keep their order");
    }
    let (along, over) = (Vec2::new(0.8, 0.6) * 500.0, Vec2::new(-0.6, 0.8) * 200.0);
    let turned = rectangle(Point2::new(7.0, 3.0), along, over);
    let back = resized(&resized(&turned, [900.0, 50.0], TOL).unwrap().unwrap(), [500.0, 200.0], TOL).unwrap().unwrap();
    for (a, b) in turned.spans().zip(back.spans()) {
        assert!(a.to().distance(b.to()) < 1e-9, "a turned one stays turned");
    }
    assert!(resized(&flat, [0.0, 700.0], TOL).unwrap().is_err(), "a side of nothing");
}

#[test]
fn only_a_rectangle_has_sides() {
    let leaning = rectangle(Point2::new(0.0, 0.0), Vec2::new(300.0, 0.0), Vec2::new(50.0, 700.0));
    let open = Path::new(Point2::new(0.0, 0.0), &[Span::Line { to: Point2::new(5.0, 0.0) }], TOL).unwrap();
    for path in [&leaning, &open] {
        assert!(sides(path, TOL).is_none() && resized(path, [1.0, 1.0], TOL).is_none());
    }
}
