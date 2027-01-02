//! Cylinders joined with and cut by flat faces that slant to them: the edges are parts of ellipses.

use crate::rig::{Round, circle, moved, prism, rect, round_prism, straight};
use crate::round::slot;
use crate::round_cuts::closed_but;
use crate::seen_round::sees;
use ludwig_kernel::{Body, Ease, Fineness, Join, Refusal, Unclear, join, seen};
use ludwig_math::curve::Plane;
use ludwig_math::transform::{Frame, Transform};
use ludwig_math::vec::{Dir3, Point3, Vec3};
use proptest::prelude::*;
use std::f64::consts::{FRAC_PI_2, PI};

fn near(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-9 * b.abs().max(1.0), "{a} for {b}");
}

fn body(r: &Round, z0: f64, height: f64) -> Body {
    Body::new(round_prism(r, &[], z0, height)).unwrap()
}

/// A block whose lower side goes through `at` and leans from level towards x by an angle.
fn over(at: Point3, angle: f64) -> Body {
    let lean = Transform::rotation(Point3::ORIGIN, Dir3::Y, angle.to_degrees());
    let by = lean.then(&Transform::translation(at.to_vec()));
    Body::new(moved(prism(&rect(-60.0, -60.0, 60.0, 60.0), &[], 0.0, 80.0), &by)).unwrap()
}

fn made(a: &Body, b: &Body, how: Join) -> Body {
    join(a, b, how).unwrap_or_else(|e| panic!("{how:?}: {e}")).body
}

/// A pin cut off at a slant, by the formulas of a cylinder's hoof.
#[test]
fn a_pin_cut_at_a_slant_measures_as_its_formulas_say() {
    let (r, c) = (5.0, 20.0);
    for angle in [0.001f64, 0.3, 0.8, 1.2] {
        let pin = made(&body(&circle(0.0, 0.0, r), 0.0, 60.0), &over(Point3::new(0.0, 0.0, c), angle), Join::Cut);
        let m = pin.measures();
        let slope = angle.tan();
        near(m.volume, PI * r * r * c);
        near(m.area, 2.0 * PI * r * c + PI * r * r * (1.0 + 1.0 / angle.cos()));
        // Leaning towards x the block's lower side falls there.
        near(m.centroid.x, -r * r * slope / (4.0 * c));
        near(m.centroid.y, 0.0);
        near(m.centroid.z, 0.5 * c + r * r * slope * slope / (8.0 * c));
        assert_eq!((pin.solids(), pin.genus()), (1, 0));
        let d = pin.draw(Fineness { bow: 1e-3, turn: 0.1 }).unwrap();
        assert!((closed_but(&d, 1e-3) - m.volume).abs() < 1e-3 * m.area);
        assert_eq!(pin.contains(Point3::new(4.0, 0.0, c - 4.0 * slope - 0.1)), Some(true));
        assert_eq!(pin.contains(Point3::new(4.0, 0.0, c - 4.0 * slope + 0.1)), Some(false));
        // Level through the slant and lengthways through the axis.
        let level = pin.section(&Plane::new(Point3::new(0.0, 0.0, c), Dir3::Z)).unwrap();
        near(level.area, 0.5 * PI * r * r);
        let long = pin.section(&Plane::new(Point3::ORIGIN, Dir3::Y)).unwrap();
        near(long.area, 2.0 * r * c);
        // And once more square to the first cut, which leaves a straight ridge.
        let twice = made(&pin, &over(Point3::new(0.0, 0.0, c), -angle), Join::Cut);
        near(twice.measures().volume, PI * r * r * c - 4.0 / 3.0 * r * r * r * slope);
    }
}

