use ludwig_math::curve::Line2;
use ludwig_math::tol::{EXTENT, Tol};
use ludwig_math::vec::{Dir2, Point2};
use ludwig_plane::curve::{Arc, Circle};
use ludwig_plane::tangent::{Support, TangentCircle, TangentError, tangent_radius};

const TOL: Tol = Tol::RESOLUTION;

fn line(x: f64, y: f64, dir: Dir2) -> Support {
    Support::Line(Line2 { origin: Point2::new(x, y), dir })
}

fn circle(x: f64, y: f64, r: f64) -> Support {
    Support::Circle(Circle::new(Point2::new(x, y), r, TOL).unwrap())
}

fn centers(solutions: &[TangentCircle]) -> Vec<Point2> {
    solutions.iter().map(|s| s.circle.center()).collect()
}

fn validate(solutions: &[TangentCircle], supports: [Support; 2], radius: f64) {
    for s in solutions {
        assert_eq!(s.circle.radius(), radius);
        for (support, at) in supports.into_iter().zip(s.contacts) {
            assert!((s.circle.center().distance(at) - radius).abs() <= TOL.mm());
            match support {
                Support::Line(l) => {
                    assert!(l.signed_distance(at).abs() <= TOL.mm());
                    assert!(l.dir.vec().dot(s.circle.center() - at).abs() <= TOL.mm());
                }
                Support::Circle(c) => {
                    assert!((c.center().distance(at) - c.radius()).abs() <= TOL.mm());
                    let source_normal = Dir2::new(c.center() - at).unwrap();
                    assert!(source_normal.vec().cross(s.circle.center() - at).abs() <= TOL.mm());
                }
                Support::Arc(a) => {
                    assert!((a.center().distance(at) - a.radius()).abs() <= TOL.mm());
                    let source_normal = Dir2::new(a.center() - at).unwrap();
                    assert!(source_normal.vec().cross(s.circle.center() - at).abs() <= TOL.mm());
                }
            }
        }
    }
}

#[test]
fn an_arc_carrier_can_extend_beyond_model_space() {
    let c = Point2::new(EXTENT - 20.0, 0.0);
    let a = Support::Arc(Arc::new(c, c + Dir2::Y * -30.0, c + Dir2::X * -30.0, false, TOL).unwrap());
    assert!(Circle::new(c, 30.0, TOL).is_err());
    let b = line(EXTENT - 80.0, 0.0, Dir2::Y);
    let solutions = tangent_radius(a, b, 15.0, TOL).unwrap();
    validate(&solutions, [a, b], 15.0);
    assert_eq!(centers(&solutions), [Point2::new(EXTENT - 65.0, 0.0)]);
    assert_eq!(solutions[0].contacts, [Point2::new(EXTENT - 50.0, 0.0), Point2::new(EXTENT - 80.0, 0.0)]);
}

#[test]
fn two_lines_produce_four_sides_or_an_explicit_family() {
    let a = line(0.0, 0.0, Dir2::X);
    let b = line(0.0, 0.0, Dir2::Y);
    let solutions = tangent_radius(a, b, 5.0, TOL).unwrap();
    validate(&solutions, [a, b], 5.0);
    assert_eq!(
        centers(&solutions),
        [Point2::new(-5.0, -5.0), Point2::new(-5.0, 5.0), Point2::new(5.0, -5.0), Point2::new(5.0, 5.0)]
    );
    let parallel = line(0.0, 10.0, Dir2::X);
    assert_eq!(tangent_radius(a, parallel, 5.0, TOL), Err(TangentError::Family));
    assert!(tangent_radius(a, parallel, 3.0, TOL).unwrap().is_empty());
}

