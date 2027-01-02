//! Equal round bars whose axes meet at an angle: the edges they join in are halves of ellipses.

use crate::rig::{arc, circle, moved, round_prism};
use crate::round_cuts::closed_but;
use crate::seen_round::sees;
use ludwig_kernel::{Body, Ease, Fineness, Join, Refusal, join};
use ludwig_math::curve::Plane;
use ludwig_math::transform::{Frame, Transform};
use ludwig_math::vec::{Dir3, Point3, Vec3};
use proptest::prelude::*;
use std::f64::consts::PI;

fn near(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-9 * b.abs().max(1.0), "{a} for {b}");
}

/// A bar about z from `low` to `high`, its two seams turned by `seam`, then leaned by `lean`, all in degrees.
fn bar(r: f64, low: f64, high: f64, seam: f64, lean: f64) -> Body {
    let o = Point3::ORIGIN;
    let by = Transform::rotation(o, Dir3::Z, seam).then(&Transform::rotation(o, Dir3::X, lean));
    Body::new(moved(round_prism(&circle(0.0, 0.0, r), &[], low, high - low), &by)).unwrap()
}

fn made(a: &Body, b: &Body, how: Join) -> Body {
    join(a, b, how).unwrap_or_else(|e| panic!("{how:?}: {e}")).body
}

/// What two equal bars that go through each other have in common.
fn both(r: f64, degrees: f64) -> f64 {
    16.0 * r * r * r / (3.0 * degrees.to_radians().sin())
}

/// The seams of the first pair pass through the places where the bars touch, those of the others do not.
#[test]
fn two_equal_bars_that_cross_measure_as_the_formula_says() {
    let (r, long) = (5.0, 80.0);
    for (degrees, seams) in
        [(90.0f64, [0.0, 0.0]), (90.0, [0.0, 30.0]), (90.0, [40.0, 75.0]), (60.0, [10.0, 0.0]), (25.0, [33.0, 81.0])]
    {
        let (a, b) = (bar(r, -long, long, seams[0], 0.0), bar(r, -long, long, seams[1], degrees));
        let (whole, middle) = (2.0 * PI * r * r * long, both(r, degrees));
        let (one, core) = (made(&a, &b, Join::Union), made(&a, &b, Join::Common));
        near(core.measures().volume, middle);
        near(core.measures().area, 16.0 * r * r / degrees.to_radians().sin());
        near(one.measures().volume, 2.0 * whole - middle);
        for solid in [&one, &core] {
            assert_eq!((solid.solids(), solid.genus()), (1, 0), "{degrees}");
            assert!(solid.measures().centroid.distance(Point3::ORIGIN) < 1e-9);
            let d = solid.draw(Fineness { bow: 1e-3, turn: 0.1 }).unwrap();
            let m = solid.measures();
            assert!((closed_but(&d, 1e-3) - m.volume).abs() < 1e-3 * m.area);
        }
        // Level through both axes the core is a rhombus, as high as the bars are wide.
        let level = core.section(&Plane::new(Point3::ORIGIN, Dir3::X)).unwrap();
        near(level.area, 4.0 * r * r / degrees.to_radians().sin());
        assert_eq!(one.contains(Point3::new(4.9, 0.0, 0.0)), Some(true));
        assert_eq!(one.contains(Point3::new(4.9, 0.0, 1.0)), Some(true));
        assert_eq!(one.contains(Point3::new(5.1, 0.0, 1.0)), Some(false));
    }
}

/// One without the other is two pieces that touch in two points: no solid.
#[test]
fn a_bar_cut_through_by_its_equal_touches_itself() {
    let (a, b) = (bar(5.0, -20.0, 20.0, 40.0, 0.0), bar(5.0, -20.0, 20.0, 75.0, 90.0));
    assert!(matches!(join(&a, &b, Join::Cut), Err(Refusal::Unsound { .. })));
}

