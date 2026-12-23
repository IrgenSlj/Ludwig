use ludwig_math::curve::Line2;
use ludwig_math::num::{cos, sin};
use ludwig_math::oval::{Other, Oval};
use ludwig_math::vec::{Dir2, Point2, Vec2};
use proptest::prelude::*;
use std::f64::consts::TAU;

fn at(o: &Oval, a: f64) -> Point2 {
    o.center + o.long * cos(a) + o.long.perp() * (o.ratio * sin(a))
}

/// Above 0 outside the ellipse or on the left of the line, in about mm close to it.
fn off(other: &Other, p: Point2) -> f64 {
    match other {
        Other::Line(l) => l.dir.vec().cross(p - l.origin),
        Other::Oval(o) => {
            let (d, short) = (p - o.center, o.long.perp() * o.ratio);
            let u = Vec2::new(d.dot(o.long) / o.long.length_squared(), d.dot(short) / short.length_squared());
            let grows = Vec2::new(u.x / o.long.length(), u.y / short.length()).length();
            0.5 * (u.length_squared() - 1.0) / grows
        }
    }
}

fn round(x: f64, y: f64, r: f64) -> Oval {
    Oval { center: Point2::new(x, y), long: Vec2::new(r, 0.0), ratio: 1.0 }
}

fn on(o: &Oval, other: &Other, near: f64) -> Vec<Point2> {
    o.meets(other).into_iter().filter(|p| off(other, *p).abs() < near).collect()
}

#[test]
fn a_cross_of_two_ellipses_meets_four_times_and_a_touch_is_found() {
    let wide = Oval { center: Point2::ORIGIN, long: Vec2::new(5.0, 0.0), ratio: 0.6 };
    let high = Oval { center: Point2::ORIGIN, long: Vec2::new(0.0, 5.0), ratio: 0.6 };
    let found = on(&wide, &Other::Oval(high), 1e-9);
    // On the diagonals, where x² (1/25 + 1/9) = 1.
    let x = (225.0_f64 / 34.0).sqrt();
    assert_eq!(found.len(), 4, "{found:?}");
    assert!(found.iter().all(|p| (p.x.abs() - x).abs() < 1e-9 && (p.y.abs() - x).abs() < 1e-9));
    // It is as high as the circle beside it, and the line at its top touches it.
    assert!(
        on(&wide, &Other::Oval(round(8.0, 0.0, 3.0)), 1e-9).iter().any(|p| p.distance(Point2::new(5.0, 0.0)) < 1e-7)
    );
    let top = Line2 { origin: Point2::new(-9.0, 3.0), dir: Dir2::X };
    assert!(on(&wide, &Other::Line(top), 1e-9).iter().any(|p| p.distance(Point2::new(0.0, 3.0)) < 1e-7));
    assert!(on(&wide, &Other::Oval(round(20.0, 0.0, 3.0)), 1e-3).is_empty());
}

fn any_oval() -> impl Strategy<Value = Oval> {
    ((-50.0..50.0f64, -50.0..50.0f64), 1.0..80.0f64, 0.0..TAU, prop_oneof![Just(1.0), 0.002..1.0f64]).prop_map(
        |((x, y), r, turn, ratio)| Oval { center: Point2::new(x, y), long: Vec2::new(cos(turn), sin(turn)) * r, ratio },
    )
}

fn any_other() -> impl Strategy<Value = Other> {
    let line = (-50.0..50.0f64, -50.0..50.0f64, 0.0..TAU)
        .prop_map(|(x, y, a)| Line2 { origin: Point2::new(x, y), dir: Dir2::new(Vec2::new(cos(a), sin(a))).unwrap() });
    prop_oneof![any_oval().prop_map(Other::Oval), line.prop_map(Other::Line)]
}

proptest! {
    #[test]
    fn every_place_where_it_goes_over_is_found(o in any_oval(), other in any_other()) {
        let found = o.meets(&other);
        let steps = 2000u32;
        let places: Vec<Point2> = (0..=steps).map(|k| at(&o, TAU * f64::from(k) / f64::from(steps))).collect();
        for w in places.windows(2) {
            if off(&other, w[0]) * off(&other, w[1]) < 0.0 {
                let step = w[0].distance(w[1]);
                let there = |p: &&Point2| p.distance(w[0]) <= step + 1e-7 && p.distance(w[1]) <= step + 1e-7;
                let nearest = found.iter().filter(there).map(|p| off(&other, *p).abs()).fold(f64::MAX, f64::min);
                prop_assert!(nearest < 1e-7, "{:?} {nearest}", w);
            }
        }
    }
}
