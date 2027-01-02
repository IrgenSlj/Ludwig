//! Cones cut by flat faces that lean less than their side: the edges are ellipses that go right round the axis.

use crate::rig::{moved, prism, rect};
use crate::round_booleans::{how, place};
use crate::round_cuts::closed_but;
use crate::seen_round::sees;
use crate::turns::ring;
use ludwig_kernel::{Body, Fineness, Join, Refusal, join, turn};
use ludwig_math::area::Span;
use ludwig_math::curve::Plane;
use ludwig_math::tol::Tol;
use ludwig_math::transform::{Frame, Transform};
use ludwig_math::vec::{Dir3, Point2, Point3, Vec3};
use proptest::prelude::*;
use std::f64::consts::PI;

fn near(got: f64, want: f64) {
    assert!((got - want).abs() <= 1e-9 * want.abs().max(1.0), "{got} for {want}");
}

/// A cone or the stump of one, `r` wide at its foot on the ground and `top` wide `high` up, its axis along z.
pub fn cone(r: f64, top: f64, high: f64) -> Body {
    let mut side = vec![((0.0, 0.0), Span::Line), ((r, 0.0), Span::Line), ((top, high), Span::Line)];
    if top > 0.0 {
        side.push(((0.0, high), Span::Line));
    }
    let frame = Frame::new(Point3::ORIGIN, -Dir3::Y, Some(Dir3::X));
    turn(&[ring(&side)], &frame, [Point2::ORIGIN, Point2::new(0.0, 1.0)], None, Tol::RESOLUTION).unwrap().body
}

fn block(from: [f64; 3], to: [f64; 3], by: &Transform) -> Body {
    let flat = prism(&rect(from[0], from[1], to[0], to[1]), &[], from[2], to[2] - from[2]);
    Body::new(moved(flat, by)).unwrap()
}

/// All that lies above a plane which goes through the axis at a height and leans that much, degrees, turned about the axis.
pub fn above(high: f64, lean: f64, about: f64) -> Body {
    let up = Transform::translation(Vec3::new(0.0, 0.0, high));
    let by = Transform::rotation(Point3::ORIGIN, Dir3::Y, lean)
        .then(&Transform::rotation(Point3::ORIGIN, Dir3::Z, about))
        .then(&up);
    block([-300.0, -300.0, 0.0], [300.0, 300.0, 300.0], &by)
}

fn made(a: &Body, b: &Body, how: Join) -> Body {
    join(a, b, how).unwrap_or_else(|e| panic!("{how:?}: {e}")).body
}

/// The body drawn closes, and holds what the body holds.
fn drawn(b: &Body, bow: f64) {
    let d = b.draw(Fineness { bow, turn: 0.4 }).expect("drawn");
    let m = b.measures();
    let v = closed_but(&d, bow);
    assert!((v - m.volume).abs() < 2.0 * bow * m.area, "{v} for {}", m.volume);
}

/// The tip cut off a cone `r` wide and `high` high by a plane through its axis at a height: its volume, its slanting base's area
/// and its side's. The base is an ellipse whose shadow on the ground is `a` long and `b` wide.
fn tip(r: f64, high: f64, at: f64, lean: f64) -> [f64; 3] {
    let (out, rise) = (r / high, lean.to_radians().tan());
    let wide = out * (high - at);
    let open = 1.0 - (out * rise).powi(2);
    let [a, b] = [wide / open, wide / open.sqrt()];
    let base = PI * a * b * rise.hypot(1.0);
    let far = (high - at) / rise.hypot(1.0);
    // The side leans the same everywhere, so it is its own shadow made larger.
    [base * far / 3.0, base, PI * a * b * 1f64.hypot(high / r)]
}