#[test]
fn line_circle_contacts_include_the_offset_tangency_once() {
    let a = line(0.0, 0.0, Dir2::X);
    let b = circle(0.0, 4.0, 4.0);
    let solutions = tangent_radius(a, b, 2.0, TOL).unwrap();
    validate(&solutions, [a, b], 2.0);
    assert_eq!(
        centers(&solutions),
        [
            Point2::new(-32.0_f64.sqrt(), 2.0),
            Point2::new(0.0, -2.0),
            Point2::new(0.0, 2.0),
            Point2::new(32.0_f64.sqrt(), 2.0),
        ]
    );
    // A solution may touch both carriers at the same point.
    assert_eq!(solutions[1].contacts, [Point2::ORIGIN; 2]);
    assert_eq!(solutions[2].contacts, [Point2::ORIGIN; 2]);

    let equal = circle(0.0, 0.0, 5.0);
    let solutions = tangent_radius(a, equal, 5.0, TOL).unwrap();
    assert_eq!(solutions.len(), 4, "the coincident equal-radius branch gives no contact");
    validate(&solutions, [a, equal], 5.0);
}

#[test]
fn two_circles_can_generate_eight_isolated_centres_at_a_large_origin() {
    let origin = Point2::new(8_500_000.0, -7_000_000.0);
    let a = circle(origin.x, origin.y, 5.0);
    let b = circle(origin.x + 4.0, origin.y, 6.0);
    let solutions = tangent_radius(a, b, 1.0, TOL).unwrap();
    assert_eq!(solutions.len(), 8);
    validate(&solutions, [a, b], 1.0);
    let swapped = tangent_radius(b, a, 1.0, TOL).unwrap();
    validate(&swapped, [b, a], 1.0);
    for ra in [4.0_f64, 6.0] {
        for rb in [5.0_f64, 7.0] {
            let x = (16.0 + ra * ra - rb * rb) / 8.0;
            let y = (ra * ra - x * x).sqrt();
            for y in [-y, y] {
                let at = Point2::new(origin.x + x, origin.y + y);
                let found =
                    |list: &[TangentCircle]| list.iter().copied().find(|c| c.circle.center().distance(at) <= TOL.mm());
                let (s, r) = (found(&solutions).unwrap(), found(&swapped).unwrap());
                assert!(s.contacts[0].distance(r.contacts[1]) <= TOL.mm());
                assert!(s.contacts[1].distance(r.contacts[0]) <= TOL.mm());
            }
        }
    }
}

#[test]
fn an_enclosing_solution_uses_the_contact_away_from_its_centre() {
    let a = circle(0.0, 0.0, 10.0);
    let b = circle(16.0, 0.0, 10.0);
    let solutions = tangent_radius(a, b, 20.0, TOL).unwrap();
    validate(&solutions, [a, b], 20.0);
    assert_eq!(solutions.len(), 4);
    let below = Point2::new(8.0, -6.0);
    let enclosing = solutions.iter().find(|s| s.circle.center() == below).unwrap();
    assert!((enclosing.contacts[0].distance(Point2::new(-8.0, 6.0))) <= TOL.mm());
    assert!((enclosing.contacts[1].distance(Point2::new(24.0, 6.0))) <= TOL.mm());
}

#[test]
fn families_bad_inputs_and_boundary_exclusions_are_distinct() {
    let a = line(0.0, 0.0, Dir2::X);
    let b = line(EXTENT - 2.0, 0.0, Dir2::Y);
    for radius in [f64::NAN, f64::INFINITY, -1.0, TOL.mm()] {
        assert_eq!(tangent_radius(a, b, radius, TOL), Err(TangentError::Radius));
    }
    assert_eq!(tangent_radius(a, line(EXTENT + 1.0, 0.0, Dir2::Y), 3.0, TOL), Err(TangentError::Support));
    let c = circle(1.0, 2.0, 3.0);
    assert_eq!(tangent_radius(c, c, 2.0, TOL), Err(TangentError::Family));
    assert!(tangent_radius(a, b, EXTENT + 1.0, TOL).unwrap().is_empty());
    let solutions = tangent_radius(a, b, 3.0, TOL).unwrap();
    validate(&solutions, [a, b], 3.0);
    assert_eq!(centers(&solutions), [Point2::new(EXTENT - 5.0, -3.0), Point2::new(EXTENT - 5.0, 3.0)]);
}
