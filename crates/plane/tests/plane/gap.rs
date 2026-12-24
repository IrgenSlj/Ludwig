//! The distance between two curves, held against points close together on both.

use crate::common::any_curve;
use ludwig_math::tol::Tol;
use ludwig_math::vec::Point2;
use ludwig_plane::curve::{Arc, Circle, Curve, Seg};
use ludwig_plane::gap::gap;
use ludwig_plane::hit::hits;
use proptest::prelude::*;

const TOL: Tol = Tol::RESOLUTION;

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn arc(c: Point2, a: Point2, b: Point2) -> Curve {
    Arc::new(c, a, b, true, TOL).unwrap().into()
}

fn circle(c: Point2, r: f64) -> Curve {
    Circle::new(c, r, TOL).unwrap().into()
}

fn seg(a: Point2, b: Point2) -> Curve {
    Seg::new(a, b, TOL).unwrap().into()
}

#[test]
fn known_distances() {
    let o = p(0.0, 0.0);
    for (a, b, must) in [
        (seg(o, p(10.0, 0.0)), seg(p(4.0, 3.0), p(9.0, 8.0)), 3.0),
        (circle(o, 5.0), seg(p(8.0, -20.0), p(8.0, 20.0)), 3.0),
        (circle(o, 5.0), circle(p(12.0, 0.0), 4.0), 3.0),
        // One in the other: about one centre, and beside it.
        (circle(o, 5.0), circle(o, 2.0), 3.0),
        (circle(o, 10.0), circle(p(3.0, 0.0), 2.0), 5.0),
        // Two quarters about one centre that face away from each other.
        (arc(o, p(5.0, 0.0), p(0.0, 5.0)), arc(o, p(-3.0, 0.0), p(0.0, -3.0)), 34.0f64.sqrt()),
        (seg(o, p(10.0, 0.0)), seg(p(5.0, -5.0), p(5.0, 5.0)), 0.0),
    ] {
        for (one, other) in [(&a, &b), (&b, &a)] {
            let is = gap(one, other, TOL).unwrap();
            assert!((is - must).abs() < 1e-9, "{is} for {must}: {one:?} {other:?}");
        }
    }
}

/// The least distance from points of `a` to `b`, looked at closer and closer.
fn searched(a: &Curve, b: &Curve) -> f64 {
    let off = |t: f64| b.nearest(a.at(t)).map_or(f64::INFINITY, |(_, q)| q.distance(a.at(t)));
    const N: u32 = 400;
    let mut tried: Vec<(f64, f64)> = (0..=N).map(|i| f64::from(i) / f64::from(N)).map(|t| (off(t), t)).collect();
    ludwig_math::sorted::sort_by(&mut tried, |x, y| x.0.total_cmp(&y.0));
    let near = |&(_, t): &(f64, f64)| {
        let (mut t, mut step) = (t, 1.0 / f64::from(N));
        for _ in 0..40 {
            for next in [(t - step).max(0.0), (t + step).min(1.0)] {
                if off(next) < off(t) {
                    t = next;
                }
            }
            step *= 0.6;
        }
        off(t)
    };
    tried.iter().take(6).map(near).fold(f64::INFINITY, f64::min)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(3000))]

    #[test]
    fn any_two_curves(a in any_curve(), b in any_curve()) {
        let is = gap(&a, &b, TOL);
        if matches!(a, Curve::Free(_)) || matches!(b, Curve::Free(_)) {
            prop_assert_eq!(is, None);
            return Ok(());
        }
        let is = is.unwrap();
        prop_assert_eq!(gap(&b, &a, TOL), Some(is));
        if hits(&a, &b, TOL).is_empty() {
            let must = searched(&a, &b);
            prop_assert!((is - must).abs() < 1e-6 * must.max(1.0), "{} for {}", is, must);
        } else {
            prop_assert_eq!(is, 0.0);
        }
    }
}
