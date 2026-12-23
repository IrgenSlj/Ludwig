//! A smooth curve through points, held to what it promises, and an ellipse by its axes with what trims it.

use ludwig_math::num::{cos, sin};
use ludwig_math::tol::Tol;
use ludwig_math::vec::{Point2, Vec2};
use ludwig_plane::build::ellipse;
use ludwig_plane::curve::{Curve, Free, Refusal, Seg, Way};
use ludwig_plane::cut::{self, Fault};
use ludwig_plane::path::{Path, Refused, Span};
use ludwig_plane::smooth::{smooth, telling};
use proptest::prelude::*;
use std::f64::consts::{PI, TAU};

const T: Tol = Tol::RESOLUTION;

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn pieces(path: &Path) -> Vec<Free> {
    let free = |c: &Curve| if let Curve::Free(f) = c { *f } else { panic!("{c:?} is no free curve") };
    path.curves().iter().map(free).collect()
}

/// The direction and the bend are one where two pieces meet.
fn runs_on(a: &Free, b: &Free) {
    let turn = a.tangent(1.0).vec().cross(b.tangent(0.0).vec());
    assert!(turn.abs() < 1e-9 && a.tangent(1.0).vec().dot(b.tangent(0.0).vec()) > 0.0, "{turn}");
    let (u, v) = (a.bend(1.0), b.bend(0.0));
    assert!((u - v).abs() <= 1e-7 * (1.0 + u.abs()), "{u} and {v}");
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 300, ..ProptestConfig::default() })]

    #[test]
    fn it_goes_through_every_point_with_one_direction_and_one_bend(
        steps in prop::collection::vec((1.0..1000.0f64, -2.0..2.0f64), 2..40),
        closed in any::<bool>(),
    ) {
        // A walk that turns by less than two radians at a step, so that the curve nowhere stands still.
        let (mut at, mut way) = (p(0.0, 0.0), 0.0);
        let mut points = vec![at];
        for (long, turn) in steps {
            way += turn;
            at = at + Vec2::new(cos(way), sin(way)) * long;
            points.push(at);
        }
        prop_assume!(!closed || at.distance(points[0]) > 1.0);
        let path = smooth(&points, closed, T).unwrap();
        let made = pieces(&path);
        prop_assert_eq!(made.len(), points.len() - usize::from(!closed));
        for (f, q) in made.iter().zip(&points) {
            prop_assert_eq!(f.start(), *q);
        }
        made.windows(2).for_each(|w| runs_on(&w[0], &w[1]));
        let (first, last) = (&made[0], &made[made.len() - 1]);
        if closed {
            prop_assert!(path.closed());
            runs_on(last, first);
        } else {
            prop_assert_eq!(path.end(), at);
            prop_assert!(first.bend(0.0).abs() < 1e-9 && last.bend(1.0).abs() < 1e-9, "its ends are straight");
        }
    }
}

#[test]
fn points_on_a_circle_give_nearly_that_circle() {
    let round = |n: u32| -> Vec<Point2> {
        (0..n).map(|i| TAU * f64::from(i) / f64::from(n)).map(|a| p(100.0 * cos(a), 100.0 * sin(a))).collect()
    };
    let off = |n: u32| {
        let made = pieces(&smooth(&round(n), true, T).unwrap());
        let far = made.iter().flat_map(|f| (0..=50).map(|k| f.at(f64::from(k) / 50.0)));
        far.map(|q| (q.distance(Point2::ORIGIN) - 100.0).abs()).fold(0.0, f64::max)
    };
    // The error falls with the fourth power of the step.
    let (eight, sixteen) = (off(8), off(16));
    assert!(eight < 0.2 && (12.0..20.0).contains(&(eight / sixteen)), "{eight} {sixteen}");
    // Every quarter of a closed square's curve is the same one, turned.
    let square = pieces(&smooth(&round(4), true, T).unwrap());
    assert!(square.iter().all(|f| (f.length() - square[0].length()).abs() < 1e-9));
}

#[test]
fn a_short_step_beside_a_long_one_makes_no_loop() {
    let path = smooth(&[p(0.0, 0.0), p(1000.0, 0.0), p(1000.0, 10.0), p(0.0, 10.0)], false, T).unwrap();
    assert!(pieces(&path).iter().all(|f| f.crossing().is_none()));
    let b = path.curves()[1].bbox();
    assert!(b.max.x < 1020.0 && b.min.y > -5.0 && b.max.y < 15.0, "{b:?}");
}

#[test]
fn too_few_points_or_two_in_one_place_are_refused() {
    let two = [p(0.0, 0.0), p(10.0, 0.0)];
    assert_eq!(smooth(&two, false, T).unwrap().spans().collect::<Vec<_>>(), [Span::Line { to: two[1] }]);
    let refused = |span, why| Err(Refused { span, why });
    assert_eq!(smooth(&two, true, T), refused(0, Refusal::Degenerate));
    assert_eq!(smooth(&two[..1], false, T), refused(0, Refusal::Degenerate));
    assert_eq!(smooth(&[two[0], two[1], two[1]], false, T), refused(1, Refusal::Degenerate));
    assert_eq!(smooth(&[two[0], two[1], two[0]], true, T), refused(2, Refusal::Degenerate));
    assert_eq!(smooth(&[two[0], two[1], p(1e300, 1e300)], false, T), refused(1, Refusal::OutOfSpace));
    assert_eq!(smooth(&[two[0], p(3e7, 0.0), p(4e7, 9.0)], false, T).unwrap_err().why, Refusal::OutOfSpace);
}

