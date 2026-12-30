//! What is seen of bodies that rise as they turn: against the helix itself, and rays through their triangles.

use crate::rig::{Round, arc, circle, rect, straight};
use crate::round_booleans::place;
use crate::seen_round::sees;
use crate::winds::{about_z, close, ramp, tall};
use ludwig_kernel::{Body, Fineness, Seen, seen};
use ludwig_math::area::Span;
use ludwig_math::free::Free;
use ludwig_math::sorted::sort_by;
use ludwig_math::transform::{Frame, Transform};
use ludwig_math::vec::{Dir3, Point2, Point3, Vec3};
use proptest::prelude::*;
use std::f64::consts::{PI, TAU};

/// From this way, its x level.
fn eye(n: (f64, f64, f64), from: f64) -> Frame {
    let z = Dir3::new(Vec3::new(n.0, n.1, n.2)).unwrap();
    Frame::new(Point3::ORIGIN + z * from, z, Dir3::new(Vec3::new(-n.1, n.0, 0.0)))
}

fn look(b: &Body, eye: &Frame) -> Vec<Seen> {
    seen(&[(b, Transform::IDENTITY)], eye).unwrap()
}

/// How far a point lies off a curve given over the angles from 0 to `whole`.
fn off(q: Point2, whole: f64, at: impl Fn(f64) -> Point2) -> f64 {
    let far = |t: f64| at(t).distance(q);
    let n = 4000;
    let step = whole / f64::from(n);
    let best = (0..=n).map(|k| f64::from(k) * step).min_by(|a, b| far(*a).total_cmp(&far(*b))).unwrap();
    let (mut a, mut b) = ((best - step).max(0.0), (best + step).min(whole));
    for _ in 0..60 {
        let (s, t) = (a + (b - a) / 3.0, b - (b - a) / 3.0);
        if far(s) < far(t) { b = t } else { a = s }
    }
    far(0.5 * (a + b))
}

/// Each line of the ramp seen from there lies on one of its four helices, and each of them is seen.
fn seen_by_its_helices(n: (f64, f64, f64)) {
    let (whole, climb) = (1.25 * TAU, 3000.0 / TAU);
    let body = about_z(&[ramp()], whole, climb).unwrap().body;
    let eye = eye(n, 1e4);
    let lines = look(&body, &eye);
    let mut met = [0usize; 4];
    for l in lines.iter().filter(|l| l.faces[0] != l.faces[1]) {
        let Span::Free { way } = l.span else { continue };
        let f = Free::through(l.ends[0], way, l.ends[1]);
        for k in 0..=6 {
            let q = f.at(f64::from(k) / 6.0);
            let least = [(1000.0, 0.0), (2200.0, 0.0), (1000.0, 200.0), (2200.0, 200.0)]
                .map(|(r, z)| off(q, whole, |t| eye.to_uv(Point3::new(r * t.cos(), r * t.sin(), z + climb * t))));
            let own = (0..4).min_by(|a, b| least[*a].total_cmp(&least[*b])).unwrap();
            // Asked for: a hundredth of a mm.
            assert!(least[own] < 1e-4, "{} from {n:?}", least[own]);
            met[own] += 1;
        }
    }
    assert!(met.iter().all(|m| *m > 0), "{met:?} from {n:?}");
    assert!(lines.len() < 1000, "{} lines", lines.len());
}

// Each view takes seconds, so each is a test of its own, and they run side by side.

#[test]
fn a_ramp_is_seen_from_the_side_by_its_helices() {
    seen_by_its_helices((1.0, 0.0, 0.0));
}

#[test]
fn a_ramp_is_seen_from_the_front_by_its_helices() {
    seen_by_its_helices((0.3, -1.0, 0.0));
}

#[test]
fn a_ramp_is_seen_at_a_slant_by_its_helices() {
    seen_by_its_helices((1.0, 0.4, 0.7));
}

#[test]
fn a_ramp_is_seen_from_below_by_its_helices() {
    seen_by_its_helices((0.2, 0.1, -1.0));
}

