//! What a body of many faces takes to be cut: a folded plate, as a metal deck.

use crate::rig::{Ring, prism, rect};
use ludwig_kernel::{Body, Join, join};

/// A plate with so many folds, each 200 wide and 50 high, 21,900 long.
fn deck(folds: usize) -> Body {
    let low = (0..folds).flat_map(|i| {
        let x = 200.0 * i as f64;
        [(x, 0.0), (x + 80.0, 0.0), (x + 100.0, 50.0), (x + 180.0, 50.0)]
    });
    let end = 200.0 * folds as f64;
    let mut ring: Ring = low.chain([(end, 0.0)]).collect();
    let high: Ring = ring.iter().rev().map(|(x, y)| (*x, y + 1.0)).collect();
    ring.extend(high);
    Body::new(prism(&ring, &[], 0.0, 21_900.0)).unwrap()
}

/// What a box 15,000 long takes of it, 130 clear of both its sides, or leaves.
fn taken(folds: usize, how: Join) -> (Body, Body) {
    let (plate, wide) = (deck(folds), 200.0 * folds as f64);
    let tool = Body::new(prism(&rect(130.0, -100.0, wide - 130.0, 200.0), &[], 1000.0, 15_000.0)).unwrap();
    let made = join(&plate, &tool, how).unwrap().body;
    (plate, made)
}

/// It is 1 thick, measured upright: so as wide as it is, whatever its folds.
#[test]
fn a_folded_plate_is_cut() {
    for folds in [3, 25] {
        let wide = 200.0 * folds as f64;
        let part = (wide - 260.0) * 15_000.0;
        let (plate, common) = taken(folds, Join::Common);
        let (_, left) = taken(folds, Join::Cut);
        for (what, body, want) in [("common", common, part), ("cut", left, wide * 21_900.0 - part)] {
            let got = body.measures().volume;
            assert!((got - want).abs() < 1e-9 * want, "{folds} {what}: {got}, not {want}");
            assert!(body.counts().faces > plate.counts().faces / 2, "{folds} {what}");
        }
    }
}

/// The time goes up with the faces and no faster: each edge has a list of its own places (2027-01-02: 100 folds 11 ms and 400 folds 44; before,
/// 14 and 102).
#[test]
#[ignore = "a measurement"]
fn how_long_a_folded_plate_takes() {
    for folds in [25, 50, 100, 200, 400] {
        for how in [Join::Common, Join::Cut] {
            let once = |_| {
                let from = std::time::Instant::now();
                taken(folds, how);
                from.elapsed().as_secs_f64() * 1e3
            };
            println!(
                "FOLDS {folds:4} {how:?} {:8.2} ms, the bodies made too",
                (0..5).map(once).fold(f64::INFINITY, f64::min)
            );
        }
    }
}
