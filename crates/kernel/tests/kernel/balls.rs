//! Balls cut by flat faces that lie anyhow, and by each other: their edges are circles that need not run round the ball's axis.

use crate::rig::{moved, prism, rect};
use crate::round_booleans::{how, place};
use crate::round_cuts::closed_but;
use crate::seen_round::sees;
use crate::turns::{half, ring};
use ludwig_kernel::{Body, Fineness, Join, Refusal, join, turn};
use ludwig_math::curve::Plane;
use ludwig_math::tol::Tol;
use ludwig_math::transform::{Frame, Transform};
use ludwig_math::vec::{Dir3, Point2, Point3, Vec3};
use proptest::prelude::*;
use std::f64::consts::PI;

fn near(got: f64, want: f64) {
    assert!((got - want).abs() <= 1e-9 * want.abs().max(1.0), "{got} for {want}");
}

/// A ball about a place, its own axis leaning as `by` says.
fn ball(middle: Point3, r: f64, by: &Transform) -> Body {
    let frame = Frame::new(middle, by.apply_dir(-Dir3::Y), Some(by.apply_dir(Dir3::X)));
    turn(&[ring(&half(r, 0.0))], &frame, [Point2::ORIGIN, Point2::new(0.0, 1.0)], None, Tol::RESOLUTION).unwrap().body
}

fn block(from: [f64; 3], to: [f64; 3], by: &Transform) -> Body {
    let flat = prism(&rect(from[0], from[1], to[0], to[1]), &[], from[2], to[2] - from[2]);
    Body::new(moved(flat, by)).unwrap()
}

fn made(a: &Body, b: &Body, how: Join) -> Body {
    join(a, b, how).unwrap_or_else(|e| panic!("{how:?}: {e}")).body
}

/// The volume and the round area of a ball's cap.
fn cap(r: f64, high: f64) -> [f64; 2] {
    [PI * high * high * (3.0 * r - high) / 3.0, 2.0 * PI * r * high]
}

/// The body drawn closes, and holds what the body holds.
fn drawn(b: &Body, bow: f64) {
    let d = b.draw(Fineness { bow, turn: 0.4 }).expect("drawn");
    let m = b.measures();
    let v = closed_but(&d, bow);
    assert!((v - m.volume).abs() < 2.0 * bow * m.area, "{v} for {}", m.volume);
}

fn leaning() -> [Transform; 4] {
    let turned = |x: f64, y: f64| {
        let o = Point3::ORIGIN;
        Transform::rotation(o, Dir3::X, x).then(&Transform::rotation(o, Dir3::Y, y))
    };
    [turned(0.0, 0.0), turned(90.0, 0.0), turned(37.0, 0.0), turned(-61.0, 143.0)]
}

#[test]
fn a_cap_cut_off_a_ball_at_any_slant_measures_as_the_formula_says() {
    let r = 10.0;
    for by in leaning() {
        for low in [-7.0, -0.5, 0.0, 3.0, 8.0] {
            let whole = ball(Point3::ORIGIN, r, &by);
            let above =
                block([-30.0, -30.0, low], [30.0, 30.0, 30.0], &Transform::rotation(Point3::ORIGIN, Dir3::Z, 11.0));
            let [volume, area] = cap(r, r - low);
            let flat = PI * (r * r - low * low);
            let [top, rest] = [Join::Common, Join::Cut].map(|how| made(&whole, &above, how));
            near(top.measures().volume, volume);
            near(top.measures().area, area + flat);
            near(rest.measures().volume, 4.0 * PI * r * r * r / 3.0 - volume);
            near(rest.measures().area, 4.0 * PI * r * r - area + flat);
            // Its middle lies on the axis of the cap, 3 (2r - h)^2 / 4 (3r - h) from the ball's.
            let h = r - low;
            let up = 3.0 * (2.0 * r - h).powi(2) / (4.0 * (3.0 * r - h));
            assert!(
                top.measures().centroid.distance(Point3::new(0.0, 0.0, up)) < 1e-8,
                "{:?}",
                top.measures().centroid
            );
            for b in [&top, &rest] {
                assert_eq!((b.solids(), b.genus()), (1, 0));
                drawn(b, 0.01);
            }
            let [inside, outside] = [low + 0.1, low - 0.1].map(|z| Point3::new(0.3, 0.2, z));
            assert_eq!([top.contains(inside), top.contains(outside)], [Some(true), Some(false)]);
            assert_eq!([rest.contains(inside), rest.contains(outside)], [Some(false), Some(true)]);
        }
    }
}