#[test]
fn a_cone_cut_at_a_slant_measures_as_the_formula_says() {
    let (r, high) = (30.0, 40.0);
    let whole = cone(r, 0.0, high);
    let [volume, side] = [PI * r * r * high / 3.0, PI * r * r.hypot(high)];
    for lean in [1e-4, 0.5, 10.0, -25.0, 40.0] {
        for about in [0.0, 17.0, 90.0, 201.0] {
            // Its lowest place stays above the foot.
            let at = 32.0;
            let [part, base, round] = tip(r, high, at, lean);
            let top = above(at, lean, about);
            let [tip, rest] = [Join::Common, Join::Cut].map(|how| made(&whole, &top, how));
            near(tip.measures().volume, part);
            near(tip.measures().area, base + round);
            near(rest.measures().volume, volume - part);
            near(rest.measures().area, PI * r * r + side - round + base);
            for b in [&tip, &rest] {
                assert_eq!((b.solids(), b.genus()), (1, 0));
                drawn(b, 0.01);
            }
            // The middle of a cone over any base lies a quarter of the way from the base's middle to the tip.
            let (out, rise) = (r / high, -lean.to_radians().tan());
            let wide = out * (high - at);
            let x = -wide * out * rise / (1.0 - (out * rise).powi(2));
            let middle =
                Transform::rotation(Point3::ORIGIN, Dir3::Z, about).apply_point(Point3::new(x, 0.0, at + rise * x));
            let want = middle.lerp(Point3::new(0.0, 0.0, high), 0.25);
            assert!(tip.measures().centroid.distance(want) < 1e-8, "{:?} for {want:?}", tip.measures().centroid);
            let [inside, outside] = [at + 0.1, at - 0.1].map(|z| Point3::new(0.0, 0.0, z));
            assert_eq!([tip.contains(inside), tip.contains(outside)], [Some(true), Some(false)]);
            assert_eq!([rest.contains(inside), rest.contains(outside)], [Some(false), Some(true)]);
        }
    }
}

/// A plane nearly along the side cuts an ellipse far longer than wide; one along it or steeper is refused by name.
#[test]
fn up_to_a_plane_along_the_side() {
    let (r, high) = (10.0, 40.0);
    let whole = cone(r, 0.0, high);
    let side = (high / r).atan().to_degrees();
    for short in [5.0, 1.0, 0.1, 0.02] {
        // Close enough to the tip for the whole ellipse to lie above the foot.
        let e = (side - short).to_radians().tan() * r / high;
        let at = high - 0.9 * high * (1.0 - e);
        let top = made(&whole, &above(at, side - short, 33.0), Join::Common);
        near(top.measures().volume, tip(r, high, at, side - short)[0]);
        drawn(&top, 0.01);
    }
    for lean in [side, side + 1e-5, side + 3.0, 88.0] {
        let got = join(&whole, &above(35.0, lean, 33.0), Join::Common).map(|_| ());
        assert!(matches!(got, Err(Refusal::Slanting { .. })), "{lean}: {got:?}");
    }
}

/// A round chimney that narrows, under a roof of two slopes: the ridge goes through its axis.
#[test]
fn a_tapered_chimney_through_two_slopes() {
    let (r, top, high) = (500.0, 300.0, 4000.0);
    let whole = cone(r, top, high);
    let tall = high * r / (r - top);
    // From the ridge at 3000 each slope falls by as much as it goes out.
    let roof = |about: f64| {
        let up = Transform::rotation(Point3::ORIGIN, Dir3::Z, about)
            .then(&Transform::translation(Vec3::new(0.0, 0.0, 3000.0)));
        let gable = prism(&vec![(-900.0, -900.0), (900.0, -900.0), (0.0, 0.0)], &[], -2000.0, 4000.0);
        Body::new(moved(gable, &Transform::rotation(Point3::ORIGIN, Dir3::X, 90.0).then(&up))).unwrap()
    };
    // What lies over both slopes, up to the tip the side runs to: a third of its shadow times the tip's height over the ridge. At an
    // angle from the way down, a slope meets the side `out (tall - 3000) / (1 - out cos)` far out.
    let out = r / tall;
    let step = PI / 20_000.0;
    let shadow = |k: i32| {
        let far = out * (tall - 3000.0) / (1.0 - out * ((f64::from(k) + 0.5) * step - 0.5 * PI).cos());
        far * far * step
    };
    let over = (0..20_000).map(shadow).sum::<f64>() * (tall - 3000.0) / 3.0;
    for about in [0.0, 30.0, 90.0] {
        let roof = roof(about);
        let stands = made(&whole, &roof, Join::Cut);
        let volume = |b: &Body| b.measures().volume;
        let common = made(&whole, &roof, Join::Common);
        near(volume(&stands) + volume(&common), volume(&whole));
        // All over the foot of the gable, but for that.
        let want = PI * out * out * (tall - 2100.0).powi(3) / 3.0 - over;
        assert!((volume(&common) / want - 1.0).abs() < 1e-9, "{} for {want}", volume(&common));
        assert_eq!(stands.solids(), 2);
        drawn(&stands, 0.5);
        let one = made(&whole, &roof, Join::Union);
        assert_eq!((one.solids(), one.genus()), (1, 0));
        near(volume(&one), volume(&whole) + volume(&roof) - volume(&common));
        drawn(&one, 0.5);
    }
}

