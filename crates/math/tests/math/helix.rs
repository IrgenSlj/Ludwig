use ludwig_math::helix::Helix;
use ludwig_math::transform::Frame;
use ludwig_math::vec::{Dir3, Point3, Vec3};
use proptest::prelude::*;
use std::f64::consts::{PI, TAU};

fn upright(radius: f64, climb: f64, sweep: f64) -> Helix {
    Helix {
        axis: Frame::new(Point3::new(10.0, 20.0, 5.0), Dir3::Z, Some(Dir3::X)),
        radius,
        foot: 0.0,
        climb,
        from: 0.0,
        sweep,
    }
}

#[test]
fn a_helix_climbs_evenly_and_is_as_long_as_its_slope_unrolled() {
    let h = upright(1000.0, 3000.0 / TAU, 2.0 * TAU);
    let near = |a: Point3, b: Point3| assert!(a.distance(b) < 1e-9, "{a:?} {b:?}");
    near(h.at(0.0), Point3::new(1010.0, 20.0, 5.0));
    near(h.at(0.5 * PI), Point3::new(10.0, 1020.0, 755.0));
    near(h.ends()[1], Point3::new(1010.0, 20.0, 6005.0));
    near(h.middle(), Point3::new(1010.0, 20.0, 3005.0));
    assert!((h.length() - (2.0 * TAU * 1000.0_f64).hypot(6000.0)).abs() < 1e-8);
    let b = h.bounds();
    near(b.min, Point3::new(-990.0, -980.0, 5.0));
    near(b.max, Point3::new(1010.0, 1020.0, 6005.0));
}

#[test]
fn the_nearest_place_is_on_the_right_turn() {
    let h = upright(1000.0, 3000.0 / TAU, 3.0 * TAU);
    // Beside the second turn, from outside and from within; on the axis every way out is alike, and the height tells.
    for (out, turn) in [(1200.0, 1.0), (700.0, 2.0)] {
        let p = Point3::new(10.0 + out, 20.0, 5.0 + 3000.0 * turn);
        assert!(
            (h.nearest(p) - turn * TAU).abs() < 1e-9 && (h.distance(p) - (out - 1000.0_f64).abs()) < 1e-9,
            "{}",
            h.nearest(p)
        );
    }
    let on = h.nearest(Point3::new(10.0, 20.0, 5.0 + 4500.0));
    assert!((on - 1.5 * TAU).abs() < 1e-9, "{on}");
    // Past its ends an end is nearest.
    assert_eq!(h.nearest(Point3::new(1010.0, -80.0, -900.0)), 0.0);
}

fn helix() -> impl Strategy<Value = Helix> {
    let axis = ([-1.0..1.0_f64, -1.0..1.0, -1.0..1.0], [-500.0..500.0_f64, -500.0..500.0, -500.0..500.0]);
    (axis, 10.0..5000.0_f64, -2000.0..2000.0_f64, -4.0..4.0_f64, 0.1..15.0_f64).prop_filter_map(
        "an axis has a direction",
        |((z, o), radius, climb, from, sweep)| {
            let axis = Frame::new(Point3::new(o[0], o[1], o[2]), Dir3::new(Vec3::new(z[0], z[1], z[2]))?, None);
            Some(Helix { axis, radius, foot: 30.0, climb, from, sweep })
        },
    )
}

const PLACES: u32 = 4000;

/// Places all along it, close to each other.
fn places(h: Helix) -> impl Iterator<Item = Point3> {
    (0..=PLACES).map(move |k| h.at(h.from + h.sweep * f64::from(k) / f64::from(PLACES)))
}

proptest! {
    #[test]
    fn no_place_on_it_is_nearer_than_the_nearest(h in helix(), p in [-6000.0..6000.0_f64, -6000.0..6000.0, -6000.0..6000.0]) {
        let p = Point3::new(p[0], p[1], p[2]);
        let (t, far) = (h.nearest(p), h.distance(p));
        prop_assert!(t >= h.from && t <= h.from + h.sweep);
        let least = places(h).map(|q| q.distance(p)).fold(f64::INFINITY, f64::min);
        prop_assert!(far <= least + 1e-6, "{far} at {t}, but {least}");
    }

    #[test]
    fn it_reaches_as_far_as_its_places_do(h in helix(), n in [-1.0..1.0_f64, -1.0..1.0, -1.0..1.0]) {
        let n = Vec3::new(n[0], n[1], n[2]);
        let (low, high) = h.reach(n);
        let all: Vec<f64> = places(h).map(|q| (q - h.axis.origin).dot(n)).collect();
        let (least, most) = (all.iter().copied().fold(f64::INFINITY, f64::min), all.iter().copied().fold(f64::NEG_INFINITY, f64::max));
        // Between two places it goes on by less than they lie apart, and turns back within that.
        let step = h.sweep / f64::from(PLACES);
        let slack = 1e-6 + 0.5 * h.radius * step * step * n.length();
        prop_assert!(low <= least + 1e-6 && low >= least - slack, "{low} {least}");
        prop_assert!(high >= most - 1e-6 && high <= most + slack, "{high} {most}");
    }

    #[test]
    fn it_keeps_to_its_chord_within_its_bow(h in helix(), part in 0.01..3.1_f64) {
        let sweep = part.min(h.sweep);
        let h = Helix { sweep, ..h };
        let [a, b] = h.ends();
        let most = (0..=64).map(|k| f64::from(k) / 64.0).map(|t| h.at(h.from + sweep * t).distance(a.lerp(b, t)));
        prop_assert!(most.fold(0.0, f64::max) <= h.bow(sweep) + 1e-6);
    }
}
