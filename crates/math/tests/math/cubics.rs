//! Where two cubics meet, against a walk along both in small steps.

use crate::p;
use ludwig_math::cubics::cubics_meet;
use ludwig_math::vec::Point2;
use proptest::prelude::*;

fn at([p, a, b, q]: &[Point2; 4], t: f64) -> Point2 {
    let (m, n) = (a.lerp(*b, t), p.lerp(*a, t));
    n.lerp(m, t).lerp(m.lerp(b.lerp(*q, t), t), t)
}

/// How far off a curve a point lies. It may pass by twice: every place where a walk along it is nearest is looked at closely.
fn off(c: &[Point2; 4], p: Point2) -> f64 {
    let far = |t: f64| at(c, t.clamp(0.0, 1.0)).distance(p);
    let step = 1.0 / 2000.0;
    let mut least = f64::MAX;
    for t in (0..=2000).map(|k| f64::from(k) * step).filter(|t| far(*t) <= far(t - step).min(far(t + step))) {
        let (mut a, mut b) = ((t - step).max(0.0), (t + step).min(1.0));
        for _ in 0..60 {
            let (s, t) = (a + (b - a) / 3.0, b - (b - a) / 3.0);
            if far(s) < far(t) { b = t } else { a = s }
        }
        least = least.min(far(0.5 * (a + b)));
    }
    least
}

#[test]
fn two_that_wave_meet_seven_times_and_one_along_itself_never() {
    let one = [p(0.0, 0.0), p(100.0, 900.0), p(200.0, -900.0), p(300.0, 0.0)].map(|q| p(q.x - 150.0, q.y));
    let other = one.map(|q| p(q.y, q.x));
    let all = cubics_meet(&one, &other);
    for q in &all {
        assert!(off(&one, *q) < 2e-6 && off(&other, *q) < 2e-6, "{q:?}");
    }
    let mut far: Vec<Point2> = vec![];
    all.iter().for_each(|q| {
        if far.iter().all(|o| o.distance(*q) > 1e-3) {
            far.push(*q)
        }
    });
    assert_eq!(far.len(), 7, "{far:?}");
    assert!(cubics_meet(&one, &one).is_empty());
    let [a, b, c, d] = one;
    assert!(cubics_meet(&one, &[d, c, b, a]).is_empty());
}

/// Found by the random test below, 2026-12-26: they run side by side for long, and all four crossings were given up.
#[test]
fn two_that_pass_at_a_narrow_angle_keep_every_crossing() {
    let one = [
        p(-533.3573187727757, 931.4655290700023),
        p(-886.2038188114083, -514.7875435734461),
        p(-123.30472146954783, -568.7335321199488),
        p(779.2379023244847, 564.025215182951),
    ];
    let other = [
        p(-938.7428930848205, 85.56873914322321),
        p(819.8858116962004, 976.8766957160378),
        p(937.6891253021738, 47.19501425590336),
        p(-546.2811247351082, -294.0978086478085),
    ];
    let all = cubics_meet(&one, &other);
    for near in [p(-292.751, -225.666), p(308.337, 66.506), p(374.330, 124.568), p(-619.368, 235.762)] {
        assert!(all.iter().any(|q| q.distance(near) < 0.01), "none at {near:?}: {all:?}");
    }
}

fn cubic() -> impl Strategy<Value = [Point2; 4]> {
    prop::array::uniform4((-1000.0..1000.0_f64, -1000.0..1000.0_f64)).prop_map(|c| c.map(|(x, y)| p(x, y)))
}

proptest! {
    #[test]
    fn every_crossing_is_found(one in cubic(), other in cubic()) {
        let all = cubics_meet(&one, &other);
        for q in &all {
            let far = [off(&one, *q), off(&other, *q)];
            prop_assert!(far[0].max(far[1]) < 1e-5, "{far:?} off at {q:?}");
        }
        // Every place where short chords of the two cross clearly.
        let walk = |c: &[Point2; 4]| (0..=300).map(|k| at(c, f64::from(k) / 300.0)).collect::<Vec<_>>();
        let (a, b) = (walk(&one), walk(&other));
        for v in a.windows(2) {
            for w in b.windows(2) {
                let (d, e, o) = (v[1] - v[0], w[1] - w[0], w[0] - v[0]);
                let (s, t) = (o.cross(e) / d.cross(e), o.cross(d) / d.cross(e));
                let clear = d.cross(e).abs() > 0.3 * d.length() * e.length();
                if clear && (0.2..0.8).contains(&s) && (0.2..0.8).contains(&t) {
                    let x = v[0].lerp(v[1], s);
                    prop_assert!(all.iter().any(|q| q.distance(x) < 1.0), "none at {x:?}: {all:?}");
                }
            }
        }
    }
}

/// Two springs in one place, 2027-01-01: their lines are one curve, each by its own pieces. These were cut in 157 places and in 145, and a
/// view of both took 9 s.
#[test]
fn two_that_stand_for_one_curve_meet_nowhere_that_counts() {
    let pairs = [
        [
            [
                p(222.90481326690258, 3583.679941971441),
                p(221.67259629806176, 3586.5655946750353),
                p(220.21910845182225, 3589.3645722448764),
                p(218.57420106720906, 3592.0796533708312),
            ],
            [
                p(222.9355720145707, 3583.6077838558576),
                p(221.7340655279695, 3586.4313861244827),
                p(220.32058825302158, 3589.1722100602638),
                p(218.72322921147975, 3591.8325642531163),
            ],
        ],
        [
            [
                p(-4120.7425274560155, 2876.548567219874),
                p(-4120.384387031139, 2879.0376430589777),
                p(-4120.202498770578, 2881.552680029752),
                p(-4120.202498770578, 2884.0686844368333),
            ],
            [
                p(-4120.749328545143, 2876.5014483490936),
                p(-4120.386701155592, 2879.0059012618767),
                p(-4120.202498770578, 2881.536798351642),
                p(-4120.202498770578, 2884.0686844368333),
            ],
        ],
    ];
    for [one, other] in &pairs {
        let all = cubics_meet(one, other);
        assert!(all.is_empty(), "{} places", all.len());
    }
}