/// A branch that ends on the axis of the other: half of what a whole crossing has in common.
#[test]
fn a_branch_ends_within_the_other() {
    for (degrees, seam) in [(90.0f64, 0.0), (90.0, 20.0), (50.0, 65.0)] {
        // Its flat end stays within the other bar, and touches its side in the two places where the ellipses cross.
        let (a, b) = (bar(5.0, -40.0, 40.0, seam, 0.0), bar(5.0, 0.0, 40.0, 2.0 * seam, degrees));
        let tee = made(&a, &b, Join::Union);
        near(tee.measures().volume, PI * 25.0 * 120.0 - 0.5 * both(5.0, degrees));
        assert_eq!((tee.solids(), tee.genus()), (1, 0));
        // The saddle cut in the end of the branch.
        let saddle = made(&b, &a, Join::Cut);
        near(saddle.measures().volume, PI * 25.0 * 40.0 - 0.5 * both(5.0, degrees));
    }
}

/// Two pipes made one, open to each other.
#[test]
fn two_pipes_are_joined_and_bored() {
    let all = |r: f64, long: f64| made(&bar(r, -long, long, 15.0, 0.0), &bar(r, -long, long, 50.0, 70.0), Join::Union);
    let pipes = made(&all(5.0, 40.0), &all(4.0, 50.0), Join::Cut);
    let ring = PI * (25.0 - 16.0) * 160.0 - (both(5.0, 70.0) - both(4.0, 70.0));
    near(pipes.measures().volume, ring);
    // A ball with four holes in its skin.
    assert_eq!((pipes.solids(), pipes.genus()), (1, 3));
}

/// Half a round bar, as a barrel vault, across another.
#[test]
fn two_vaults_cross_in_a_groin() {
    let half = || vec![((5.0, 0.0), arc(0.0, 0.0, true)), ((-5.0, 0.0), ludwig_math::area::Span::Line)];
    let o = Point3::ORIGIN;
    let up = Transform::rotation(o, Dir3::X, 90.0);
    let vault = |turn: f64| {
        let by =
            Transform::translation(Vec3::new(0.0, 0.0, -20.0)).then(&up).then(&Transform::rotation(o, Dir3::Z, turn));
        Body::new(moved(round_prism(&half(), &[], 0.0, 40.0), &by)).unwrap()
    };
    let groin = made(&vault(0.0), &vault(90.0), Join::Union);
    near(groin.measures().volume, 0.5 * (2.0 * PI * 25.0 * 40.0 - both(5.0, 90.0)));
    let over = made(&vault(0.0), &vault(90.0), Join::Common);
    near(over.measures().volume, 0.5 * both(5.0, 90.0));
}

/// Axes that pass each other by a hair, or bars that differ by one, meet in a curve that nearly crosses itself. By what a body may be
/// loose they count as equal, by more they do not, and at every hair they measure as their slices say.
#[test]
fn nearly_equal_bars_join_at_every_hair() {
    let a = bar(5.0, -20.0, 20.0, 40.0, 0.0);
    for by in [5e-7, 2e-6, 2.5e-6, 4e-6, 1e-5, 1e-4, 1e-3, 0.01, 0.1] {
        let aside = Transform::translation(Vec3::new(by, 0.0, 0.0));
        let aside = bar(5.0, -20.0, 20.0, 75.0, 90.0).placed(&aside).unwrap();
        for (b, r, off) in [(aside, 5.0, by), (bar(5.0 + by, -20.0, 20.0, 75.0, 90.0), 5.0 + by, 0.0)] {
            let [one, two] = [Join::Common, Join::Union].map(|how| made(&a, &b, how).measures());
            let (common, all) = (crate::pipes::both(5.0, r, off, 90.0), a.measures().volume + b.measures().volume);
            assert!((one.volume - common).abs() < 1e-6 * one.area, "{by}: {} for {common}", one.volume);
            assert!(
                (two.volume + common - all).abs() < 1e-6 * two.area,
                "{by}: {} for {all} less {common}",
                two.volume
            );
        }
    }
    // A rounding off is none.
    near(made(&a, &bar(5.0 + 1e-10, -20.0, 20.0, 75.0, 90.0), Join::Common).measures().volume, both(5.0, 90.0));
}

/// A seam as near as may be to where the bars touch: through it, or a crossing with each ellipse beside it.
#[test]
fn a_seam_passes_a_place_where_they_touch_by_a_hair() {
    let r = 100.0f64;
    for exponent in -9..=0 {
        for share in [1.0, 2.0, 5.0] {
            let seam = share * 10f64.powi(exponent);
            let (a, b) = (bar(r, -600.0, 600.0, seam, 0.0), bar(r, -600.0, 600.0, 40.0, 65.0));
            let core = made(&a, &b, Join::Common).measures().volume;
            let one = made(&a, &b, Join::Union).measures().volume;
            let (each, middle) = (PI * r * r * 1200.0, both(r, 65.0));
            assert!((core - middle).abs() < 1e-7 * middle, "{seam}: {core} for {middle}");
            assert!((one - 2.0 * each + middle).abs() < 1e-7 * one, "{seam}: {one}");
        }
    }
}