/// One part of an edge close to the tip goes far round. A side from there to the foot lies near the cone only where it goes straight
/// down; one along the foot cut half a millimetre off.
#[test]
fn a_cone_cut_close_to_its_tip_is_drawn_as_near_as_asked() {
    let (r, high) = (21.372_127, 28.806_918);
    let slant = |at: f64, lean: f64, about: f64| above(at * high, (lean * high / r).atan().to_degrees(), about);
    let cut = |a: &Body, b: &Body, how: Join| join(a, b, how).unwrap().body;
    let first = cut(&cone(r, 0.0, high), &slant(0.929_179, 0.890_074, 213.476_727), Join::Cut);
    let body = cut(&first, &slant(0.852_826, 0.892_47, 23.801_148), Join::Common);
    let m = body.measures();
    for bow in [0.2, 0.1, 0.05, 0.02, 0.01, 0.005] {
        let v = closed_but(&body.draw(Fineness { bow, turn: 0.4 }).unwrap(), 2.0 * bow);
        assert!((v - m.volume).abs() < bow * m.area, "{v} for {} at {bow}", m.volume);
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(200))]

    /// Two flat cuts through a cone in any place and turn: what is left and what goes add up, hold the points they should, their
    /// drawings close, they are cut by any plane and seen from anywhere.
    #[test]
    fn a_cone_between_two_slants(
        r in 5.0..30.0f64,
        narrow in prop_oneof![Just(0.0), 0.1..0.9f64],
        high in 10.0..60.0f64,
        cuts in prop::array::uniform2((0.05..0.95f64, 0.0..0.98f64, 0.0..360.0f64)),
        all in place(),
        look in (-1.0..1.0f64, -1.0..1.0f64, -1.0..1.0f64),
        off in -5.0..5.0f64,
    ) {
        let whole = cone(r, narrow * r, high).placed(&all).unwrap();
        // As steep as they may be against the side, or a little less.
        let side = high / (r * (1.0 - narrow));
        let slants = cuts.map(|(at, lean, about)| (at * high, (lean * side).atan().to_degrees(), about));
        let tops = slants.map(|(at, lean, about)| above(at, lean, about).placed(&all).unwrap());
        let volume = |b: &Body| b.measures().volume;
        let or = |a: &Body, b: &Body, how: Join| match join(a, b, how) {
            Ok(j) => Ok(Some(j.body)),
            Err(Refusal::Nothing) => Ok(None),
            Err(e) => Err(TestCaseError::fail(format!("{how:?}: {e}"))),
        };
        let mut left = vec![];
        for top in &tops {
            let [one, two] = [or(&whole, top, Join::Common)?, or(&whole, top, Join::Cut)?];
            let sum = [&one, &two].into_iter().flatten().map(volume).sum::<f64>();
            prop_assert!((sum - volume(&whole)).abs() < 1e-8 * volume(&whole), "{sum} of {}", volume(&whole));
            left.push([one, two]);
        }
        let Some(first) = &left[0][1] else { return Ok(()) };
        // The second goes through the first's ellipse too.
        let [common, cut] = [or(first, &tops[1], Join::Common)?, or(first, &tops[1], Join::Cut)?];
        let sum = [&common, &cut].into_iter().flatten().map(volume).sum::<f64>();
        prop_assert!((sum - volume(first)).abs() < 1e-8 * volume(&whole), "{sum} of {}", volume(first));
        // A sliver between two edges that are each off by the bow may lean anywhere.
        for body in [Some(first), common.as_ref(), cut.as_ref()].into_iter().flatten() {
            let d = body.draw(Fineness { bow: 0.02, turn: 0.4 }).ok_or_else(|| TestCaseError::fail("not drawn"))?;
            let (m, v) = (body.measures(), closed_but(&d, 0.04));
            prop_assert!((v - m.volume).abs() < 0.02 * m.area, "{v} for {}", m.volume);
        }
        let over = |k: usize, p: Point3| {
            let (at, lean, about) = slants[k];
            let q = Transform::rotation(Point3::ORIGIN, Dir3::Z, -about).apply_point(p);
            let lean = lean.to_radians();
            (q.z - at) * lean.cos() + q.x * lean.sin()
        };
        for i in 0..200 {
            let at = |step: f64| (f64::from(i) * step).fract();
            let p = Point3::new((2.0 * at(0.618_034) - 1.0) * r, (2.0 * at(0.754_878) - 1.0) * r, at(0.569_84) * high);
            let wide = r * (1.0 - (1.0 - narrow) * p.z / high);
            let round = wide - p.x.hypot(p.y);
            let [a, b] = [0, 1].map(|k| over(k, p));
            if [round, a, b, p.z, high - p.z].iter().any(|d| d.abs() < 1e-2) {
                continue;
            }
            let own = round > 0.0 && a < 0.0;
            for (body, want) in [(&common, own && b > 0.0), (&cut, own && b < 0.0)] {
                let got = body.as_ref().map_or(Some(false), |x| x.contains(all.apply_point(p)));
                prop_assert_eq!(got, Some(want), "{:?}", p);
            }
        }
        // By any plane: the areas of the parts add up to the whole's.
        let Some(n) = Dir3::new(Vec3::new(look.0, look.1, look.2)) else { return Ok(()) };
        let plane = Plane::new(all.apply_point(Point3::new(0.0, 0.0, 0.4 * high)) + n * off, n);
        let area = |b: &Body| b.section(&plane).map(|s| s.area).map_err(|e| TestCaseError::fail(format!("{e:?}")));
        let whole = area(first)?;
        let mut parts = 0.0;
        for b in [&common, &cut].into_iter().flatten() {
            parts += area(b)?;
        }
        // A corner may lie off by the resolution, 10 km from 0,0,0 it does: so an area is right to that times the way round it.
        prop_assert!((parts - whole).abs() < 1e-6 * (r + high + whole), "{parts} of {whole}");
    }
}

