use super::*;
use crate::transform::Frame;
use crate::vec::{Dir2, Vec3};

const T: Tol = Tol::RESOLUTION;

fn floor(z: f64) -> Plane {
    Plane::new(Point3::new(0.0, 0.0, z), Dir3::Z)
}

#[test]
fn line_meets_plane() {
    let l = Line3::through(Point3::new(1.0, 2.0, 0.0), Point3::new(1.0, 2.0, 10.0)).unwrap();
    assert_eq!(line_plane(&l, &floor(45.0), T), LinePlane::Point { t: 45.0, at: Point3::new(1.0, 2.0, 45.0) });
    let flat = Line3 { origin: Point3::new(0.0, 0.0, 45.0), dir: Dir3::X };
    assert_eq!(line_plane(&flat, &floor(45.0), T), LinePlane::Contained);
    assert_eq!(line_plane(&flat, &floor(46.0), T), LinePlane::Parallel);
    // A slope of 1e-12 meets 46 at 1e12 mm, outside model space.
    let shallow = Line3 { origin: Point3::new(0.0, 0.0, 45.0), dir: Dir3::new(Vec3::new(1.0, 0.0, 1e-12)).unwrap() };
    assert_eq!(line_plane(&shallow, &floor(46.0), T), LinePlane::Parallel);
}

#[test]
fn segment_against_floor_plane() {
    let p = floor(3000.0);
    let (a, b) = (Point3::new(0.0, 0.0, 0.0), Point3::new(0.0, 0.0, 9000.0));
    let SegmentPlane::Crossing { t, at } = segment_plane(a, b, &p, T) else { panic!() };
    assert_eq!((t, at), (1.0 / 3.0, Point3::new(0.0, 0.0, 3000.0)));
    assert_eq!(
        segment_plane(a, Point3::new(0.0, 0.0, 3000.0), &p, T),
        SegmentPlane::Touches { end: End::End, other: Side::Below }
    );
    assert_eq!(
        segment_plane(Point3::new(0.0, 0.0, 3000.0), Point3::new(5.0, 0.0, 3000.0), &p, T),
        SegmentPlane::Contained
    );
    assert_eq!(segment_plane(a, Point3::new(0.0, 0.0, 10.0), &p, T), SegmentPlane::Apart(Side::Below));
}

#[test]
fn planes_meet_in_a_line() {
    let wall = Plane::new(Point3::new(1200.0, 0.0, 0.0), Dir3::X);
    let PlanePlane::Line(l) = plane_plane(&floor(45.0), &wall, T) else { panic!() };
    assert_eq!(l.origin, Point3::new(1200.0, 0.0, 45.0));
    assert_eq!(l.dir, Dir3::Y);
    assert_eq!(plane_plane(&floor(45.0), &floor(45.0), T), PlanePlane::Coincident { same_facing: true });
    assert_eq!(plane_plane(&floor(45.0), &floor(45.0).reversed(), T), PlanePlane::Coincident { same_facing: false });
    assert_eq!(plane_plane(&floor(45.0), &floor(46.0), T), PlanePlane::Parallel);
}