#[test]
fn from_above_a_ramp_is_seen_in_arcs() {
    let body = about_z(&[ramp()], PI, 500.0).unwrap().body;
    let lines = look(&body, &eye((0.0, 0.0, 1.0), 1e4));
    assert!(lines.iter().all(|l| matches!(l.span, Span::Line | Span::Arc { .. })), "{lines:?}");
    let long = |l: &Seen| match l.span {
        Span::Arc { center, .. } => (l.ends[0] - center).length(),
        _ => 0.0,
    };
    let mut radii: Vec<f64> = lines.iter().filter(|l| !l.hidden).map(long).filter(|r| *r > 0.0).collect();
    sort_by(&mut radii, f64::total_cmp);
    assert!((2..=4).contains(&radii.len()), "{radii:?}");
    close(radii[0], 1000.0, 1e-12);
    close(radii[radii.len() - 1], 2200.0, 1e-12);
}

fn outline() -> impl Strategy<Value = Round> {
    (1.0..5.0_f64, -1.0..1.0_f64, 0.4..2.0_f64, 0.4..2.0_f64, 0u8..4).prop_map(|(x, y, w, h, kind)| match kind {
        0 => straight(&rect(x, y, x + w, y + h)),
        1 => straight(&vec![(x, y), (x + w, y + 0.3 * h), (x + 0.4 * w, y + h)]),
        2 => circle(x + 0.5 * w, y, 0.45 * w),
        _ => vec![((x, y), Span::Line), ((x + w, y), arc(x + 0.5 * w, y, true))],
    })
}

proptest! {
    #![proptest_config(ProptestConfig { max_global_rejects: 20_000, ..ProptestConfig::with_cases(24) })]

    /// From the side, from above and below, and from anywhere, some cut by the plane of the view.
    #[test]
    fn what_rises_is_seen_where_rays_say(
        r in outline(), angle in 0.3..8.0_f64, more in 1.1..2.5_f64, down: bool, way in 0.0..6.2_f64,
        up in prop_oneof![Just(0.0), Just(0.5 * PI), Just(-0.5 * PI), -1.4..1.4_f64],
        place in place(), from in prop_oneof![Just(30.0), -2.0..2.0_f64],
    ) {
        let climb = tall(&r) * more / TAU * if down { -1.0 } else { 1.0 };
        let made = about_z(std::slice::from_ref(&r), angle, climb).unwrap().body;
        let z = Dir3::new(Vec3::new(up.cos() * way.cos(), up.cos() * way.sin(), up.sin())).unwrap();
        let own = Frame::new(
            Point3::new(0.0, 0.0, 0.5 * climb * angle) + z * from, z, Dir3::new(Vec3::new(-way.sin(), way.cos(), 0.0)),
        );
        let there = Frame::new(place.apply_point(own.origin), place.apply_dir(own.z()), Some(place.apply_dir(own.x())));
        let told = || format!("{r:?} by {angle} climb {climb} way {way} up {up} from {from}");
        sees(&made, &place, &own, &there, Fineness { bow: 2e-3, turn: 0.1 }, &|_| false, &told)?;
    }
}

#[test]
#[ignore = "a measurement"]
fn how_long_a_view_takes() {
    let ramp = about_z(&[ramp()], 1.25 * TAU, 3000.0 / TAU).unwrap().body;
    let spring = about_z(&[circle(500.0, 0.0, 100.0)], 5.0 * TAU, 300.0 / TAU).unwrap().body;
    for (name, body) in [("ramp", ramp), ("spring", spring)] {
        for n in [(1.0, 0.0, 0.0), (1.0, 0.4, 0.7), (0.0, 0.0, 1.0)] {
            let from = std::time::Instant::now();
            let lines = look(&body, &eye(n, 1e4)).len();
            println!("{name} from {n:?}: {lines} lines in {:?}", from.elapsed());
        }
    }
}

#[test]
#[ignore = "a measurement"]
fn how_long_many_turns_take() {
    for turns in [1.0, 5.0, 10.0, 20.0, 50.0] {
        let from = std::time::Instant::now();
        let spring = about_z(&[circle(50.0, 0.0, 10.0)], turns * TAU, 30.0 / TAU).unwrap().body;
        let made = from.elapsed();
        let from = std::time::Instant::now();
        spring.draw(Fineness { bow: 0.5, turn: 0.35 }).unwrap();
        let drawn = from.elapsed();
        let from = std::time::Instant::now();
        let lines = look(&spring, &eye((1.0, 0.4, 0.3), 1e4)).len();
        println!("{turns} turns: made {made:?}, drawn {drawn:?}, {lines} lines {:?}", from.elapsed());
    }
}
