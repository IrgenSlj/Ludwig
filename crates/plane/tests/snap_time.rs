//! The budget that keeps a spatial index away (`docs/PLANE.md`, guard rail 2): one snap over 10,000 curves within
//! 1 ms at the 99th percentile. Timing needs a release build, so the test is run by hand:
//! `cargo test --release -p ludwig-plane --test snap_time -- --ignored --nocapture` (on wasm too).
#![allow(clippy::disallowed_methods)] // tests never reach the page modules: the standard sorts are fine here

use ludwig_math::tol::Tol;
use ludwig_math::vec::{Point2, Vec2};
use ludwig_plane::curve::{Arc, Circle, Curve, Free, Seg, Way};
use ludwig_plane::guide::Guide;
use ludwig_plane::snap::{Ask, Grid, Kinds, snap};
use std::time::Instant;

/// A 100 m square plan of walls up to 3 m, quarter arcs up to 1 m and columns up to 250 mm; with `free`, half ellipses and
/// cubics in the columns' place.
fn plan(free: bool) -> Vec<Curve> {
    let tol = Tol::RESOLUTION;
    let mut s: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut r = move || {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        (s >> 11) as f64 / (1u64 << 53) as f64
    };
    (0..10_000)
        .map(|i| {
            let c = Point2::new(r() * 1e5, r() * 1e5);
            match i % 3 {
                0 => Seg::new(c, c + Vec2::new(r() * 3000.0, r() * 3000.0), tol).unwrap().into(),
                1 => {
                    let rad = 100.0 + r() * 900.0;
                    Arc::new(c, c + Vec2::new(rad, 0.0), c + Vec2::new(0.0, rad), true, tol).unwrap().into()
                }
                2 if free => {
                    let long = Vec2::new(100.0 + r() * 900.0, r() * 300.0);
                    let way = if i % 2 == 0 {
                        Way::Ellipse { center: c, long, ratio: 0.2 + 0.7 * r(), ccw: true }
                    } else {
                        Way::Cubic { a: c + Vec2::new(0.0, r() * 900.0), b: c + Vec2::new(r() * 900.0, 0.0) }
                    };
                    Free::new(c + long, way, c - long, tol).unwrap().into()
                }
                _ => Circle::new(c, 50.0 + r() * 200.0, tol).unwrap().into(),
            }
        })
        .collect()
}

#[test]
#[ignore = "timing: run by hand in release"]
fn a_snap_over_ten_thousand_curves() {
    for free in [false, true] {
        timed(&plan(free), if free { "a third of them ellipses and cubics" } else { "straight and round" });
    }
}

fn timed(curves: &[Curve], what: &str) {
    // The polar set from the last point and the ortho pair through three points the cursor rested on.
    let mut guides = Guide::polar(Point2::new(5e4, 5e4), 15);
    for k in [11, 222, 3333] {
        guides.extend(Guide::ortho(curves[k].at(0.0)));
    }
    let mut ms: Vec<f64> = (0..500)
        .map(|k| {
            let c = curves[k * 37 % curves.len()].at(0.3);
            let ask = Ask {
                cursor: Point2::new(c.x + 3.0, c.y - 2.0),
                aperture: 10.0,
                kinds: Kinds::ALL,
                last: Some(Point2::new(5e4, 5e4)),
                grid: Some(Grid { origin: Point2::new(0.0, 0.0), step: 100.0 }),
                guides: &guides,
                tol: Tol::RESOLUTION,
            };
            let start = Instant::now();
            std::hint::black_box(snap(&ask, curves.iter().enumerate()));
            start.elapsed().as_secs_f64() * 1e3
        })
        .collect();
    ms.sort_by(f64::total_cmp);
    let (mean, p99) = (ms.iter().sum::<f64>() / ms.len() as f64, ms[ms.len() * 99 / 100]);
    println!("snap over 10,000 curves, {what}: mean {mean:.3} ms, p99 {p99:.3} ms");
    assert!(p99 <= 1.0, "past the budget: time for the spatial index");
}