#[test]
fn planes_meet_near_the_edge_of_model_space() {
    // A line in the floor that runs through one corner of model space, against planes whose origins lie at another:
    // the point nearest that origin is outside, yet the line passes through `inside`.
    for (sx, sy) in [(1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] {
        let inside = Point3::new(9.9e6 * sx, -9.9e6 * sy, 45.0);
        let along = Vec3::new(0.2 * sx, sy, 0.0);
        let wall = Plane::new(inside, Dir3::new(Vec3::new(sy, -0.2 * sx, 0.0)).unwrap());
        let ground = Plane::new(Point3::new(9.9e6 * sx, 9.9e6 * sy, 45.0), Dir3::Z);
        let PlanePlane::Line(l) = plane_plane(&ground, &wall, T) else { panic!("they meet at {inside:?}") };
        assert!(!in_model_space(l.origin), "the case is the one meant");
        assert!(l.distance(inside) < 1e-6 && l.dir.vec().cross(along).length() < 1e-9, "{l:?}");
        // With a third plane they still make their corner there.
        let side = Plane::new(inside, Dir3::Y);
        assert!(three_planes(&ground, &wall, &side, T).unwrap().distance(inside) < 1e-6);
        // Moved out past the corner, the line misses model space.
        let past = Plane::new(Point3::new(1.02e7 * sx, -9.9e6 * sy, 45.0), wall.normal());
        assert_eq!(plane_plane(&ground, &past, T), PlanePlane::Parallel);
    }
    // Two slopes that meet along y at x = 11 km: y runs through model space there, x does not.
    let slope = |x: f64, z: f64| Plane::new(Point3::new(x, 0.0, 0.0), Dir3::new(Vec3::new(1.0, 0.0, z)).unwrap());
    assert_eq!(plane_plane(&slope(0.0, 1.0), &slope(5.5e6, 0.5), T), PlanePlane::Parallel);
    assert!(matches!(plane_plane(&slope(0.0, 1.0), &slope(4.5e6, 0.5), T), PlanePlane::Line(_)), "and at 9 km");
    // One in 1e12 apart: they would meet 1e12 mm away.
    let tilted = Plane::new(Point3::new(0.0, 0.0, 46.0), Dir3::new(Vec3::new(1e-12, 0.0, 1.0)).unwrap());
    assert_eq!(plane_plane(&floor(45.0), &tilted, T), PlanePlane::Parallel);
}

#[test]
fn three_planes_meet_in_a_corner() {
    let x = Plane::new(Point3::new(1200.0, 0.0, 0.0), Dir3::X);
    let y = Plane::new(Point3::new(0.0, 1450.0, 0.0), Dir3::Y);
    assert_eq!(three_planes(&x, &y, &floor(90.0), T), Some(Point3::new(1200.0, 1450.0, 90.0)));
    assert_eq!(three_planes(&floor(0.0), &floor(90.0), &x, T), None);
}

#[test]
fn three_planes_through_one_line_have_no_corner() {
    // Planes fanned about one skew edge, as faces meeting along a ridge.
    // Their rounded normals mostly leave a non-zero determinant, which an
    // exact-zero test would turn into a corner somewhere along the edge.
    let edge = Dir3::new(Vec3::new(3.0, -1.0, 2.0)).unwrap();
    let pivot = Point3::new(1234.5, 678.25, 90.0);
    let base = edge.any_perpendicular();
    let fan: Vec<Plane> = (0..12)
        .map(|k| crate::transform::Transform::rotation(pivot, edge, 15.0 * f64::from(k) + 7.0))
        .map(|t| Plane::new(pivot, t.apply_dir(base)))
        .collect();
    let mut nonzero = 0;
    for (i, p) in fan.iter().enumerate() {
        for (j, q) in fan.iter().enumerate().skip(i + 1) {
            for r in fan.iter().skip(j + 1) {
                let (n1, n2, n3) = (p.normal().vec(), q.normal().vec(), r.normal().vec());
                nonzero += usize::from(n1.dot(n2.cross(n3)) != 0.0);
                assert_eq!(three_planes(p, q, r, T), None);
                assert_eq!(three_planes(r, p, q, T), None);
            }
        }
    }
    assert!(nonzero > 100, "only {nonzero} of 220 triples would have fooled an exact-zero test");
}

#[test]
fn skew_lines_nearest_points() {
    let l1 = Line3 { origin: Point3::ORIGIN, dir: Dir3::X };
    let l2 = Line3 { origin: Point3::new(5.0, -3.0, 7.0), dir: Dir3::Y };
    assert_eq!(line_line_3d(&l1, &l2), LineLine3::Nearest { t1: 5.0, t2: 3.0, distance: 7.0 });
    let l3 = Line3 { origin: Point3::new(0.0, 4.0, 3.0), dir: Dir3::X };
    assert_eq!(line_line_3d(&l1, &l3), LineLine3::Parallel { distance: 5.0 });
}

#[test]
fn lines_in_the_plane() {
    let a = Line2 { origin: Point2::new(0.0, 0.0), dir: Dir2::X };
    let b = Line2 { origin: Point2::new(600.0, -5.0), dir: Dir2::Y };
    assert_eq!(line_line_2d(&a, &b, T), LineLine2::Point { t1: 600.0, t2: 5.0, at: Point2::new(600.0, 0.0) });
    let c = Line2 { origin: Point2::new(-7.0, 0.0), dir: -Dir2::X };
    assert_eq!(line_line_2d(&a, &c, T), LineLine2::Coincident);
    let d = Line2 { origin: Point2::new(0.0, 1.0), dir: Dir2::X };
    assert_eq!(line_line_2d(&a, &d, T), LineLine2::Parallel);
}

/// The fixture's arch: R1275 centred at (600, 325) meets the sides x = 0
/// and x = 1200 at y = 1450 (1275² − 600² = 1125²).
#[test]
fn fixture_arch_meets_its_sides() {
    let arch = Circle2 { center: Point2::new(600.0, 325.0), radius: 1275.0 };
    let left = Line2 { origin: Point2::new(0.0, 0.0), dir: Dir2::Y };
    assert_eq!(line_circle_2d(&left, &arch, T), Hits2::Two(Point2::new(0.0, -800.0), Point2::new(0.0, 1450.0)));
    let crown = Line2 { origin: Point2::new(0.0, 1600.0), dir: Dir2::X };
    assert_eq!(line_circle_2d(&crown, &arch, T), Hits2::Tangent(Point2::new(600.0, 1600.0)));
    let above = Line2 { origin: Point2::new(0.0, 1600.1), dir: Dir2::X };
    assert_eq!(line_circle_2d(&above, &arch, T), Hits2::None);
}

#[test]
fn circles_in_the_plane() {
    let a = Circle2 { center: Point2::new(0.0, 0.0), radius: 5.0 };
    let b = Circle2 { center: Point2::new(8.0, 0.0), radius: 5.0 };
    assert_eq!(circle_circle_2d(&a, &b, T), Hits2::Two(Point2::new(4.0, 3.0), Point2::new(4.0, -3.0)));
    let touching = Circle2 { center: Point2::new(10.0, 0.0), radius: 5.0 };
    assert_eq!(circle_circle_2d(&a, &touching, T), Hits2::Tangent(Point2::new(5.0, 0.0)));
    let inside = Circle2 { center: Point2::new(2.0, 0.0), radius: 3.0 };
    assert_eq!(circle_circle_2d(&a, &inside, T), Hits2::Tangent(Point2::new(5.0, 0.0)));
    assert_eq!(circle_circle_2d(&a, &a, T), Hits2::Coincident);
    let apart = Circle2 { center: Point2::new(20.0, 0.0), radius: 5.0 };
    assert_eq!(circle_circle_2d(&a, &apart, T), Hits2::None);
}

#[test]
fn horizontal_plane_cuts_a_vertical_circle() {
    // A vertical R1275 circle in the fixture's profile plane, cut at y = 1450.
    let f = Frame::new(Point3::new(600.0, 325.0, 0.0), Dir3::Z, Some(Dir3::X));
    let circle = Circle3 { frame: f, radius: 1275.0 };
    let cut = Plane::new(Point3::new(0.0, 1450.0, 0.0), Dir3::Y);
    let PlaneCircle::Two { at: (p, q), angles } = plane_circle(&cut, &circle, T) else { panic!() };
    assert!(angles.0 < angles.1);
    assert!(p.distance(Point3::new(1200.0, 1450.0, 0.0)) < 1e-9, "{p:?}");
    assert!(q.distance(Point3::new(0.0, 1450.0, 0.0)) < 1e-9, "{q:?}");
    let crown = Plane::new(Point3::new(0.0, 1600.0, 0.0), Dir3::Y);
    let PlaneCircle::Tangent { at, .. } = plane_circle(&crown, &circle, T) else { panic!() };
    assert!(at.distance(Point3::new(600.0, 1600.0, 0.0)) < 1e-9);
    assert_eq!(plane_circle(&floor(0.0), &circle, T), PlaneCircle::Contained);
    assert_eq!(plane_circle(&floor(1.0), &circle, T), PlaneCircle::None);
}