/// A round bar that goes through a wall at an angle, on both sides of it, and the hole it leaves.
#[test]
fn a_bar_goes_through_a_wall_at_an_angle() {
    let wall = Body::new(prism(&rect(-50.0, -50.0, 50.0, 50.0), &[], 0.0, 10.0)).unwrap();
    for degrees in [0.0f64, 1.0, 30.0, 60.0] {
        let lean = Transform::rotation(Point3::new(0.0, 0.0, 5.0), Dir3::X, degrees);
        let bar = Body::new(moved(round_prism(&circle(0.0, 0.0, 3.0), &[], -50.0, 110.0), &lean)).unwrap();
        let both = 9.0 * PI * 10.0 / degrees.to_radians().cos();
        let (one, hole, plug) =
            (made(&wall, &bar, Join::Union), made(&wall, &bar, Join::Cut), made(&bar, &wall, Join::Common));
        near(one.measures().volume, 1e5 + 990.0 * PI - both);
        near(hole.measures().volume, 1e5 - both);
        near(plug.measures().volume, both);
        assert_eq!((one.genus(), hole.genus(), plug.genus()), (0, 1, 0));
        // Put back, the plug fills the hole again.
        let full = made(&hole, &plug, Join::Union);
        near(full.measures().volume, 1e5);
        assert_eq!((full.solids(), full.genus()), (1, 0));
    }
}

/// What was asked of a body with round edges is asked of one with these.
#[test]
fn a_slanting_end_moves_grows_and_is_not_rounded() {
    let (r, c, angle) = (5.0, 20.0, 0.6f64);
    let pin = made(&body(&circle(0.0, 0.0, r), 0.0, 60.0), &over(Point3::new(0.0, 0.0, c), angle), Join::Cut);
    let turn = Transform::rotation(Point3::new(3.0, 1.0, 4.0), Dir3::new(Vec3::new(1.0, 2.0, 3.0)).unwrap(), 17.3);
    for by in [turn, turn.then(&Transform::mirror(Point3::ORIGIN, Dir3::X))] {
        let there = pin.placed(&by).unwrap();
        near(there.measures().volume, pin.measures().volume);
        assert!(there.measures().centroid.distance(by.apply_point(pin.measures().centroid)) < 1e-9);
    }
    // Every face half a mm out: the axis from half a mm below to where the slanting face has gone.
    let more = pin.with_faces_moved(&vec![0.5; pin.counts().faces]).unwrap();
    near(more.measures().volume, PI * 5.5 * 5.5 * (c + 0.5 + 0.5 / angle.cos()));
    let refused = (0..pin.joints().count()).filter(|j| {
        let e = pin.with_edges_eased(&[*j], Ease::Round(0.5)).unwrap_err();
        e.to_string().contains("bends")
    });
    assert!(refused.count() >= 2);
}

/// Two bars that cross meet in a curve of the fourth degree, which a fitted edge holds.
#[test]
fn two_bars_that_cross_measure_as_their_slices_say() {
    let bar = body(&circle(0.0, 0.0, 5.0), -20.0, 40.0);
    let lean = Transform::rotation(Point3::ORIGIN, Dir3::X, 40.0);
    let other = Body::new(moved(round_prism(&circle(0.0, 0.0, 3.0), &[], -20.0, 40.0), &lean)).unwrap();
    let common = crate::pipes::both(5.0, 3.0, 0.0, 40.0);
    let [one, two] = [&bar, &other].map(|b| b.measures().volume);
    for (how, want) in [(Join::Union, one + two - common), (Join::Cut, one - common), (Join::Common, common)] {
        let got = made(&bar, &other, how).measures();
        assert!((got.volume - want).abs() < 1e-6 * got.area, "{how:?}: {} for {want}", got.volume);
    }
}

/// A shape by its profile, its height and where it stands.
#[derive(Clone, Debug)]
struct Tool {
    kind: usize,
    size: [f64; 3],
    lean: [f64; 2],
    at: [f64; 3],
}

