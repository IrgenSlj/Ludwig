//! Invariants of the K0 math over random inputs (docs/KERNEL.md, build
//! order step 3). Coordinates span a large building site: ±100 m.

use ludwig_math::angle::direction;
use ludwig_math::area::{Span, loop_area, polygon_area, winding};
use ludwig_math::curve::{Arc3, Circle2, Circle3, Line2, Plane};
use ludwig_math::intersect::*;
use ludwig_math::interval::Interval;
use ludwig_math::num::{Roots, quadratic, two_product, two_sum};
use ludwig_math::predicates::{Orientation, orient2d, orient3d};
use ludwig_math::tol::{Side, Tol};
use ludwig_math::transform::{Frame, Transform};
use ludwig_math::vec::{Dir3, Point2, Point3, Vec2, Vec3};
use proptest::prelude::*;

const T: Tol = Tol::RESOLUTION;
const SITE: f64 = 1e5;

fn coord() -> impl Strategy<Value = f64> {
    -SITE..SITE
}

fn p2() -> impl Strategy<Value = Point2> {
    (coord(), coord()).prop_map(|(x, y)| Point2::new(x, y))
}

fn p3() -> impl Strategy<Value = Point3> {
    (coord(), coord(), coord()).prop_map(|(x, y, z)| Point3::new(x, y, z))
}

fn dir3() -> impl Strategy<Value = Dir3> {
    (-1.0..1.0f64, -1.0..1.0f64, -1.0..1.0f64)
        .prop_filter_map("non-zero", |(x, y, z)| Dir3::new(Vec3::new(x, y, z)).filter(|_| x * x + y * y + z * z > 1e-4))
}

fn plane() -> impl Strategy<Value = Plane> {
    (p3(), dir3()).prop_map(|(o, n)| Plane::new(o, n))
}