#[test]
fn an_ellipse_by_its_axes_has_the_longer_one_first() {
    let wide = ellipse(p(10.0, 20.0), p(60.0, 20.0), 30.0, T).unwrap();
    let way = Way::Ellipse { center: p(10.0, 20.0), long: Vec2::new(50.0, 0.0), ratio: 0.6, ccw: true };
    let spans = [Span::Free { way, to: p(-40.0, 20.0) }, Span::Free { way, to: p(60.0, 20.0) }];
    assert_eq!(wide.spans().collect::<Vec<_>>(), spans);
    let tall = ellipse(p(10.0, 20.0), p(40.0, 20.0), 50.0, T).unwrap();
    assert_eq!((tall.start(), tall.curves()[0].at(1.0)), (p(10.0, 70.0), p(10.0, -30.0)));
    assert!((tall.curves()[0].at(0.5).distance(p(-20.0, 20.0))) < 1e-9, "counter-clockwise");
    assert_eq!(ellipse(p(0.0, 0.0), p(5.0, 0.0), 5.0, T).unwrap().circle().unwrap().radius(), 5.0);
    for (end, half) in [(p(0.0, 0.0), 5.0), (p(5.0, 0.0), 0.0)] {
        assert_eq!(ellipse(p(0.0, 0.0), end, half, T).unwrap_err().why, Refusal::Degenerate);
    }
    assert_eq!(ellipse(p(0.0, 0.0), p(5.0, 0.0), f64::NAN, T).unwrap_err().why, Refusal::OutOfSpace);
    assert_eq!(ellipse(p(0.0, 0.0), p(5.0, 0.0), 1e12, T).unwrap_err().why, Refusal::OutOfSpace);
}

/// What is left of an ellipse is one piece, wherever its two halves meet.
#[test]
fn a_whole_ellipse_is_trimmed_as_a_circle_is() {
    let path = ellipse(p(0.0, 0.0), p(50.0, 0.0), 30.0, T).unwrap();
    let whole: Curve = path.ellipse().unwrap().into();
    let wall = |x: f64| Curve::from(Seg::new(p(x, -100.0), p(x, 100.0), T).unwrap());
    let long = whole.length();
    for (near, walls, left) in [
        // The part taken holds the start, where the halves meet, or the join opposite, or neither.
        (p(50.0, 0.0), vec![30.0], (p(30.0, 24.0), p(30.0, -24.0))),
        (p(-50.0, 0.0), vec![30.0], (p(30.0, -24.0), p(30.0, 24.0))),
        (p(0.0, 30.0), vec![-30.0, 30.0], (p(-30.0, 24.0), p(30.0, 24.0))),
        (p(0.0, -30.0), vec![-30.0, 30.0], (p(30.0, -24.0), p(-30.0, -24.0))),
    ] {
        let made = cut::trim(&whole, near, walls.into_iter().map(wall), T).unwrap();
        let kept = made.after.unwrap();
        let ends = kept.ends().unwrap();
        assert!(made.before.is_none() && ends.0.distance(left.0) < 1e-6 && ends.1.distance(left.1) < 1e-6, "{ends:?}");
        assert!(kept.length() < long && kept.nearest(near).unwrap().1.distance(near) > 1.0);
    }
    // One place is not enough to cut at, and a wall that only touches gives one.
    let spoke = Curve::from(Seg::new(p(0.0, 0.0), p(0.0, 100.0), T).unwrap());
    assert_eq!(cut::trim(&whole, p(50.0, 0.0), [spoke], T), Err(Fault::NoBoundary));
    assert_eq!(cut::trim(&whole, p(-50.0, 0.0), [wall(50.0)], T), Err(Fault::NoBoundary));
    // A piece of one, or one with a line, is not whole.
    let Curve::Free(half) = path.curves()[0] else { unreachable!("it is an ellipse") };
    assert!((half.sweep() - PI).abs() < 1e-12);
    let spans = [Span::Free { way: half.way(), to: half.end() }, Span::Line { to: half.start() }];
    assert!(Path::new(half.start(), &spans, T).unwrap().ellipse().is_none());
}

/// A shaking hand's ring: a few of its points say it, and the curve through them stays by all of them.
#[test]
fn a_hand_s_line_is_told_by_few_points() {
    let drawn: Vec<Point2> = (0..=400)
        .map(|i| (f64::from(i) * TAU / 400.0, 100.0 + 0.4 * sin(f64::from(i) * 2.3)))
        .map(|(a, r)| p(r * cos(a), r * sin(a)))
        .collect();
    let told = telling(&drawn, 1.5);
    assert!(told.len() < 40 && told[0] == drawn[0] && told.last() == drawn.last(), "{}", told.len());
    let curve = smooth(&told, false, T).unwrap();
    let off =
        |q: &Point2| curve.curves().iter().map(|c| c.nearest(*q).unwrap().1.distance(*q)).fold(f64::MAX, f64::min);
    assert!(drawn.iter().map(off).fold(0.0, f64::max) < 3.0);
    // There and back: the far end tells it, and one point or none is no line.
    assert_eq!(telling(&[p(0.0, 0.0), p(9.0, 0.0), p(0.0, 0.0)], 1.0).len(), 3);
    assert_eq!((telling(&[], 1.0).len(), telling(&[p(1.0, 1.0)], 1.0).len()), (0, 1));
}