impl Tool {
    fn place(&self) -> Transform {
        let [up, round] = self.lean;
        Transform::rotation(Point3::ORIGIN, Dir3::Y, up)
            .then(&Transform::rotation(Point3::ORIGIN, Dir3::Z, round))
            .then(&Transform::translation(Vec3::new(self.at[0], self.at[1], self.at[2])))
    }

    /// Whether one of its faces goes almost, but not quite, along the axis of the bar.
    fn steep(&self, bar: &Tool) -> bool {
        let axis = bar.place().apply_vec(Dir3::Z.vec());
        [Dir3::X, Dir3::Y, Dir3::Z].iter().any(|n| {
            let rate = self.place().apply_vec(n.vec()).dot(axis).abs();
            rate > 1e-10 && rate < 1.01e-4
        })
    }

    fn body(&self, by: &Transform) -> Body {
        let [a, b, high] = self.size;
        let round = match self.kind {
            0 => straight(&rect(-a, -b, a, b)),
            1 => slot(a.min(b), a + b),
            _ => circle(0.0, 0.0, a),
        };
        Body::new(moved(round_prism(&round, &[], -high, 2.0 * high), &self.place().then(by))).unwrap()
    }
}

fn tool(kinds: std::ops::Range<usize>) -> impl Strategy<Value = Tool> {
    let whole = |r: std::ops::Range<i32>| r.prop_map(f64::from);
    let lean = prop_oneof![Just(0.0), Just(30.0), Just(90.0), -80.0..80.0f64];
    let round = prop_oneof![Just(0.0), Just(45.0), 0.0..360.0f64];
    let at = || prop_oneof![whole(-3..4), -4.0..4.0f64];
    let size = || prop_oneof![whole(1..5), 0.8..4.0f64];
    (kinds, [size(), size(), size()], (lean, round), [at(), at(), at()]).prop_map(|(kind, size, lean, at)| Tool {
        kind,
        size,
        lean: lean.into(),
        at,
    })
}

fn volume(a: &Body, b: &Body, how: Join) -> Result<f64, Refusal> {
    match join(a, b, how) {
        Ok(j) => Ok(j.body.measures().volume),
        Err(Refusal::Nothing) => Ok(0.0),
        Err(e) => Err(e),
    }
}

fn place() -> impl Strategy<Value = Transform> {
    prop_oneof![
        Just(Transform::IDENTITY),
        (-180.0..180.0f64).prop_map(|d| {
            Transform::rotation(Point3::ORIGIN, Dir3::new(Vec3::new(1.0, 2.0, 3.0)).unwrap(), d)
                .then(&Transform::translation(Vec3::new(5e4, -3e4, 100.0)))
        })
    ]
}

/// What the steps make of a round bar, each step checked: what is in both is counted twice in the two.
fn built(first: &Tool, steps: &[(Tool, Join)], by: &Transform) -> Result<(Body, Vec<(Body, Join)>), TestCaseError> {
    let (mut now, mut taken) = (first.body(by), vec![]);
    for (t, how) in steps {
        let other = t.body(by);
        let all = [Join::Union, Join::Cut, Join::Common].map(|h| volume(&now, &other, h));
        for e in all.iter().filter_map(|v| v.as_ref().err()) {
            let known = matches!(e, Refusal::Unsound { .. }) || matches!(e, Refusal::Slanting { .. }) && t.steep(first);
            prop_assert!(known, "{e}: {first:?} {steps:?}");
        }
        let (a, b) = (now.measures().volume, other.measures().volume);
        let close = |x: f64, y: f64| (x - y).abs() < 1e-5 * (a + b);
        if let [Ok(union), _, Ok(common)] = &all {
            prop_assert!(close(union + common, a + b), "{union} and {common} of {a} and {b}: {first:?} {steps:?}");
        }
        if let [_, Ok(cut), Ok(common)] = &all {
            prop_assert!(close(cut + common, a), "{cut} and {common} of {a}: {first:?} {steps:?}");
        }
        if let Ok(j) = join(&now, &other, *how) {
            now = j.body;
            taken.push((other, *how));
        }
    }
    Ok((now, taken))
}