proptest! {
    /// Against 2,000 points of the arc: none is nearer or farther out than it says, and one is as good.
    #[test]
    fn an_arc_s_distance_and_reach_are_the_best_of_its_points(
        o in p3(), z in dir3(), radius in 1.0..1e4f64, sweep in 0.01..6.2f64, p in p3(), near in 0.0..1.0f64, n in dir3(),
    ) {
        let arc = Arc3 { circle: Circle3 { frame: Frame::new(o, z, None), radius }, sweep };
        let points: Vec<Point3> = (0..=2000).map(|i| arc.at(sweep * f64::from(i) / 2000.0)).collect();
        // Half the points far off, half within reach of the arc.
        let p = if near < 0.5 { p } else { o + (p - o) * (near * 2.0 * radius / o.distance(p).max(1.0)) };
        let step = radius * sweep / 2000.0;
        let best = points.iter().map(|q| q.distance(p)).fold(f64::INFINITY, f64::min);
        let d = arc.distance(p);
        prop_assert!(d <= best + 1e-6 && best <= d + step, "{d} {best}");
        let (low, high) = arc.reach(n.vec());
        let along = points.iter().map(|q| n.vec().dot(*q - o));
        let (least, most) = along.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), x| (a.min(x), b.max(x)));
        prop_assert!(low <= least + 1e-6 && least <= low + step && high >= most - 1e-6 && most >= high - step);
        let [a, b] = arc.ends();
        prop_assert!((arc.bow(sweep) - arc.middle().distance(a.lerp(b, 0.5))).abs() < 1e-6);
        let again = Arc3::between(o, z, a, b).unwrap();
        prop_assert!((again.sweep - sweep).abs() < 1e-9 && (again.circle.radius - radius).abs() < 1e-6);
    }

    #[test]
    fn orient2d_is_antisymmetric_and_cyclic(a in p2(), b in p2(), c in p2()) {
        let o = orient2d(a, b, c);
        prop_assert_eq!(orient2d(b, a, c), o.flip());
        prop_assert_eq!(orient2d(b, c, a), o);
        prop_assert_eq!(orient2d(c, a, b), o);
    }

    #[test]
    fn orient2d_is_exact_on_integer_lines(ax in -1000i32..1000, ay in -1000i32..1000, dx in -50i32..50, dy in -50i32..50, k in -100i32..100) {
        let a = Point2::new(f64::from(ax), f64::from(ay));
        let b = Point2::new(f64::from(ax + dx), f64::from(ay + dy));
        let c = Point2::new(f64::from(ax + k * dx), f64::from(ay + k * dy));
        prop_assert_eq!(orient2d(a, b, c), Orientation::Zero);
    }

    #[test]
    fn orient3d_is_antisymmetric(a in p3(), b in p3(), c in p3(), d in p3()) {
        prop_assert_eq!(orient3d(b, a, c, d), orient3d(a, b, c, d).flip());
        prop_assert_eq!(orient3d(a, c, b, d), orient3d(a, b, c, d).flip());
    }

    #[test]
    fn rigid_motions_keep_distances(pivot in p3(), axis in dir3(), deg in -720.0..720.0f64, a in p3(), b in p3()) {
        let m = Transform::rotation(pivot, axis, deg);
        let d = a.distance(b);
        let dm = m.apply_point(a).distance(m.apply_point(b));
        prop_assert!((d - dm).abs() <= 1e-9 * (1.0 + d), "{} vs {}", d, dm);
        let back = m.inverse().apply_point(m.apply_point(a));
        prop_assert!(back.distance(a) <= 1e-9 * SITE);
    }

    #[test]
    fn quarter_turns_about_axes_are_exact(x in -100_000i32..100_000, y in -100_000i32..100_000, z in -100_000i32..100_000, n in -8i32..8, axis in 0usize..3) {
        let p = Point3::new(f64::from(x), f64::from(y), f64::from(z));
        let ax = [Dir3::X, Dir3::Y, Dir3::Z][axis];
        let m = Transform::rotation(Point3::ORIGIN, ax, 90.0 * f64::from(n));
        let q = m.apply_point(p);
        // Each coordinate is ± an input coordinate, so all are integers.
        prop_assert!(q.x.fract() == 0.0 && q.y.fract() == 0.0 && q.z.fract() == 0.0, "{:?}", q);
        prop_assert_eq!(m.inverse().apply_point(q), p);
    }

    #[test]
    fn degrees_are_periodic_and_unit(half_degrees in -1_000_000i32..1_000_000) {
        let d = 0.5 * f64::from(half_degrees);
        let u = direction(d).unwrap();
        prop_assert!((u.vec().length_squared() - 1.0).abs() <= 4.0 * f64::EPSILON);
        prop_assert_eq!(direction(d + 360.0), Some(u));
        let m = direction(-d).unwrap();
        prop_assert_eq!((m.x(), m.y()), (u.x(), -u.y()));
    }

    #[test]
    fn quadratic_roots_satisfy_the_equation(a in -1e3..1e3f64, r1 in -1e4..1e4f64, r2 in -1e4..1e4f64) {
        prop_assume!(a.abs() > 1e-3);
        let (b, c) = (-a * (r1 + r2), a * r1 * r2);
        let residual = |x: f64| (a * x * x + b * x + c).abs() / (a.abs() * x * x + b.abs() * x.abs() + c.abs() + f64::MIN_POSITIVE);
        match quadratic(a, b, c) {
            Roots::Two(x1, x2) => {
                prop_assert!(x1 < x2);
                prop_assert!(residual(x1) < 1e-12 && residual(x2) < 1e-12);
            }
            Roots::One(x) => prop_assert!(residual(x) < 1e-12),
            Roots::None => prop_assert!((r1 - r2).abs() < 1e-6 * (1.0 + r1.abs())),
        }
    }

    #[test]
    fn intervals_enclose_exact_results(a in -1e6..1e6f64, b in -1e6..1e6f64) {
        let (x, y) = (Interval::point(a), Interval::point(b));
        let (s, se) = two_sum(a, b);
        let sum = x + y;
        prop_assert!(sum.contains(s) && (se <= 0.0 || sum.hi > s) && (se >= 0.0 || sum.lo < s));
        let (p, pe) = two_product(a, b);
        let prod = x * y;
        prop_assert!(prod.contains(p) && (pe <= 0.0 || prod.hi > p) && (pe >= 0.0 || prod.lo < p));
    }

    #[test]
    fn plane_pairs_meet_on_both_planes(p in plane(), q in plane()) {
        if let PlanePlane::Line(l) = plane_plane(&p, &q, T) {
            for t in [0.0, 1000.0, -5000.0] {
                let x = l.at(t);
                prop_assert!(p.signed_distance(x).abs() < 1e-6 && q.signed_distance(x).abs() < 1e-6, "{:?}", x);
            }
        }
    }

    #[test]
    fn segment_crossings_lie_on_the_plane(p in plane(), a in p3(), b in p3()) {
        match segment_plane(a, b, &p, T) {
            SegmentPlane::Crossing { t, at } => {
                prop_assert!(t > 0.0 && t < 1.0);
                prop_assert!(p.signed_distance(at).abs() < 1e-6);
            }
            SegmentPlane::Apart(side) => {
                prop_assert_eq!(p.side(a, T), side);
                prop_assert_eq!(p.side(b, T), side);
            }
            SegmentPlane::Touches { .. } | SegmentPlane::Contained => prop_assert!(p.side(a, T) == Side::On || p.side(b, T) == Side::On),
        }
    }

    #[test]
    fn circle_hits_lie_on_both_circles(c1 in p2(), c2 in p2(), r1 in 1.0..5e4f64, r2 in 1.0..5e4f64) {
        let (a, b) = (Circle2 { center: c1, radius: r1 }, Circle2 { center: c2, radius: r2 });
        if let Hits2::Two(p, q) = circle_circle_2d(&a, &b, T) {
            for x in [p, q] {
                prop_assert!((x.distance(c1) - r1).abs() < 1e-6 && (x.distance(c2) - r2).abs() < 1e-6);
            }
        }
    }

    #[test]
    fn line_hits_lie_on_line_and_circle(o in p2(), deg in 0.0..360.0f64, c in p2(), r in 1.0..5e4f64) {
        let line = Line2 { origin: o, dir: direction(deg).unwrap() };
        if let Hits2::Two(p, q) = line_circle_2d(&line, &Circle2 { center: c, radius: r }, T) {
            for x in [p, q] {
                prop_assert!((x.distance(c) - r).abs() < 1e-6 && line.signed_distance(x).abs() < 1e-6);
            }
            prop_assert!(line.param(p) < line.param(q));
        }
    }

    #[test]
    fn plane_circle_hits_lie_on_both(p in plane(), centre in p3(), n in dir3(), r in 1.0..5e4f64) {
        let circle = Circle3 { frame: Frame::new(centre, n, None), radius: r };
        if let PlaneCircle::Two { at: (a, b), .. } = plane_circle(&p, &circle, T) {
            for x in [a, b] {
                prop_assert!(p.signed_distance(x).abs() < 1e-6);
                prop_assert!((x.distance(centre) - r).abs() < 1e-6);
                prop_assert!(circle.plane().signed_distance(x).abs() < 1e-6);
            }
        }
    }

    #[test]
    fn polygon_area_is_invariant(pts in prop::collection::vec(p2(), 3..12), shift in p2(), k in 0usize..12) {
        let a = polygon_area(&pts);
        let scale = 1.0 + pts.iter().map(|p| p.x.abs().max(p.y.abs())).fold(0.0, f64::max).powi(2);
        let moved: Vec<_> = pts.iter().map(|&p| p + (shift - Point2::ORIGIN)).collect();
        prop_assert!((polygon_area(&moved) - a).abs() <= 1e-12 * scale * pts.len() as f64);
        let mut rotated = pts.clone();
        rotated.rotate_left(k % pts.len());
        prop_assert!((polygon_area(&rotated) - a).abs() <= 1e-12 * scale * pts.len() as f64);
        let reversed: Vec<_> = pts.iter().rev().copied().collect();
        prop_assert!((polygon_area(&reversed) + a).abs() <= 1e-12 * scale * pts.len() as f64);
        let spans = vec![Span::Line; pts.len()];
        prop_assert_eq!(loop_area(&pts, &spans, T).unwrap(), a);
    }

    #[test]
    fn triangle_winding_matches_its_area_sign(a in p2(), b in p2(), c in p2()) {
        let tri = [a, b, c];
        let centroid = Point2::new((a.x + b.x + c.x) / 3.0, (a.y + b.y + c.y) / 3.0);
        let w = winding(&tri, centroid);
        match orient2d(a, b, c) {
            Orientation::Positive => prop_assert!(matches!(w, Some(1) | None)),
            Orientation::Negative => prop_assert!(matches!(w, Some(-1) | None)),
            Orientation::Zero => prop_assert!(matches!(w, Some(0) | None)),
        }
    }
}

proptest! {
    /// A length has one value, whichever way it is reckoned: times a power of two so great or small that its squares would
    /// be out of range, it is the same to the last bit.
    #[test]
    fn a_length_is_the_same_to_the_bit_at_any_scale(
        parts in prop::array::uniform3((-1.0..1.0f64, -40..40i32)),
        far in prop_oneof![-960..-560i32, 560..960i32],
    ) {
        let [x, y, z] = parts.map(|(m, e)| m * 2f64.powi(e));
        let k = 2f64.powi(far);
        let (flat, solid) = (Vec2::new(x, y), Vec3::new(x, y, z));
        prop_assert_eq!((flat * k).length().to_bits(), (flat.length() * k).to_bits());
        prop_assert_eq!((solid * k).length().to_bits(), (solid.length() * k).to_bits());
    }
}
