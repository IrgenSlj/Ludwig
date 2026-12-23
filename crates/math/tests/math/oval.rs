use ludwig_math::curve::Line2;
use ludwig_math::free::{Free, Way};
use ludwig_math::num::{cos, sin};
use ludwig_math::oval::{Form, Other, Oval, OvalArc, cubic_meets};
use ludwig_math::vec::{Dir2, Point2, Point3, Vec2, Vec3};
use proptest::prelude::*;
use std::f64::consts::{PI, TAU};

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
    /// The nearest point, the reach and the places on a surface, against a walk along the arc in small steps.
    #[test]
    fn a_piece_in_space_is_asked_as_a_fine_walk_along_it(
        (long, from, sweep) in (1.0f64..8.0, 0.0f64..TAU, 0.1f64..6.2),
        p in prop::array::uniform3(-12.0f64..12.0),
        n in prop::array::uniform3(-1.0f64..1.0),
        (radius, k) in (1.0f64..6.0, -1.0f64..1.0),
    ) {
        let arc = OvalArc {
            center: Point3::new(1.0, 2.0, 3.0),
            long: Vec3::new(0.0, 0.6, 0.8) * long,
            short: Vec3::new(0.0, -0.8, 0.6),
            from,
            sweep,
        };
        let (p, n) = (Point3::new(p[0], p[1], p[2]), Vec3::new(n[0], n[1], n[2]));
        let walk: Vec<Point3> = (0..=4000).map(|i| arc.at(from + sweep * f64::from(i) / 4000.0)).collect();
        let near = walk.iter().map(|q| q.distance(p)).fold(f64::INFINITY, f64::min);
        prop_assert!((0.0..=1e-4 * long).contains(&(near - arc.distance(p) + 1e-12)), "{near} for {}", arc.distance(p));
        prop_assert!(arc.at(arc.foot(p)).distance(p) <= arc.distance(p) + 1e-12);
        let along = |q: &Point3| (*q - arc.center).dot(n);
        let (low, high) = arc.reach(n);
        let seen = walk.iter().map(along).fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), x| (a.min(x), b.max(x)));
        prop_assert!((seen.0 - low).abs() < 1e-4 && (high - seen.1).abs() < 1e-4 && low <= seen.0 + 1e-12);
        // A cylinder, a cone or what looks like neither, about `p`: between two stops it only rises or falls.
        let squares = vec![(1.0, Vec3::new(1.0, 0.0, 0.0)), (1.0, Vec3::new(0.0, 1.0, 0.0)), (k, Vec3::new(0.0, 0.0, 1.0))];
        let form = Form { origin: p, squares, line: n, level: -radius * radius };
        let of = |t: f64| {
            let q = arc.at(t) - p;
            q.x * q.x + q.y * q.y + k * q.z * q.z + n.dot(q) - radius * radius
        };
        let stops = arc.stops(&form);
        prop_assert!(stops[0] == from && *stops.last().unwrap() == from + sweep);
        for w in stops.windows(2) {
            let (a, b) = (of(w[0]), of(w[1]));
            prop_assert!(a * b >= -1e-9, "it passes zero between {} and {}", w[0], w[1]);
            for i in 1..10 {
                let x = of(w[0] + (w[1] - w[0]) * f64::from(i) / 10.0);
                prop_assert!(x >= a.min(b) - 1e-9 && x <= a.max(b) + 1e-9);
            }
        }
    }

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

/// A part of an ellipse in space is as long as a fine walk along it, by the rule of Simpson.
#[test]
fn a_piece_in_space_is_as_long_as_its_integral() {
    let of = |long: f64, from: f64, sweep: f64| OvalArc {
        center: Point3::new(3.0, 1.0, 4.0),
        long: Vec3::new(0.0, 0.6, 0.8) * long,
        short: Vec3::new(0.0, -0.8, 0.6) * 200.0,
        from,
        sweep,
    };
    for (long, from, sweep) in [(200.1, 0.0, TAU), (313.0, 0.3, 2.0), (436.4, 5.0, 6.0), (4000.0, 1.0, PI)] {
        let arc = of(long, from, sweep);
        let n = 20_000;
        let speed = |i: i32| {
            let t = from + sweep * f64::from(i) / f64::from(n);
            Vec2::new(long * t.sin(), 200.0 * t.cos()).length()
        };
        let sum: f64 = (0..=n).map(|i| speed(i) * [2.0, 4.0][i as usize % 2]).sum::<f64>() - speed(0) - speed(n);
        let want = sum * sweep / f64::from(3 * n);
        assert!((arc.length() / want - 1.0).abs() < 1e-12, "{} for {want}", arc.length());
        let [p, q] = arc.ends();
        assert!(p.distance(arc.at(from)) < 1e-12 && q.distance(arc.at(from + sweep)) < 1e-12);
    }
}

proptest! {
    /// Every place where a cubic passes a line or an ellipse, seen by walking along it, is among those found, and each
    /// of them lies on it.
    #[test]
    fn a_cubic_meets_all_it_passes(
        p in prop::array::uniform4((-9.0..9.0f64, -9.0..9.0f64)), c in (-3.0..3.0f64, -3.0..3.0f64), long in 1.0..6.0f64,
        turn in 0.0..6.2f64, ratio in 0.2..1.0f64, line in any::<bool>(),
    ) {
        let p = p.map(|(x, y)| Point2::new(x, y));
        let (center, v) = (Point2::new(c.0, c.1), Vec2::new(turn.cos(), turn.sin()));
        let other = if line {
            Other::Line(Line2 { origin: center, dir: Dir2::new(v).unwrap() })
        } else {
            Other::Oval(Oval { center, long: v * long, ratio })
        };
        let free = Free::through(p[0], Way::Cubic { a: p[1], b: p[2] }, p[3]);
        let found = cubic_meets(&p, &other);
        for q in &found {
            prop_assert!(free.nearest(*q).1.distance(*q) < 1e-6, "{q:?}");
        }
        let walk: Vec<Point2> = (0..=2000).map(|i| free.at(f64::from(i) / 2000.0)).collect();
        for w in walk.windows(2).filter(|w| (off(&other, w[0]) > 0.0) != (off(&other, w[1]) > 0.0)) {
            let near = |q: &&Point2| q.distance(w[0]).min(q.distance(w[1])) <= w[0].distance(w[1]) + 1e-9;
            prop_assert!(found.iter().filter(near).any(|q| off(&other, *q).abs() < 1e-9), "{w:?} {found:?}");
        }
    }
}