fn how() -> impl Strategy<Value = Join> {
    prop_oneof![Just(Join::Union), Just(Join::Cut), Just(Join::Common)]
}

fn steps(most: usize) -> impl Strategy<Value = Vec<(Tool, Join)>> {
    prop::collection::vec((prop_oneof![2 => tool(0..1), 1 => tool(1..3)], how()), 1..most)
}

/// The round ones among them stand along the first: two that cross are refused.
fn beside(first: &Tool, mut steps: Vec<(Tool, Join)>) -> Vec<(Tool, Join)> {
    for (t, _) in steps.iter_mut().filter(|(t, _)| t.kind > 0) {
        t.lean = first.lean;
    }
    steps
}

/// Every face a little out and back again, by the area.
fn grows(b: &Body, by: f64) -> Result<(), TestCaseError> {
    let all = |b: &Body, by: f64| b.with_faces_moved(&vec![by; b.counts().faces]);
    let (Ok(more), Ok(less)) = (all(b, by), all(b, -by)) else { return Err(TestCaseError::reject("used up")) };
    let [m, now, l] = [&more, b, &less].map(Body::measures);
    let rate = (m.volume - l.volume) / (2.0 * by);
    let bend = (m.area + l.area - 2.0 * now.area).abs();
    prop_assert!((rate - now.area).abs() <= bend + 1e-5 * now.area, "{rate} for {}, {bend}", now.area);
    let back = all(&more, -by).map_err(|e| TestCaseError::fail(e.to_string()))?;
    prop_assert!((back.measures().volume - now.volume).abs() <= 1e-5 * now.volume);
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig { max_global_rejects: 100_000, ..ProptestConfig::with_cases(40) })]

    /// Bars, slots and blocks in any place, one after another: what is made adds up, holds the points it should, and is drawn
    /// closed; what is not made is refused by name.
    #[test]
    fn bars_and_blocks_at_any_angle(
        first in tool(1..3), steps in steps(4), by in place(),
    ) {
        let steps = beside(&first, steps);
        let (now, taken) = built(&first, &steps, &by)?;
        let start = first.body(&by);
        for i in 0..200 {
            let t = f64::from(i);
            let p = Point3::new((t * 0.618_034).fract(), (t * 0.754_878).fract(), (t * 0.569_84).fract());
            let p = by.apply_point(Point3::ORIGIN.lerp(p, 12.0) - Vec3::new(6.0, 6.0, 6.0));
            let want = taken.iter().try_fold(start.contains(p), |had, (b, how)| {
                let (had, there) = (had?, b.contains(p)?);
                Some(Some(match how {
                    Join::Union => had || there,
                    Join::Cut => had && !there,
                    Join::Common => had && there,
                }))
            });
            if let (Some(Some(want)), Some(got)) = (want, now.contains(p)) {
                prop_assert_eq!(got, want, "at {:?} of {:?} {:?}", p, first, steps);
            }
        }
        let (fine, m) = (Fineness { bow: 0.01, turn: 0.3 }, now.measures());
        let d = now.draw(fine).ok_or_else(|| TestCaseError::fail(format!("not drawn: {first:?} {steps:?}")))?;
        let drawn = closed_but(&d, 0.01);
        prop_assert!((drawn - m.volume).abs() < 0.01 * m.area, "{drawn} for {}: {first:?} {steps:?}", m.volume);
    }

    /// A plane cuts what is made in as much as it cuts from its parts.
    #[test]
    fn slanting_solids_are_cut_in_as_much_as_their_parts(
        first in tool(1..3), other in tool(0..1), by in place(), way in (0.0..6.2f64, -1.5..1.5f64), off in -2.0..2.0f64,
    ) {
        let (a, b) = (first.body(&by), other.body(&by));
        let all = [Join::Cut, Join::Common].map(|h| join(&a, &b, h));
        let [Ok(cut), Ok(common)] = all else { return Err(TestCaseError::reject("clear of each other")) };
        let n = Vec3::new(way.1.cos() * way.0.cos(), way.1.cos() * way.0.sin(), way.1.sin());
        let at = Point3::new(first.at[0], first.at[1], first.at[2]) + n * off;
        let plane = Plane::new(by.apply_point(at), by.apply_dir(Dir3::new(n).unwrap()));
        let area = |b: &Body| match b.section(&plane) {
            Ok(s) => Ok(s.area),
            Err(Unclear::Corners { .. } | Unclear::Steep { .. }) => Err(TestCaseError::reject("too near a corner")),
        };
        let (whole, parts) = (area(&a)?, area(&cut.body)? + area(&common.body)?);
        prop_assert!((whole - parts).abs() < 1e-5 * (1.0 + whole), "{parts} for {whole}: {first:?} {other:?} {plane:?}");
    }

    /// Its faces move out and in, and the ellipses with them.
    #[test]
    fn slanting_solids_grow_by_their_area(first in tool(1..3), other in tool(0..1), by in place(), far in 1e-3..0.05f64) {
        let Ok(cut) = join(&first.body(&by), &other.body(&by), Join::Cut) else { return Err(TestCaseError::reject("nothing left")) };
        grows(&cut.body, far)?;
    }

    /// Seen from any side its lines are where rays through its triangles say.
    #[test]
    fn slanting_solids_seen(
        first in tool(1..3), steps in steps(3), by in place(),
        way in (0.0..6.2f64, prop_oneof![Just(0.0), Just(FRAC_PI_2), -1.5..1.5f64]),
        from in prop_oneof![Just(30.0), -3.0..3.0f64],
    ) {
        let steps = beside(&first, steps);
        let (now, _) = built(&first, &steps, &Transform::IDENTITY)?;
        let z = Dir3::new(Vec3::new(way.1.cos() * way.0.cos(), way.1.cos() * way.0.sin(), way.1.sin())).unwrap();
        let own = Frame::new(Point3::new(0.1, 0.2, 0.3) + z * from, z, None);
        let there = Frame::new(by.apply_point(own.origin), by.apply_dir(own.z()), Some(by.apply_dir(own.x())));
        let told = || format!("{first:?} {steps:?} way {way:?} from {from}");
        sees(&now, &by, &own, &there, Fineness { bow: 2e-3, turn: 0.1 }, &|_| false, &told)?;
    }
}