proptest! {
    #![proptest_config(ProptestConfig { max_global_rejects: 20_000, ..ProptestConfig::with_cases(40) })]

    /// From any side, whole or cut by the plane of the view.
    #[test]
    fn a_cone_between_two_slants_seen(
        r in 2.0..5.0f64,
        narrow in prop_oneof![Just(0.0), 0.2..0.8f64],
        cuts in prop::array::uniform2((0.1..0.9f64, 0.0..0.9f64, 0.0..360.0f64)),
        how in how(),
        way in 0.0..6.2f64,
        up in -1.5..1.5f64,
        place in place(),
        far in prop_oneof![Just(30.0), -3.0..3.0f64],
    ) {
        let high = 6.0;
        let side = high / (r * (1.0 - narrow));
        let mut now = cone(r, narrow * r, high);
        for (i, (at, lean, about)) in cuts.into_iter().enumerate() {
            // The slab is far wider than what the rays look at, so it is only taken away or met.
            let how = if i == 0 || how == Join::Union { Join::Cut } else { how };
            let slab = above(at * high, (lean * side).atan().to_degrees(), about);
            let Ok(made) = join(&now, &slab, how) else { return Err(TestCaseError::reject("nothing")) };
            now = made.body;
        }
        let z = Dir3::new(Vec3::new(up.cos() * way.cos(), up.cos() * way.sin(), up.sin())).unwrap();
        let own = Frame::new(Point3::new(0.0, 0.0, 3.0) + z * far, z, None);
        let eye = Frame::new(place.apply_point(own.origin), place.apply_dir(own.z()), Some(place.apply_dir(own.x())));
        let told = || format!("{how:?} way {way} up {up} from {far}");
        sees(&now, &place, &own, &eye, Fineness { bow: 2e-3, turn: 0.1 }, &|_| false, &told)?;
    }
}