/// The half ball over a square room: what the four walls cut off are halves of caps.
#[test]
fn a_dome_over_a_square_room() {
    let (r, s) = (4000.0, 3000.0);
    let want = 2.0 * PI * r * r * r / 3.0 - 2.0 * cap(r, r - s)[0];
    for by in leaning() {
        let whole = ball(Point3::ORIGIN, r, &by);
        let dome = made(&whole, &block([-s, -s, 0.0], [s, s, 5000.0], &Transform::IDENTITY), Join::Common);
        assert!((dome.measures().volume / want - 1.0).abs() < 1e-9, "{} for {want}", dome.measures().volume);
        assert_eq!((dome.solids(), dome.genus()), (1, 0));
        drawn(&dome, 1.0);
        // Cut upright through the middle, and level a metre up.
        let half = dome.section(&Plane::new(Point3::new(0.0, 0.0, 0.0), Dir3::X)).unwrap().area;
        let bow = |x: f64| x * (r * r - x * x).sqrt() + r * r * (x / r).asin();
        assert!((half / bow(s) - 1.0).abs() < 1e-9, "{half} for {}", bow(s));
        // On walls of its own, in one solid.
        let room = made(&dome, &block([-s, -s, -2500.0], [s, s, 0.0], &Transform::IDENTITY), Join::Union);
        assert!((room.measures().volume / (want + 4.0 * s * s * 2500.0) - 1.0).abs() < 1e-9);
        assert_eq!(room.solids(), 1);
    }
}

#[test]
fn two_balls_side_by_side() {
    let (r, s, apart) = (10.0, 7.0, 12.0);
    let x = (apart * apart + r * r - s * s) / (2.0 * apart);
    let common = cap(r, r - x)[0] + cap(s, s - (apart - x))[0];
    let volume = |r: f64| 4.0 * PI * r * r * r / 3.0;
    for by in leaning() {
        for to in [Dir3::X, Dir3::Z, Dir3::new(Vec3::new(1.0, -2.0, 0.7)).unwrap()] {
            let (a, b) = (ball(Point3::ORIGIN, r, &by), ball(Point3::ORIGIN + to * apart, s, &Transform::IDENTITY));
            for (how, want) in
                [(Join::Common, common), (Join::Union, volume(r) + volume(s) - common), (Join::Cut, volume(r) - common)]
            {
                let b = made(&a, &b, how);
                near(b.measures().volume, want);
                assert_eq!((b.solids(), b.genus()), (1, 0));
                drawn(&b, 0.01);
            }
        }
    }
}

/// A flat face beside the pole of the ball's own axis, or through it, cuts as any other.
#[test]
fn a_cut_close_to_the_pole() {
    let r = 10.0;
    for lean in [20.0f64, 45.0, 80.0] {
        let by = Transform::rotation(Point3::ORIGIN, Dir3::X, lean);
        let whole = ball(Point3::ORIGIN, r, &by);
        for past in [1e-2, 1e-3, 2e-4, 1e-5, 0.0, -1e-5, -2e-4, -1e-3, -1e-2] {
            let low = r * lean.to_radians().cos() + past;
            let above = block([-30.0, -30.0, low], [30.0, 30.0, 30.0], &Transform::IDENTITY);
            for (how, want) in
                [(Join::Common, cap(r, r - low)[0]), (Join::Cut, 4.0 * PI * r * r * r / 3.0 - cap(r, r - low)[0])]
            {
                let b = made(&whole, &above, how);
                near(b.measures().volume, want);
                drawn(&b, 0.01);
            }
        }
    }
}