/// A slot through a bar, a third of a millimetre under its round top: its corner is not seen from above.
#[test]
fn an_edge_close_under_a_round_face_is_hidden() {
    let bar = Tool {
        kind: 2,
        size: [1.3927065999137596, 1.0, 2.0],
        lean: [90.0, 45.0],
        at: [-0.5744017997379428, 1.0, -3.796545666805406],
    };
    let block =
        Tool { kind: 0, size: [1.0, 2.0, 1.0], lean: [90.0, 45.0], at: [-1.9539582913243905, 0.0, -3.743873968643321] };
    let (now, taken) = built(&bar, &[(block, Join::Cut)], &Transform::IDENTITY).unwrap();
    assert_eq!(taken.len(), 1);
    let z = Dir3::new(Vec3::new(0.0, 0.0, 1.0)).unwrap();
    let own = Frame::new(Point3::new(0.1, 0.2, 30.3), z, None);
    // The corner of the slot lies square to the bar: its middle is right under the seam of the bar's two round halves.
    let lines = seen(&[(&now, Transform::IDENTITY)], &own).unwrap();
    let corner = lines.iter().find(|l| l.faces == [6, 7]).expect("the corner of the slot");
    assert!(corner.hidden, "{corner:?}");
    sees(&now, &Transform::IDENTITY, &own, &own, Fineness { bow: 2e-3, turn: 0.1 }, &|_| false, &String::new).unwrap();
}
