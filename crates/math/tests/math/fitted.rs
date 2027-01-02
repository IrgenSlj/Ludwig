//! The fitted curve: how near it lies to what it stands for, with how many pieces, and what it answers about itself.

use ludwig_math::fitted::{Fitted, Place};
use ludwig_math::num::{cos, sin};
use ludwig_math::oval::Form;
use ludwig_math::vec::{Dir3, Point3, Vec3};
use proptest::prelude::*;
use std::f64::consts::TAU;

/// Where a pipe `r` thick along y goes through a wider one, `wide`, along z: the ring on the side of x above zero.
fn pipe(r: f64, wide: f64, aside: f64) -> impl Fn(f64) -> Place {
    move |t| {
        let (y, z) = (r * cos(t) + aside, r * sin(t));
        let x = (wide * wide - y * y).sqrt();
        let (dy, dz) = (-r * sin(t), r * cos(t));
        Place { at: Point3::new(x, y, z), speed: Vec3::new(-y * dy / x, dy, dz) }
    }
}

/// One branch of the curve in which a plane beside the axis cuts a cone.
fn open(off: f64, grows: f64) -> impl Fn(f64) -> Place {
    move |x| {
        let far = (x * x + off * off).sqrt();
        Place { at: Point3::new(x, off, far / grows), speed: Vec3::new(1.0, 0.0, x / far / grows) }
    }
}

/// The farthest the curve gets from what `off` measures, at many places on every piece.
fn strays(c: &Fitted, off: impl Fn(Point3) -> f64) -> f64 {
    (0..=c.count() * 40).map(|i| off(c.at(i as f64 / 40.0))).fold(0.0, f64::max)
}

#[test]
fn a_ring_between_two_pipes_is_near_both() {
    for (r, wide, aside, most) in
        [(30.0, 50.0, 0.0, 80), (30.0, 31.0, 0.0, 200), (1.0, 500.0, 0.0, 16), (400.0, 1000.0, 300.0, 200)]
    {
        let c = Fitted::to(pipe(r, wide, aside), [0.0, TAU], 1e-6).unwrap();
        let one = strays(&c, |p| ((p.y - aside).hypot(p.z) - r).abs());
        let two = strays(&c, |p| (p.x.hypot(p.y) - wide).abs());
        assert!(one <= 1e-6 && two <= 1e-6, "{one} {two} for {r} in {wide}");
        assert!(c.count() <= most, "{} pieces for {r} in {wide}", c.count());
    }
}

#[test]
fn an_open_cut_of_a_cone_is_near_it() {
    for (off, grows, wide, most) in [(100.0, 0.2, 200.0, 24), (0.5, 1.0, 400.0, 90), (300.0, 0.01, 10.0, 4)] {
        let c = Fitted::to(open(off, grows), [-wide, wide], 1e-6).unwrap();
        let far = strays(&c, |p| (p.y - off).abs().max((p.x.hypot(p.y) - grows * p.z).abs()));
        assert!(far <= 1e-6, "{far} at {off}, {grows}");
        assert!(c.count() <= most, "{} pieces at {off}, {grows}", c.count());
        assert_eq!(c.ends(), [-wide, wide].map(|x| open(off, grows)(x).at));
    }
}

#[test]
fn a_straight_way_is_one_piece() {
    let way = Vec3::new(3.0, -4.0, 12.0);
    let c = Fitted::to(|t| Place { at: Point3::ORIGIN + way * t, speed: way }, [0.0, 1.0], 1e-6).unwrap();
    assert_eq!(c.count(), 1);
    assert!((c.length() - 13.0).abs() < 1e-12);
}

