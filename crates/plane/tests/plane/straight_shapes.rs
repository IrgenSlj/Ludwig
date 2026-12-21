use ludwig_math::tol::{EXTENT, Tol};
use ludwig_math::vec::{Point2, Vec2};
use ludwig_plane::build::{PolygonRadius, rectangle, rectangle_from_side, regular_polygon};
use ludwig_plane::curve::Refusal;

const TOL: Tol = Tol::RESOLUTION;

#[test]
fn axis_and_rotated_rectangles_keep_their_first_side_and_close() {
    let a = Point2::new(8_500_000.0, -7_000_000.0);
    let b = a + Vec2::new(3.0, -4.0);
    let aligned = rectangle(a, b, TOL).unwrap();
    assert_eq!(aligned.curves().iter().map(|c| c.length()).collect::<Vec<_>>(), [3.0, 4.0, 3.0, 4.0]);
    assert_eq!((aligned.start(), aligned.end()), (a, a));
    for sign in [-1.0, 1.0] {
        let near = b + Vec2::new(4.0, 3.0) * sign;
        let rotated = rectangle_from_side(a, b, near, TOL).unwrap();
        assert_eq!(rotated.curves()[0].ends(), Some((a, b)));
        assert_eq!(rotated.curves()[1].ends().unwrap().1, near);
        assert_eq!(rotated.curves().iter().map(|c| c.length()).collect::<Vec<_>>(), [5.0; 4]);
        assert!(rotated.closed());
    }
    assert_eq!(rectangle_from_side(a, b, b, TOL).unwrap_err().why, Refusal::Degenerate);
    assert_eq!(rectangle(a, a + Vec2::new(1.0, 0.0), TOL).unwrap_err().why, Refusal::Degenerate);
}

#[test]
fn polygon_witness_is_a_vertex_or_the_foot_on_a_side() {
    let centre = Point2::new(8_500_000.0, -7_000_000.0);
    let r = 30.0;
    let witness = centre + Vec2::new(r, 0.0);
    let square = regular_polygon(centre, witness, 4, PolygonRadius::Inscribed, TOL).unwrap();
    assert_eq!(square.curves()[0].ends(), Some((witness, centre + Vec2::new(0.0, r))));
    for sides in [3, 5, 6, 12] {
        let inscribed = regular_polygon(centre, witness, sides, PolygonRadius::Inscribed, TOL).unwrap();
        let circumscribed = regular_polygon(centre, witness, sides, PolygonRadius::Circumscribed, TOL).unwrap();
        assert_eq!((inscribed.start(), inscribed.end()), (witness, witness));
        assert!(circumscribed.closed());
        assert_eq!(inscribed.curves().len(), usize::from(sides));
        assert_eq!(circumscribed.curves().len(), usize::from(sides));
        assert!(inscribed.curves().iter().all(|c| (c.at(0.0).distance(centre) - r).abs() <= TOL.mm()));
        assert!(circumscribed.curves().iter().all(|c| (c.at(0.5).distance(centre) - r).abs() <= TOL.mm()));
        assert!(circumscribed.curves()[0].at(0.5).distance(witness) <= TOL.mm());
    }
    assert_eq!(
        regular_polygon(centre, witness, 2, PolygonRadius::Inscribed, TOL).unwrap_err().why,
        Refusal::Degenerate
    );
    let outside = regular_polygon(
        Point2::new(EXTENT - 1.0, 0.0),
        Point2::new(EXTENT - 1.0, 10.0),
        4,
        PolygonRadius::Inscribed,
        TOL,
    );
    assert_eq!(outside.unwrap_err().why, Refusal::OutOfSpace);
}
