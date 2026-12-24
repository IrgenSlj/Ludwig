//! Round faces with cuts in them, drawn.

use crate::rig::{arc, circle, moved, prism, rect, round_prism};
use crate::round_cuts::closed_but;
use ludwig_kernel::{Body, Draft, Drawing, Fineness, Join, Surface, join};
use ludwig_math::area::Span;
use ludwig_math::transform::Transform;
use ludwig_math::vec::{Dir3, Point3};
use std::f64::consts::PI;

/// A quarter of a round wall 300 thick and 3 m high, its outer radius 5150.
fn quarter() -> Draft {
    let ring = vec![
        ((5150.0, 0.0), arc(0.0, 0.0, true)),
        ((0.0, 5150.0), Span::Line),
        ((0.0, 4850.0), arc(0.0, 0.0, false)),
        ((4850.0, 0.0), Span::Line),
    ];
    round_prism(&ring, &[], 0.0, 3000.0)
}

/// The wall with a way through it at each angle: how high it begins, its height and its width.
fn opened(ways: &[(f64, f64, f64, f64)]) -> Body {
    ways.iter().fold(Body::new(quarter()).unwrap(), |wall, (degrees, z, height, wide)| {
        let tool = prism(&rect(4000.0, -0.5 * wide, 6000.0, 0.5 * wide), &[], *z, *height);
        let turn = Transform::rotation(Point3::ORIGIN, Dir3::Z, *degrees);
        join(&wall, &Body::new(moved(tool, &turn)).unwrap(), Join::Cut).unwrap().body
    })
}

/// How far the triangles of round faces lie from them at most, and the area of each face's triangles.
fn off(b: &Body, d: &Drawing, axis: Point3, along: Dir3) -> (f64, Vec<f64>) {
    let mut most = 0.0f64;
    let mut areas = vec![];
    for (i, f) in d.faces.iter().enumerate() {
        let out = |p: Point3| (p - axis).cross(along.vec()).length();
        let mut area = 0.0;
        for t in &f.triangles {
            let [p, q, r] = t.map(|i| f.points[i]);
            area += 0.5 * (q - p).cross(r - p).length();
            if let Some(Surface::Cylinder(c)) = b.face_surface(i) {
                for (a, b) in [(p, q), (q, r), (r, p)] {
                    most = most.max((c.radius - out(a + (b - a) * 0.5)).abs());
                }
            }
        }
        areas.push(area);
    }
    (most, areas)
}

#[test]
fn a_curved_wall_with_a_window_is_drawn_without_gaps_within_its_bow() {
    let wall = opened(&[(25.0, 0.0, 2100.0, 900.0), (60.0, 900.0, 1200.0, 1500.0)]);
    for bow in [30.0, 5.0, 1.0, 0.1] {
        let d = wall.draw(Fineness { bow, turn: 9.0 }).expect("a wall that can be drawn");
        let m = wall.measures();
        let v = closed_but(&d, bow);
        assert!((v - m.volume).abs() < bow * m.area, "{v} for {}", m.volume);
        let (most, areas) = off(&wall, &d, Point3::ORIGIN, Dir3::Z);
        assert!(most <= bow, "a triangle {most} off for {bow}");
        for (i, area) in areas.iter().enumerate() {
            // A flat face with a round side is off by up to the bow along it, a round one by its bow over its radius.
            let must = wall.face_area(i).unwrap();
            let off = match wall.face_surface(i) {
                Some(Surface::Cylinder(c)) => must * bow / c.radius,
                _ => bow * 2.0 * 0.5 * PI * 5150.0,
            };
            assert!((area - must).abs() <= off + 1e-6, "face {i}: {area} for {must}");
        }
    }
}

/// Run by hand for the time it takes: `cargo test --release -p ludwig-kernel -- --ignored --nocapture round_wall`.
#[test]
#[ignore = "a measurement"]
fn a_round_wall_of_many_windows_takes() {
    for n in [5, 20, 80] {
        let ways: Vec<_> = (0..n).map(|i| (90.0 * (f64::from(i) + 0.5) / f64::from(n), 900.0, 1200.0, 50.0)).collect();
        let wall = opened(&ways);
        let start = std::time::Instant::now();
        let d = wall.draw(Fineness { bow: 0.5, turn: 0.2 }).unwrap();
        let count: usize = d.faces.iter().map(|f| f.triangles.len()).sum();
        println!("{n} windows: {count} triangles in {:?}", start.elapsed());
    }
}

/// A damaged book asked for a shell 20 mm thick, 4 km across: 16,384 corners in one face. Each corner was held against all
/// 8,192 of the inner circle: 140 s without optimisation, now 7 s. The limit lies well between, for a slow or busy machine.
#[test]
fn a_very_wide_thin_ring_is_drawn_in_time() {
    let ring =
        Body::new(round_prism(&circle(0.0, 0.0, 2.05e6), &[circle(0.0, 0.0, 2.05e6 - 20.0)], 0.0, 90.0)).unwrap();
    let began = std::time::Instant::now();
    let d = ring.draw(Fineness { bow: 0.1, turn: 0.3 }).expect("a ring that can be drawn");
    let took = began.elapsed();
    assert!(d.faces.iter().any(|f| f.triangles.len() == 16_384), "both circles in as many parts as an arc may have");
    assert!(took.as_secs() < 60, "drawn in {took:?}");
}
