//! Arcs that stand for a free curve in a solid: close to it, smooth from one to the next, and the same for any piece of an ellipse.

use crate::common::p;
use ludwig_math::num::{cos, sin};
use ludwig_math::tol::Tol;
use ludwig_math::vec::{Point2, Vec2};
use ludwig_plane::biarc::{WITHIN, smooth};
use ludwig_plane::curve::{Curve, Free, Way};
use proptest::prelude::*;
use std::f64::consts::{PI, TAU};

const T: Tol = Tol::RESOLUTION;

fn ellipse(center: Point2, long: Vec2, ratio: f64, from: f64, sweep: f64) -> Free {
    let at = |a: f64| center + long * cos(a) + long.perp() * (ratio * sin(a));
    Free::new(at(from), Way::Ellipse { center, long, ratio, ccw: sweep > 0.0 }, at(from + sweep), T).unwrap()
}

fn cubic([start, a, b, end]: [Point2; 4]) -> Free {
    Free::new(start, Way::Cubic { a, b }, end, T).unwrap()
}

fn any_cubic() -> impl Strategy<Value = Free> {
    // Ways out and in of about a third of its length each, to any side: arches, S-curves and near straight ones.
    let end = (300.0..9000.0f64, 0.0..TAU);
    (end, (0.1..0.6f64, -1.2..1.2f64), (0.1..0.6f64, -1.2..1.2f64)).prop_map(|((long, way), (out, a), (back, b))| {
        let on = |turn: f64| Vec2::new(cos(way + turn), sin(way + turn)) * long;
        let (start, end) = (p(1200.0, -700.0), p(1200.0, -700.0) + on(0.0));
        cubic([start, start + on(a) * out, end - on(b) * back, end])
    })
}

fn any_ellipse() -> impl Strategy<Value = Free> {
    (20.0..9000.0f64, 0.0..TAU, 0.1..1.0f64, 0.0..TAU, 0.05..6.2f64, any::<bool>()).prop_map(
        |(long, way, ratio, from, sweep, ccw)| {
            let long = Vec2::new(cos(way), sin(way)) * long;
            ellipse(p(-400.0, 900.0), long, ratio, from, if ccw { sweep } else { -sweep })
        },
    )
}

/// The way a curve runs at its start and at its end.
fn ways(c: &Curve) -> [Vec2; 2] {
    [0.0, 1.0].map(|t| c.tangent(t).vec())
}

fn length(curves: &[Curve]) -> f64 {
    curves.iter().map(Curve::length).sum()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn they_lie_along_the_curve_and_no_joint_shows(free in prop_oneof![any_cubic(), any_ellipse()]) {
        let arcs = smooth(&free, T).unwrap();
        prop_assert!(arcs.iter().all(|c| !matches!(c, Curve::Free(_))));
        prop_assert_eq!(arcs[0].ends().unwrap().0, free.start());
        prop_assert_eq!(arcs.last().unwrap().ends().unwrap().1, free.end());
        for c in &arcs {
            for k in 0..=8 {
                let q = c.at(f64::from(k) / 8.0);
                let off = free.nearest(q).1.distance(q);
                prop_assert!(off <= WITHIN, "{} off at {:?}", off, q);
            }
        }
        for w in arcs.windows(2) {
            let ([_, a], [b, _]) = (ways(&w[0]), ways(&w[1]));
            prop_assert!(a.perp().dot(b).abs() < 3e-5 && a.dot(b) > 0.0, "{:?} then {:?}", w[0], w[1]);
        }
        let off = (length(&arcs) - free.length()).abs();
        prop_assert!(off < 1e-4 * free.length() + WITHIN, "{} of {}", off, free.length());
        // The other way along it they are the same ones.
        let back = smooth(&free.reversed(), T).unwrap();
        prop_assert_eq!(back.len(), arcs.len());
        for (a, b) in arcs.iter().zip(back.iter().rev()) {
            prop_assert!(a.at(0.5).distance(b.at(0.5)) < 1e-7);
        }
    }

    #[test]
    fn a_piece_of_an_ellipse_lies_on_the_arcs_of_the_whole(piece in any_ellipse()) {
        let Way::Ellipse { center, long, ratio, .. } = piece.way() else { unreachable!() };
        let halves = [0.0, PI].map(|from| smooth(&ellipse(center, long, ratio, from, PI), T).unwrap()).concat();
        let arcs = smooth(&piece, T).unwrap();
        let own = |c: &&Curve| {
            !halves.iter().any(|h| {
                let (a, b) = (h.ends().unwrap(), c.ends().unwrap());
                let near = |p: Point2, q: Point2| p.distance(q) < 1e-7;
                (near(a.0, b.0) && near(a.1, b.1) || near(a.0, b.1) && near(a.1, b.0)) && near(h.at(0.5), c.at(0.5))
            })
        };
        // What it has of its own is at its ends.
        let first = arcs.iter().take_while(|c| own(c)).count();
        let last = arcs.iter().rev().take_while(|c| own(c)).count();
        prop_assert!(arcs.iter().filter(own).count() <= first + last);
        prop_assert!(first.min(last) <= 8, "{} and {} of {}", first, last, arcs.len());
    }
}

#[test]
fn an_oval_room_takes_so_many() {
    let count =
        |long: f64, ratio: f64| smooth(&ellipse(p(0.0, 0.0), Vec2::new(long, 0.0), ratio, 0.0, PI), T).unwrap().len();
    assert_eq!([count(3000.0, 0.6), count(300.0, 0.6), count(30.0, 0.6), count(9000.0, 0.2)], [92, 40, 20, 148]);
}

#[test]
fn what_is_nearly_straight_stays_a_few_pieces() {
    // 10 m long and bowed by 0.6 mm: its radius is wider than model space.
    let bowed = cubic([p(0.0, 0.0), p(3333.0, 0.8), p(6667.0, 0.8), p(10_000.0, 0.0)]);
    let straight = cubic([p(0.0, 0.0), p(3000.0, 0.0), p(6000.0, 0.0), p(10_000.0, 0.0)]);
    assert_eq!(smooth(&straight, T).unwrap().len(), 1);
    let many = smooth(&bowed, T).unwrap().len();
    assert!(many <= 128, "{many}");
}
