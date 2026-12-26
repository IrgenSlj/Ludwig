//! A spiral of arcs, held to the true curve it stands for.

use ludwig_math::num::{cos, sin};
use ludwig_math::tol::Tol;
use ludwig_math::vec::{Point2, Vec2};
use ludwig_plane::curve::Curve;
use ludwig_plane::path::Path;
use ludwig_plane::spiral::{Drawn, Fault, Spiral};
use proptest::prelude::*;
use std::f64::consts::TAU;

const T: Tol = Tol::RESOLUTION;

fn spiral(first: f64, radius: f64, turns: f64, arcs: u32) -> Spiral {
    let center = Point2::new(300.0, -200.0);
    Spiral { center, from: center + Vec2::new(0.6, 0.8) * first, radius, turns, arcs }
}

/// The true curve after so many turns, worked out by itself.
fn truly(s: &Spiral, turns: f64) -> Point2 {
    let out = s.from - s.center;
    let first = out.length();
    let start = if first > 0.0 { ludwig_math::num::atan2(out.y, out.x) } else { 0.0 };
    let r = first + (s.radius - first) * turns / s.turns.abs();
    let a = start + TAU * turns * s.turns.signum();
    s.center + Vec2::new(cos(a), sin(a)) * r
}

fn nearest(path: &Path, p: Point2) -> f64 {
    path.curves().iter().filter_map(|c| c.nearest(p)).map(|(_, q)| q.distance(p)).fold(f64::INFINITY, f64::min)
}

/// It is smooth, ends where it should, and the true curve lies as near as is told.
fn held(s: &Spiral, Drawn { path, stray }: &Drawn) {
    assert!(path.start().distance(truly(s, 0.0)) < 1e-6 && path.end().distance(truly(s, s.turns.abs())) < 1e-6);
    for two in path.curves().windows(2) {
        let (a, b) = (two[0].tangent(1.0).vec(), two[1].tangent(0.0).vec());
        assert!(a.cross(b).abs() < 1e-3 && a.dot(b) > 0.0, "it bends by {} where two arcs meet", a.cross(b));
    }
    let count = (5.0 * s.turns.abs() * f64::from(s.arcs)).ceil().min(500.0);
    for n in 0..=count as u32 {
        let off = nearest(path, truly(s, s.turns.abs() * f64::from(n) / count));
        assert!(off <= stray + 1e-6, "{off} off, told {stray}");
    }
}

#[test]
fn turns_lie_as_far_apart_as_they_should_and_the_middle_is_a_start() {
    let s = spiral(500.0, 2000.0, 3.0, 16);
    assert_eq!((s.apart(), Spiral::turns_apart(500.0, 2000.0, 500.0)), (500.0, 3.0));
    let drawn = s.draw(T).unwrap();
    held(&s, &drawn);
    assert_eq!(drawn.path.curves().len(), 48);
    assert!(drawn.path.curves().iter().all(|c| matches!(c, Curve::Arc(a) if a.ccw())));
    // Whole turns end on the ray they began on, to the bit.
    assert_eq!(drawn.path.end(), s.center + Vec2::new(0.6, 0.8) * 2000.0);
    // Twice the arcs, and it strays an eighth as far.
    let finer = Spiral { arcs: 32, ..s }.draw(T).unwrap();
    let share = drawn.stray / finer.stray;
    assert!((6.0..10.0).contains(&share), "{} and {}", drawn.stray, finer.stray);
    let middle = spiral(0.0, 2000.0, 2.5, 12);
    held(&middle, &middle.draw(T).unwrap());
}

/// Clockwise it is the same in a mirror, and inwards the same from its other end.
#[test]
fn it_runs_both_ways_round_in_and_out() {
    for (first, last) in [(500.0, 2000.0), (2000.0, 500.0), (2000.0, 0.0)] {
        for turns in [1.75, -1.75] {
            let s = spiral(first, last, turns, 16);
            let drawn = s.draw(T).unwrap();
            held(&s, &drawn);
            assert!(drawn.path.curves().iter().all(|c| matches!(c, Curve::Arc(a) if a.ccw() == (turns > 0.0))));
        }
    }
}

#[test]
fn what_is_no_spiral_is_refused() {
    let fault = |s: Spiral| s.draw(T).unwrap_err();
    assert_eq!(fault(spiral(500.0, 500.0, 2.0, 16)), Fault::Circle);
    assert_eq!(fault(spiral(500.0, -2.0, 2.0, 16)), Fault::Circle);
    for turns in [0.0, 100.5, f64::NAN, f64::INFINITY] {
        assert_eq!(fault(spiral(500.0, 900.0, turns, 16)), Fault::Turns);
    }
    for arcs in [0, 10, 17, 98] {
        assert_eq!(fault(spiral(500.0, 900.0, 2.0, arcs)), Fault::Arcs);
    }
    assert_eq!(fault(spiral(0.0, 1e-4, 1.0, 96)), Fault::Small);
    assert_eq!(fault(spiral(500.0, 1e7, 1.0, 16)), Fault::OutOfSpace);
    assert_eq!(fault(spiral(500.0, f64::NAN, 1.0, 16)), Fault::Circle);
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 100, ..ProptestConfig::default() })]

    #[test]
    fn the_true_curve_lies_as_near_as_is_told(
        first in prop_oneof![Just(0.0), 1.0..5000.0f64],
        last in prop_oneof![Just(0.0), 1.0..5000.0f64],
        turns in 0.05..6.0f64,
        cw in any::<bool>(),
        arcs in 6u32..=48,
    ) {
        prop_assume!((first - last).abs() > 0.5);
        let s = spiral(first, last, if cw { -turns } else { turns }, 2 * arcs);
        match s.draw(T) {
            Ok(drawn) => held(&s, &drawn),
            // Only what is a few mm wide, somewhere, is too small for its arcs.
            Err(why) => {
                let least = if first.min(last) > 0.0 { first.min(last) } else { s.apart() };
                prop_assert!(why == Fault::Small && least.min(s.apart()) < 20.0, "{why:?} of {s:?}");
            }
        }
    }
}