#[test]
fn a_corner_is_no_curve() {
    let bent = |t: f64| Place { at: Point3::new(t, t.abs(), 0.0), speed: Vec3::new(1.0, t.signum(), 0.0) };
    assert!(Fitted::to(bent, [-1.0, 1.7], 1e-6).is_none());
    assert!(Fitted::new(vec![Point3::ORIGIN; 5]).is_none());
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(200))]

    /// The nearest point, the reach, the box and a part, each against many places looked at one by one.
    #[test]
    fn it_knows_where_it_goes(
        r in 1.0..40.0f64, more in 1.02..4.0f64, p in prop::array::uniform3(-80.0..80.0f64), n in prop::array::uniform3(-1.0..1.0f64),
        ends in prop::array::uniform2(0.0..1.0f64),
    ) {
        let c = Fitted::to(pipe(r, r * more, 0.0), [0.0, TAU], 1e-6).unwrap();
        let all: Vec<Point3> = (0..=c.count() * 50).map(|i| c.at(i as f64 / 50.0)).collect();
        let p = Point3::new(p[0], p[1], p[2]);
        let least = all.iter().map(|q| q.distance(p)).fold(f64::INFINITY, f64::min);
        let far = c.distance(p);
        prop_assert!(far <= least + 1e-9 && far > least - 0.05 * r, "{far} for {least}");
        let n = Vec3::new(n[0], n[1], n[2]);
        let (low, high) = c.reach(n);
        let looked = all.iter().map(|q| q.to_vec().dot(n)).fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), x| (a.min(x), b.max(x)));
        prop_assert!(low <= looked.0 + 1e-9 && high >= looked.1 - 1e-9 && high - looked.1 < 0.05 * r, "{low} {high} {looked:?}");
        let b = c.bounds();
        prop_assert!(all.iter().all(|q| b.contains(*q, ludwig_math::tol::Tol::RESOLUTION)));
        // A part, over the place where it begins if the second end comes first, is on the whole and ends where it is asked to.
        prop_assume!((ends[0] - ends[1]).abs() > 1e-3);
        let ends = ends.map(|t| t * c.whole());
        let part = c.part(ends).unwrap();
        let [a, b] = part.ends();
        prop_assert!(a.distance(c.at(ends[0])) < 1e-9 && b.distance(c.at(ends[1])) < 1e-9);
        prop_assert!(strays(&part, |q| c.distance(q)) < 1e-9);
        let rest = c.part([ends[1], ends[0]]).unwrap();
        prop_assert!((part.length() + rest.length() - c.length()).abs() < 1e-6 * r);
        prop_assert_eq!(part.reversed().reversed(), part);
    }

    /// Cut a rounding past the end of a piece, it has no piece without a length there.
    #[test]
    fn a_part_has_no_piece_of_no_length(r in 1.0..40.0f64, more in 1.02..4.0f64, at in 1usize..9, off in -1e-13..1e-13f64) {
        let c = Fitted::to(pipe(r, r * more, 0.0), [0.0, TAU], 1e-6).unwrap();
        for ends in [[0.0, at as f64 + off], [at as f64 + off, c.whole()]] {
            let part = c.part(ends).unwrap();
            prop_assert!(part.pieces().all(|[a, _, _, b]| a.distance(b) > 1e-6));
        }
        // However short a stretch of a ring is, it is not the whole of it.
        let (_, bow) = c.chord([at as f64, at as f64 + 1e-10]);
        prop_assert!(bow < 1e-6, "{bow}");
    }

    /// Where it meets a plane and a round bar, against the changes of side seen from place to place.
    #[test]
    fn it_finds_where_it_meets_a_surface(
        r in 1.0..40.0f64, more in 1.02..4.0f64, o in prop::array::uniform3(-30.0..30.0f64), n in prop::array::uniform3(-1.0..1.0f64),
        wide in 1.0..60.0f64,
    ) {
        let c = Fitted::to(pipe(r, r * more, 0.0), [0.0, TAU], 1e-6).unwrap();
        let (o, Some(z)) = (Point3::new(r * more + o[0], o[1], o[2]), Dir3::new(Vec3::new(n[0], n[1], n[2]))) else { return Ok(()) };
        let x = z.any_perpendicular();
        let y = z.vec().cross(x.vec());
        let flat = Form { origin: o, squares: vec![], line: z.vec(), level: 0.0 };
        let round = Form { origin: o, squares: vec![(1.0, x.vec()), (1.0, y)], line: Vec3::ZERO, level: -wide * wide };
        let value = |f: &Form, p: Point3| {
            f.squares.iter().map(|(k, w)| k * w.dot(p - f.origin).powi(2)).sum::<f64>() + f.line.dot(p - f.origin) + f.level
        };
        for (form, slack) in [(&flat, 1e-9), (&round, 1e-7)] {
            let stops = c.stops(form);
            prop_assert!(stops.windows(2).all(|w| w[0] < w[1]) && stops[0] == 0.0 && stops[stops.len() - 1] == c.whole());
            // From one to the next it never changes side.
            for w in stops.windows(2) {
                let all: Vec<f64> = (0..=20).map(|i| value(form, c.at(w[0] + (w[1] - w[0]) * f64::from(i) / 20.0))).collect();
                prop_assert!(all.iter().all(|v| *v > -slack) || all.iter().all(|v| *v < slack), "{all:?}");
            }
        }
    }
}