/// A side a few thousandths of a hair off the middle of a ball, and so off both its poles.
#[test]
fn a_cut_a_hair_off_the_middle() {
    let r = 3.0;
    for off in [0.0, 5e-7, 2e-6, 6.2e-6, 9e-6, 2e-5, 9e-5, 2e-4] {
        for off in [off, -off] {
            let half = block([-9.0, -9.0, -9.0], [9.0, off, 9.0], &Transform::IDENTITY);
            let b = made(&ball(Point3::ORIGIN, r, &Transform::IDENTITY), &half, Join::Common);
            // Within the resolution it is cut through its middle.
            let slack = if off.abs() < 1e-6 { PI * r * r * off.abs() } else { 0.0 };
            let v = b.measures().volume;
            assert!((v - cap(r, r + off)[0]).abs() <= slack + 1e-8, "{v} for {off}");
            drawn(&b, 0.01);
        }
    }
}

/// How far a corner may peek out of a ball and still be refused as a crumb, mm. Far from 0,0,0 a place is known less finely, and what a
/// crumb holds, which goes with the third power of its height, is lost in that: measured, 0.0015 mm is refused at 0.75 km, 0.0036 at 12 km.
fn crumb(all: &Transform) -> f64 {
    let far = all.apply_point(Point3::ORIGIN).distance(Point3::ORIGIN);
    f64::max(2e-3, 2e-5 * far.cbrt())
}

