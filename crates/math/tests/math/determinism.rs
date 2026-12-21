//! Pins the exact bits of results that pass through transcendental
//! functions. The kernel's math must give these bits on every target
//! (KERNEL.md principle 7); a change here means results moved on some
//! platform, which breaks reproducible documents and generative names.

use ludwig_math::angle::direction;
use ludwig_math::area::{Span, loop_area};
use ludwig_math::curve::Circle3;
use ludwig_math::intersect::{PlaneCircle, plane_circle};
use ludwig_math::tol::Tol;
use ludwig_math::transform::{Frame, Transform};
use ludwig_math::vec::{Dir3, Point2, Point3, Vec3};

fn bits(values: &[f64]) -> Vec<u64> {
    values.iter().map(|v| v.to_bits()).collect()
}

fn sample() -> Vec<f64> {
    let d = direction(37.25).unwrap();
    let (s, c) = (d.y(), d.x());
    let axis = Dir3::new(Vec3::new(1.0, 2.0, 3.0)).unwrap();
    let p =
        Transform::rotation(Point3::new(10.0, 20.0, 30.0), axis, 17.5).apply_point(Point3::new(1200.0, 1450.0, 90.0));
    let outer =
        [Point2::new(0.0, 0.0), Point2::new(1200.0, 0.0), Point2::new(1200.0, 1450.0), Point2::new(0.0, 1450.0)];
    let spans = [Span::Line, Span::Line, Span::Arc { center: Point2::new(600.0, 325.0), ccw: true }, Span::Line];
    let area = loop_area(&outer, &spans, Tol::RESOLUTION).unwrap();
    let circle = Circle3 { frame: Frame::new(Point3::new(600.0, 325.0, 0.0), axis, None), radius: 1275.0 };
    let cut = ludwig_math::curve::Plane::new(Point3::new(0.0, 0.0, 300.0), Dir3::Z);
    let PlaneCircle::Two { angles, .. } = plane_circle(&cut, &circle, Tol::RESOLUTION) else {
        panic!("expected two hits")
    };
    vec![s, c, p.x, p.y, p.z, area, angles.0, angles.1]
}

#[test]
fn transcendental_results_are_pinned() {
    let got = bits(&sample());
    if std::env::var_os("LUDWIG_PRINT_BITS").is_some() {
        println!("{got:#018x?}");
    }
    assert_eq!(got, PINNED.to_vec(), "values: {:?}", sample());
}

/// Recorded on aarch64-apple-darwin, Rust 1.95.0.
const PINNED: [u64; 8] = [
    0x3fe35e917f638239, // sin 37.25°
    0x3fe978d9310df989, // cos 37.25°
    0x4089be36fdebbd4a, // rotated point x
    0x409a777c88677c4b, // rotated point y
    0x404a69cf57cc5d76, // rotated point z
    0x413c676ee0e4cce7, // fixture outer area
    0x3ff981d6aecf4284, // plane–circle angle 1
    0x400f695783e4d2ee, // plane–circle angle 2
];
