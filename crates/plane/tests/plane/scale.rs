//! Scales with a size of their own along each axis: a circle becomes an ellipse and comes back a circle, what an axis leaves alone
//! keeps its bits, every place of a path goes where the scale takes it, and what turns over or leans is refused.

use crate::common::p;
use ludwig_math::angle::{degree, rotate};
use ludwig_math::area::loop_area;
use ludwig_math::tol::Tol;
use ludwig_math::vec::{Point2, Vec2};
use ludwig_plane::curve::{Circle, Curve, Refusal, Way};
use ludwig_plane::path::{Path, Span};
use ludwig_plane::scale::Scale;
use proptest::prelude::*;
use std::f64::consts::PI;

const TOL: Tol = Tol::RESOLUTION;

fn scale(x: f64, y: f64) -> Scale {
    Scale::new(Point2::ORIGIN, x, y).unwrap()
}

fn round(center: Point2, radius: f64) -> Path {
    Path::from_circle(Circle::new(center, radius, TOL).unwrap(), TOL).unwrap()
}

/// How far a place lies from the nearest curve of a path.
fn off(path: &Path, at: Point2) -> f64 {
    let far = |c: &Curve| c.nearest(at).map_or(f64::INFINITY, |(_, on)| on.distance(at));
    path.curves().iter().map(far).fold(f64::INFINITY, f64::min)
}

fn area(path: &Path) -> f64 {
    let corners: Vec<Point2> = path.curves().iter().map(|c| c.at(0.0)).collect();
    let ways: Vec<_> = path.curves().iter().map(Curve::way).collect();
    loop_area(&corners, &ways, TOL).unwrap()
}

/// A line, a quarter round, a cubic and a turned half ellipse, back to where it starts.
fn mixed() -> Path {
    let long = rotate(Vec2::new(500.0, 0.0), degree(30));
    let from = p(1200.0, 1500.0);
    let spans = [
        Span::Line { to: p(1000.0, 0.0) },
        Span::Arc { center: p(1000.0, 200.0), to: p(1200.0, 200.0), ccw: true },
        Span::Free { way: Way::Cubic { a: p(1500.0, 600.0), b: p(900.0, 900.0) }, to: from },
        Span::Free { way: Way::Ellipse { center: from - long, long, ratio: 0.4, ccw: true }, to: from - long * 2.0 },
        Span::Line { to: p(0.0, 0.0) },
    ];
    Path::new(Point2::ORIGIN, &spans, TOL).unwrap()
}

#[test]
fn a_circle_becomes_an_ellipse_and_comes_back_a_circle() {
    let drawn = round(p(300.0, 100.0), 50.0);
    let wide = scale(2.0, 1.0).path(&drawn, TOL).unwrap();
    let whole = wide.ellipse().expect("one whole ellipse");
    let Way::Ellipse { center, long, ratio, .. } = whole.way() else { panic!("an ellipse") };
    assert_eq!((center, long, ratio), (p(600.0, 100.0), Vec2::new(100.0, 0.0), 0.5));
    assert!((area(&wide) - PI * 100.0 * 50.0).abs() < 1e-6);
    // The long axis is the one that was made longer, on either side.
    let tall = scale(1.0, 3.0).path(&drawn, TOL).unwrap().ellipse().unwrap();
    let Way::Ellipse { long, ratio, .. } = tall.way() else { panic!("an ellipse") };
    assert_eq!((long.x.abs(), long.y.abs()), (0.0, 150.0));
    assert!((ratio - 1.0 / 3.0).abs() < 1e-15);
    let back = scale(0.5, 1.0).path(&wide, TOL).unwrap();
    let circle = back.circle().expect("round again, and whole");
    assert_eq!((circle.center(), circle.radius()), (p(300.0, 100.0), 50.0));
    assert!((area(&back) - area(&drawn)).abs() < 1e-6);
    assert_eq!(scale(3.0, 3.0).path(&drawn, TOL).unwrap().circle().map(|c| c.radius()), Some(150.0));
}

#[test]
fn what_an_axis_leaves_alone_keeps_its_bits() {
    let by = Scale::new(p(0.1, 0.7), 1.5, 1.0).unwrap();
    let y = 0.1 + 0.2;
    assert_eq!(by.point(p(4.0, y)).y.to_bits(), y.to_bits());
    let level = Path::new(p(0.0, y), &[Span::Line { to: p(900.0, y) }], TOL).unwrap();
    let longer = by.path(&level, TOL).unwrap();
    assert_eq!((longer.start().y, longer.end().y), (y, y));
    assert!((longer.curves()[0].length() - 1350.0).abs() < 1e-9);
}

#[test]
fn a_path_keeps_its_spans_and_its_area_grows_by_both() {
    let drawn = mixed();
    let by = Scale::new(p(100.0, 100.0), 1.7, 0.6).unwrap();
    let made = by.path(&drawn, TOL).unwrap();
    assert_eq!(made.curves().len(), drawn.curves().len());
    assert!(made.closed());
    assert!((area(&made) / (area(&drawn) * 1.7 * 0.6) - 1.0).abs() < 1e-9);
}

#[test]
fn a_scale_that_leans_or_turns_over_is_refused() {
    let at = Point2::ORIGIN;
    for [x, y] in [[0.0, 1.0], [-1.0, 1.0], [-1.0, -1.0]] {
        assert_eq!(Scale::new(at, x, y), Err(Refusal::Degenerate));
    }
    assert_eq!(Scale::new(at, f64::NAN, 1.0), Err(Refusal::OutOfSpace));
    let leans = [Vec2::new(1.0, 0.0), Vec2::new(0.3, 1.0)];
    assert_eq!(Scale::turned(at, leans), Err(Refusal::Degenerate));
    assert_eq!(scale(2.0, 2.0).even(), Some(2.0));
    assert_eq!(scale(2.0, 1.0).even(), None);
}

proptest! {
    /// By any two sizes along any two directions square to each other: each place of the path goes on to the path that is made, and
    /// a scale by the sizes turned over brings it back.
    #[test]
    fn every_place_goes_where_the_scale_takes_it(
        long in 0.05..20.0f64, short in 0.05..20.0f64, turned in 0..90i32, t in 0.0..1.0f64
    ) {
        let along = [degree(turned).vec(), degree(turned + 90).vec()];
        let both = |a: f64, b: f64| {
            let go = |v: Vec2| along[0] * (a * v.dot(along[0])) + along[1] * (b * v.dot(along[1]));
            Scale::turned(p(40.0, -70.0), [go(Vec2::new(1.0, 0.0)), go(Vec2::new(0.0, 1.0))]).unwrap()
        };
        let (by, back) = (both(long, short), both(1.0 / long, 1.0 / short));
        let drawn = mixed();
        let made = by.path(&drawn, TOL).unwrap();
        for c in drawn.curves() {
            let at = c.at(t);
            prop_assert!(off(&made, by.point(at)) < 1e-6, "{}", off(&made, by.point(at)));
        }
        let again = back.path(&made, TOL).unwrap();
        for c in drawn.curves() {
            prop_assert!(off(&again, c.at(t)) < 1e-6);
        }
    }
}