/// A corner that peeks 0.0021 mm out of a ball: near 0,0,0 it is a solid of its own, and 4.5 km away it is one or is refused, never wrong.
#[test]
fn a_crumb_of_a_corner_is_right_or_refused() {
    let (from, to) = (
        [-6.327963823661821, -7.246214719590533, -1.29270059526553],
        [3.5113629467255754, 2.113026421094251, 6.729796766154277],
    );
    let x = Dir3::new(Vec3::new(0.08356392878876495, 0.30475986425560797, 0.9487562884873489)).unwrap();
    let z = Dir3::new(Vec3::new(0.9487562884873489, -0.3155079189636268, 0.01778364774032215)).unwrap();
    for t in [Point3::ORIGIN, Point3::new(3039420.1853081156, -3039414.5767032886, 1519706.3925498798)] {
        let all = Transform::from_frame(&Frame::new(t, z, Some(x)));
        let r = 10.492030245528083;
        let (a, b) = (ball(all.apply_point(Point3::ORIGIN), r, &Transform::IDENTITY), block(from, to, &all));
        let common = made(&a, &b, Join::Common).measures().volume;
        match join(&b, &a, Join::Cut) {
            Ok(j) => assert!((j.body.measures().volume + common - b.measures().volume).abs() < 1e-3),
            Err(e) => assert!(t != Point3::ORIGIN && matches!(e, Refusal::Unsound { .. }), "{e}"),
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(200))]

    /// A ball and a block in no special place: what they share, what they have together and what one leaves of the other add up,
    /// hold the points they should, and their drawings close.
    #[test]
    fn a_ball_and_a_block_anywhere(
        r in 3.0..12.0f64,
        from in prop::array::uniform3(-9.0..2.0f64),
        size in prop::array::uniform3(3.0..14.0f64),
        lean in place(),
        all in place(),
    ) {
        let to = [0, 1, 2].map(|k| from[k] + size[k]);
        let (a, b) = (ball(all.apply_point(Point3::ORIGIN), r, &lean), block(from, to, &all));
        // How far the ball's middle is from the block's sides, edges and corners: along each axis to either end, or not counted.
        let ends = |k: usize| [0.0, from[k], to[k]];
        let far = |x: f64, y: f64, z: f64| (x * x + y * y + z * z).sqrt();
        let peeks = ends(0).iter().any(|x| {
            ends(1).iter().any(|y| ends(2).iter().any(|z| (far(*x, *y, *z) - r).abs() < crumb(&all)))
        });
        let [one, common, left, right] =
            [(&a, &b, Join::Union), (&a, &b, Join::Common), (&a, &b, Join::Cut), (&b, &a, Join::Cut)].map(|(a, b, how)| {
                match join(a, b, how) {
                    Ok(j) => Ok(Some(j.body)),
                    Err(Refusal::Nothing) => Ok(None),
                    // A crumb where a corner, an edge or a side just peeks out of the ball is no solid.
                    Err(Refusal::Unsound { .. } | Refusal::Unclear { .. }) if peeks => Err(TestCaseError::reject("a crumb")),
                    Err(e) => Err(TestCaseError::fail(format!("{how:?}: {e}"))),
                }
            });
        let [one, common, left, right] = [one?, common?, left?, right?];
        let volume = |b: &Option<Body>| b.as_ref().map_or(0.0, |b| b.measures().volume);
        let (va, vb) = (a.measures().volume, b.measures().volume);
        let near = |x: f64, y: f64| (x - y).abs() < 1e-8 * (va + vb) + 1e-3;
        prop_assert!(near(volume(&one) + volume(&common), va + vb), "{} {} of {va} {vb}", volume(&one), volume(&common));
        prop_assert!(near(volume(&left) + volume(&common), va), "{} {} of {va}", volume(&left), volume(&common));
        prop_assert!(near(volume(&right) + volume(&common), vb), "{} {} of {vb}", volume(&right), volume(&common));
        for body in [&one, &common, &left, &right].into_iter().flatten() {
            let d = body.draw(Fineness { bow: 0.02, turn: 0.4 });
            let d = d.ok_or_else(|| TestCaseError::fail("not drawn"))?;
            let m = body.measures();
            let v = closed_but(&d, 0.02);
            prop_assert!((v - m.volume).abs() < 0.04 * m.area, "{v} for {}", m.volume);
        }
        for i in 0..100 {
            let at = |step: f64| (f64::from(i) * step).fract() * 28.0 - 14.0;
            let p = Point3::new(at(0.618_034), at(0.754_878), at(0.569_84));
            let round = r - p.distance(Point3::ORIGIN);
            let flat = [p.x, p.y, p.z].iter().zip(from.iter().zip(&to)).fold(f64::MAX, |d, (v, (a, b))| d.min(v - a).min(b - v));
            if round.abs().min(flat.abs()) < 1e-2 {
                continue;
            }
            let (a, b, p) = (round > 0.0, flat > 0.0, all.apply_point(p));
            for (body, want) in [(&one, a || b), (&common, a && b), (&left, a && !b), (&right, b && !a)] {
                let got = body.as_ref().map_or(Some(false), |b| b.contains(p));
                prop_assert_eq!(got, Some(want));
            }
        }
    }

    /// A flat cut through both joined and through what they share, of any slant: the areas add up to the ball's and the block's own.
    #[test]
    fn a_ball_and_a_block_cut_by_any_plane(
        r in 3.0..9.0f64,
        from in prop::array::uniform3(-7.0..2.0f64),
        size in prop::array::uniform3(3.0..12.0f64),
        lean in place(),
        look in prop_oneof![Just((0.0, 0.0, 1.0)), Just((1.0, 0.0, 0.0)), (-1.0..1.0f64, -1.0..1.0f64, 0.1..1.0f64)],
        off in -4.0..4.0f64,
    ) {
        let to = [0, 1, 2].map(|k| from[k] + size[k]);
        let (a, b) = (ball(Point3::ORIGIN, r, &lean), block(from, to, &Transform::IDENTITY));
        let n = Dir3::new(Vec3::new(look.0, look.1, look.2)).unwrap();
        // Along the ball's own axis and square to it too.
        for n in [n, lean.apply_dir(n)] {
            let cut = Plane::new(Point3::ORIGIN + n * off, n);
            let area = |b: &Body| b.section(&cut).map(|s| s.area).map_err(|e| TestCaseError::fail(format!("{e}")));
            let mut sum = area(&a)? + area(&b)?;
            for how in [Join::Union, Join::Common] {
                match join(&a, &b, how) {
                    Ok(j) => sum -= area(&j.body)?,
                    Err(Refusal::Nothing) => {}
                    Err(e) => return Err(TestCaseError::fail(format!("{how:?}: {e}"))),
                }
            }
            prop_assert!(sum.abs() < 1e-4, "{sum}");
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig { max_global_rejects: 3, ..ProptestConfig::with_cases(200) })]

    /// A ball cut and joined by one block or ball after another, each leaning its own way: at each step what is cut off and what is
    /// left are the whole.
    #[test]
    fn a_ball_cut_again_and_again(
        steps in prop::collection::vec((
            prop::array::uniform3(-9.0..2.0f64), prop::array::uniform3(3.0..12.0f64), place(), any::<bool>(), how(),
        ), 2..5),
        lean in place(),
    ) {
        let mut now = ball(Point3::ORIGIN, 8.0, &lean);
        for (from, size, turned, round, how) in steps {
            let o = Point3::ORIGIN;
            let only = Transform::translation(o - turned.apply_point(o));
            let tool = if round {
                ball(Point3::new(from[0], from[1], from[2]), size[0], &turned)
            } else {
                block(from, [0, 1, 2].map(|k| from[k] + size[k]), &turned.then(&only))
            };
            let made = |how: Join| match join(&now, &tool, how) {
                Ok(j) => Ok(Some(j.body)),
                Err(Refusal::Nothing) => Ok(None),
                // Through the pole of a ball that is already cut, or where two edges touch by chance: once in some thousand cuts.
                Err(e @ (Refusal::Slanting { .. } | Refusal::Unsound { .. } | Refusal::Unclear { .. })) => Err(TestCaseError::reject(format!("{e}"))),
                Err(e) => Err(TestCaseError::fail(format!("{how:?}: {e}"))),
            };
            let [one, common, left] = [made(Join::Union)?, made(Join::Common)?, made(Join::Cut)?];
            let volume = |b: &Option<Body>| b.as_ref().map_or(0.0, |b| b.measures().volume);
            let (a, b) = (now.measures().volume, tool.measures().volume);
            prop_assert!((volume(&left) + volume(&common) - a).abs() < 1e-3, "{} {} of {a}", volume(&left), volume(&common));
            prop_assert!((volume(&one) + volume(&common) - a - b).abs() < 1e-3, "{} {} of {a} {b}", volume(&one), volume(&common));
            let next = match how {
                Join::Union => one,
                Join::Common => common,
                Join::Cut => left,
            };
            let Some(next) = next else { break };
            let d = next.draw(Fineness { bow: 0.05, turn: 0.4 }).ok_or_else(|| TestCaseError::fail("not drawn"))?;
            let m = next.measures();
            let v = closed_but(&d, 0.05);
            prop_assert!((v - m.volume).abs() < 0.1 * m.area, "{v} for {}", m.volume);
            now = next;
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig { max_global_rejects: 20_000, ..ProptestConfig::with_cases(40) })]

    /// From any side, whole or cut by the plane of the view.
    #[test]
    fn a_ball_and_a_block_seen(
        r in 2.0..5.0f64,
        from in prop::array::uniform3(-5.0..1.0f64),
        size in prop::array::uniform3(2.0..5.0f64),
        lean in place(),
        how in how(),
        way in 0.0..6.2f64,
        up in -1.5..1.5f64,
        place in place(),
        far in prop_oneof![Just(30.0), -3.0..3.0f64],
    ) {
        let to = [0, 1, 2].map(|k| from[k] + size[k]);
        let (a, b) = (ball(Point3::ORIGIN, r, &lean), block(from, to, &Transform::IDENTITY));
        let Ok(made) = join(&a, &b, how) else { return Err(TestCaseError::reject("nothing")) };
        let z = Dir3::new(Vec3::new(up.cos() * way.cos(), up.cos() * way.sin(), up.sin())).unwrap();
        let own = Frame::new(Point3::ORIGIN + z * far, z, None);
        let eye = Frame::new(place.apply_point(own.origin), place.apply_dir(own.z()), Some(place.apply_dir(own.x())));
        let told = || format!("{how:?} way {way} up {up} from {far}");
        sees(&made.body, &place, &own, &eye, Fineness { bow: 2e-3, turn: 0.1 }, &|_| false, &told)?;
    }
}