/// What is asked of other bodies is asked of these: a step out or in, a mirror, a file.
#[test]
fn a_crossing_moves_grows_and_is_not_rounded() {
    let core = |r: f64| made(&bar(r, -60.0, 60.0, 40.0, 0.0), &bar(r, -60.0, 60.0, 75.0, 60.0), Join::Common);
    let body = core(5.0);
    let there = body.placed(&Transform::mirror(Point3::new(3.0, 1.0, 4.0), Dir3::Y)).unwrap();
    near(there.measures().volume, both(5.0, 60.0));
    // Every face half a mm out: the bars are that much wider, and cross in the same planes.
    let grown = |by: f64| body.with_faces_moved(&vec![by; body.counts().faces]);
    near(grown(0.5).unwrap().measures().volume, both(5.5, 60.0));
    near(grown(-2.0).unwrap().measures().volume, both(3.0, 60.0));
    let shell = body.layer(1.0, 0.0, &[]).unwrap().body;
    near(shell.measures().volume, both(5.0, 60.0) - both(4.0, 60.0));
    // One bar wider than the other: the edge between them is no ellipse.
    let mut by = vec![0.5; body.counts().faces];
    by[0] = 0.0;
    assert!(body.with_faces_moved(&by).is_err());
    for j in 0..body.joints().count() {
        assert!(body.with_edges_eased(&[j], Ease::Round(0.5)).is_err());
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(200))]

    /// Wherever they stand and however they are turned.
    #[test]
    fn any_two_equal_bars_cross(
        r in 1.0f64..400.0, degrees in 15.0f64..165.0, seams in [0.0f64..180.0, 0.0f64..180.0],
        way in [-1.0f64..1.0, -1.0f64..1.0, 0.1f64..1.0], turn in 0.0f64..360.0, at in [-1e4f64..1e4, -1e4f64..1e4, -1e4f64..1e4],
    ) {
        let long = 9.0 * r;
        let by = Transform::rotation(Point3::ORIGIN, Dir3::new(Vec3::new(way[0], way[1], way[2])).unwrap(), turn)
            .then(&Transform::translation(Vec3::new(at[0], at[1], at[2])));
        let a = bar(r, -long, long, seams[0], 0.0).placed(&by).unwrap();
        let b = bar(r, -long, long, seams[1], degrees).placed(&by).unwrap();
        let (one, core) = (made(&a, &b, Join::Union).measures().volume, made(&a, &b, Join::Common).measures().volume);
        let (each, middle) = (2.0 * PI * r * r * long, both(r, degrees));
        prop_assert!((core - middle).abs() <= 1e-6 * middle, "{core} for {middle}");
        prop_assert!((one - (2.0 * each - middle)).abs() <= 1e-6 * one, "{one}");
    }

    /// Seen from any side its lines are where rays through its triangles say.
    #[test]
    fn crossing_bars_are_seen(
        degrees in 20.0f64..160.0, seams in [0.0f64..180.0, 0.0f64..180.0], core in any::<bool>(),
        way in (0.0..6.2f64, -1.5..1.5f64), from in prop_oneof![Just(60.0), -3.0..3.0f64],
    ) {
        let (a, b) = (bar(4.0, -16.0, 16.0, seams[0], 0.0), bar(4.0, -16.0, 16.0, seams[1], degrees));
        let now = made(&a, &b, if core { Join::Common } else { Join::Union });
        let z = Dir3::new(Vec3::new(way.1.cos() * way.0.cos(), way.1.cos() * way.0.sin(), way.1.sin())).unwrap();
        let own = Frame::new(Point3::new(0.1, 0.2, 0.3) + z * from, z, None);
        let told = || format!("{degrees} {seams:?} {core} way {way:?} from {from}");
        sees(&now, &Transform::IDENTITY, &own, &own, Fineness { bow: 2e-3, turn: 0.1 }, &|_| false, &told)?;
    }
}
