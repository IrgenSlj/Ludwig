//! Round bars of two sizes, or whose axes pass each other: the edges they join in are curves that no closed form holds.

use crate::rig::{circle, moved, round_prism};
use crate::round_cuts::{closed_but, cut};
use crate::seen_round::sees;
use ludwig_kernel::{Body, CutArc, Fineness, Join, Refusal, Surface, gap, join};
use ludwig_math::curve::Plane;
use ludwig_math::transform::{Frame, Transform};
use ludwig_math::vec::{Dir3, Point3, Vec3};
use proptest::prelude::*;
use std::f64::consts::PI;

/// A bar about z from `low` to `high`, its two seams turned by `seam`, then leaned by `lean`, both in degrees, and set aside by `off`.
fn bar(r: f64, low: f64, high: f64, seam: f64, lean: f64, off: f64) -> Body {
    let o = Point3::ORIGIN;
    let by = Transform::rotation(o, Dir3::Z, seam)
        .then(&Transform::rotation(o, Dir3::X, lean))
        .then(&Transform::translation(Vec3::new(off, 0.0, 0.0)));
    Body::new(moved(round_prism(&circle(0.0, 0.0, r), &[], low, high - low), &by)).unwrap()
}

fn made(a: &Body, b: &Body, how: Join) -> Body {
    join(a, b, how).unwrap_or_else(|e| panic!("{how:?}: {e}")).body
}

/// What two endless bars have in common: at each place along the line square to both axes a rhombus, as wide as either is there. The
/// place goes as a cosine, so that both roots are smooth to the ends and the sum is as near as rounding.
pub(crate) fn both(r: f64, s: f64, off: f64, degrees: f64) -> f64 {
    let (low, high) = ((-r).max(off - s), r.min(off + s));
    let (middle, half) = (0.5 * (low + high), 0.5 * (high - low));
    let n = 4000;
    let step = PI / f64::from(n);
    let sum: f64 = (0..n)
        .map(|k| {
            let t = (f64::from(k) + 0.5) * step;
            let x = middle - half * t.cos();
            let wide = |r: f64, x: f64| ((r - x) * (r + x)).max(0.0).sqrt();
            4.0 * wide(r, x) * wide(s, x - off) * half * t.sin()
        })
        .sum();
    sum * step / degrees.to_radians().sin()
}

/// The edges are within a millionth of a millimetre of the curve, so a body is as near as that over all its skin.
fn holds(b: &Body, volume: f64) {
    let m = b.measures();
    assert!((m.volume - volume).abs() <= 1e-6 * m.area, "{} for {volume}, with a skin of {}", m.volume, m.area);
}

fn tight(b: &Body) -> f64 {
    (0..).map_while(|v| b.vertex(v)).map(|v| v.tol.mm()).fold(0.0, f64::max)
}

/// A small bar right through a large one, straight or slanting, through its axis or beside it; the seams anywhere.
#[test]
fn a_bar_goes_through_a_larger_one() {
    for (r, s, off, degrees, seams) in [
        (10.0, 5.0, 0.0, 90.0f64, [0.0, 0.0]),
        (10.0, 5.0, 0.0, 90.0, [17.0, 41.0]),
        (10.0, 5.0, 3.0, 90.0, [0.0, 0.0]),
        (10.0, 5.0, 3.0, 50.0, [17.0, 41.0]),
        (1000.0, 60.0, -700.0, 35.0, [80.0, 3.0]),
        (10.0, 9.9, 0.0, 90.0, [17.0, 41.0]),
        (10.0, 9.99, 0.0, 70.0, [0.0, 90.0]),
    ] {
        let long = 6.0 * r;
        let (a, b) = (bar(r, -long, long, seams[0], 0.0, 0.0), bar(s, -long, long, seams[1], degrees, off));
        let [va, vb] = [r, s].map(|r| PI * r * r * 2.0 * long);
        let middle = both(r, s, off, degrees);
        let name = format!("{s} through {r}, {off} beside, at {degrees}");
        let want = [
            (Join::Common, [&a, &b], middle, [1, 0]),
            (Join::Union, [&a, &b], va + vb - middle, [1, 0]),
            (Join::Cut, [&a, &b], va - middle, [1, 1]),
            (Join::Cut, [&b, &a], vb - middle, [2, 0]),
        ];
        for (how, [one, two], volume, [solids, genus]) in want {
            let made = made(one, two, how);
            holds(&made, volume);
            assert_eq!([made.solids(), made.genus()], [solids, genus], "{name}: {how:?}");
            assert!(tight(&made) < 1e-5, "{name}: {}", tight(&made));
            let bow = 1e-3 * s;
            let d = made.draw(Fineness { bow, turn: 0.2 }).expect("drawn");
            let m = made.measures();
            assert!((closed_but(&d, bow) - m.volume).abs() < 2.0 * bow * m.area, "{name}: {how:?}");
        }
        for how in [Join::Common, Join::Union] {
            holds(&made(&b, &a, how), made(&a, &b, how).measures().volume);
        }
    }
}

/// Bars that bite into each other's side: one closed curve that turns back round both axes.
#[test]
fn bars_bite_into_each_other() {
    for (r, s, off, degrees, seams) in [
        (10.0, 5.0, 8.0, 90.0f64, [20.0, 50.0]),
        (10.0, 5.0, 8.0, 90.0, [0.0, 0.0]),
        (10.0, 10.0, 7.0, 40.0, [20.0, 50.0]),
        (10.0, 5.0, 14.9, 65.0, [70.0, 50.0]),
    ] {
        let long = 6.0 * r;
        let (a, b) = (bar(r, -long, long, seams[0], 0.0, 0.0), bar(s, -long, long, seams[1], degrees, off));
        let [va, vb] = [r, s].map(|r| PI * r * r * 2.0 * long);
        let middle = both(r, s, off, degrees);
        holds(&made(&a, &b, Join::Common), middle);
        holds(&made(&a, &b, Join::Union), va + vb - middle);
        holds(&made(&a, &b, Join::Cut), va - middle);
        holds(&made(&b, &a, Join::Cut), vb - middle);
    }
}

/// A branch of a pipe: the two made one, then bored.
#[test]
fn a_branch_of_another_size_is_open_to_the_pipe() {
    let tee = |r: f64, s: f64, far: f64| {
        made(&bar(r, -far, far, 15.0, 0.0, 0.0), &bar(s, 0.0, far, 50.0, 70.0, 0.0), Join::Union)
    };
    let (outside, inside) = (tee(50.0, 30.0, 300.0), tee(46.0, 27.0, 310.0));
    let pipe = made(&outside, &inside, Join::Cut);
    assert_eq!((pipe.solids(), pipe.genus()), (1, 2));
    let half = |r: f64, s: f64| 0.5 * both(r, s, 0.0, 70.0);
    let skin = |r: f64, s: f64| PI * (r * r * 600.0 + s * s * 300.0) - half(r, s);
    holds(&pipe, skin(50.0, 30.0) - skin(46.0, 27.0));
}

/// The faces moved out or in: the edge goes to where the two bodies now meet. And a layer round the branch and its pipe is a pipe's wall.
#[test]
fn the_faces_of_a_branch_are_moved() {
    for (off, lean) in [(0.0, 70.0), (12.0, 90.0), (15.0, 50.0)] {
        let tee = |more: f64, far: f64| {
            let (r, s) = (50.0 + more, 30.0 + more);
            made(&bar(r, -far, far, 15.0, 0.0, 0.0), &bar(s, 0.0, far, 50.0, lean, off), Join::Union)
        };
        let solid = tee(0.0, 300.0);
        for by in [2.0, -4.0] {
            let want = tee(by, 300.0 + by).measures();
            let got = solid.with_faces_moved(&vec![by; solid.counts().faces]).unwrap();
            assert!((got.measures().volume - want.volume).abs() < 2e-6 * want.area, "{off} {lean} {by}");
            assert!(tight(&got) < 1e-5);
        }
        let open: Vec<usize> =
            (0..solid.counts().faces).filter(|f| matches!(solid.face_surface(*f), Some(Surface::Plane(_)))).collect();
        let wall = solid.layer(4.0, 0.0, &open).unwrap().body;
        let [out, within] = [tee(0.0, 300.0), tee(-4.0, 300.0)].map(|b| b.measures().volume);
        assert!((wall.measures().volume - (out - within)).abs() < 2e-6 * wall.measures().area, "{off} {lean}");
        assert_eq!((wall.solids(), wall.genus()), (1, 2));
    }
}

/// One that touches from within crosses in a figure of eight: no edges are made of it.
#[test]
fn a_figure_of_eight_is_refused_by_name() {
    let (a, b) = (bar(10.0, -60.0, 60.0, 20.0, 0.0, 0.0), bar(5.0, -60.0, 60.0, 50.0, 90.0, 5.0));
    for how in [Join::Common, Join::Union, Join::Cut] {
        assert!(matches!(join(&a, &b, how), Err(Refusal::Slanting { .. })));
    }
}

/// Cut level with one of the bars, a slice of what both have in common is a strip of the other's circle; and so many slices any way
/// through a body add up to it.
#[test]
fn they_are_cut_at_any_slant() {
    let (a, b) = (bar(10.0, -40.0, 40.0, 15.0, 0.0, 0.0), bar(6.0, -40.0, 40.0, 50.0, 90.0, 5.0));
    let common = made(&a, &b, Join::Common);
    let level = cut(&common, &Plane::new(Point3::new(0.0, 0.0, 1.5), Dir3::Z)).unwrap();
    let side = |x: f64| 0.5 * (x * (100.0 - x * x).sqrt() + 100.0 * (x / 10.0).asin());
    let wide = (36.0f64 - 1.5 * 1.5).sqrt();
    let want = 2.0 * (side((5.0 + wide).min(10.0)) - side(5.0 - wide));
    assert!((level.area - want).abs() < 1e-5, "{} for {want}", level.area);
    let way = Dir3::new(Vec3::new(0.3, -0.5, 0.7)).unwrap();
    for (body, far) in [(&common, 20.0), (&made(&a, &b, Join::Union), 60.0)] {
        let n = 1200;
        let step = 2.0 * far / f64::from(n);
        let slices =
            (0..n).map(|k| cut(body, &Plane::new(Point3::ORIGIN + way * ((f64::from(k) + 0.5) * step - far), way)));
        let all: Vec<_> = slices.map(Result::unwrap).collect();
        let sum: f64 = all.iter().map(|s| s.area * step).sum();
        let volume = body.measures().volume;
        assert!((sum / volume - 1.0).abs() < 1e-3, "{sum} for {volume}");
        assert!(all.iter().flat_map(|s| &s.loops).flat_map(|l| &l.arcs).any(|a| matches!(a, Some(CutArc::Oval(_)))));
    }
}

/// What lies beside a pipe with a branch is as far off as it is from the nearer of the two, and off the seam between them.
#[test]
fn the_gap_to_a_branch() {
    let tee = made(&bar(50.0, -300.0, 300.0, 15.0, 0.0, 0.0), &bar(30.0, 0.0, 300.0, 50.0, 90.0, 0.0), Join::Union);
    let pin = |at: Vec3| bar(1.0, -1.0, 1.0, 0.0, 0.0, 0.0).placed(&Transform::translation(at)).unwrap();
    // A small pin upright, beside the branch, which runs towards -y.
    let beside = gap(&tee, &pin(Vec3::new(40.0, -150.0, 0.0))).unwrap();
    assert!((beside.distance - 9.0).abs() < 1e-6, "{}", beside.distance);
    let pipe = gap(&tee, &pin(Vec3::new(0.0, 80.0, 0.0))).unwrap();
    assert!((pipe.distance - 29.0).abs() < 1e-6, "{}", pipe.distance);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(200))]

    /// Any two bars wherever they stand: what they have in common and what they are together is what each is.
    #[test]
    fn any_two_bars_cross(
        r in 5.0f64..300.0, share in 0.1f64..1.5, off in -0.98f64..0.98, degrees in 15.0f64..165.0,
        seams in [0.0f64..180.0, 0.0f64..180.0], way in [-1.0f64..1.0, -1.0f64..1.0, 0.1f64..1.0], turn in 0.0f64..360.0,
        at in [-1e4f64..1e4, -1e4f64..1e4, -1e4f64..1e4],
    ) {
        let s = r * share;
        let (off, long) = (off * (r + s), 12.0 * r.max(s));
        let by = Transform::rotation(Point3::ORIGIN, Dir3::new(Vec3::new(way[0], way[1], way[2])).unwrap(), turn)
            .then(&Transform::translation(Vec3::new(at[0], at[1], at[2])));
        let a = bar(r, -long, long, seams[0], 0.0, 0.0).placed(&by).unwrap();
        let b = bar(s, -long, long, seams[1], degrees, off).placed(&by).unwrap();
        let (one, core) = (made(&a, &b, Join::Union).measures(), made(&a, &b, Join::Common).measures());
        let (all, middle) = (a.measures().volume + b.measures().volume, both(r, s, off, degrees));
        prop_assert!((core.volume - middle).abs() <= 2e-6 * core.area + 1e-9 * middle, "{} for {middle}", core.volume);
        prop_assert!((one.volume - (all - middle)).abs() <= 2e-6 * one.area + 1e-9 * all, "{}", one.volume);
    }

    /// Seen from any side their lines are where rays through the triangles say.
    #[test]
    fn unlike_bars_are_seen(
        share in 0.3f64..0.95, off in 0.0f64..1.0, degrees in 20.0f64..160.0, seams in [0.0f64..180.0, 0.0f64..180.0],
        core in any::<bool>(), way in (0.0..6.2f64, -1.5..1.5f64), from in prop_oneof![Just(60.0), -3.0..3.0f64],
    ) {
        let (a, b) = (bar(4.0, -16.0, 16.0, seams[0], 0.0, 0.0), bar(4.0 * share, -16.0, 16.0, seams[1], degrees, 3.0 * off));
        let now = made(&a, &b, if core { Join::Common } else { Join::Union });
        let z = Dir3::new(Vec3::new(way.1.cos() * way.0.cos(), way.1.cos() * way.0.sin(), way.1.sin())).unwrap();
        let own = Frame::new(Point3::new(0.1, 0.2, 0.3) + z * from, z, None);
        let told = || format!("{share} {off} {degrees} {seams:?} {core} way {way:?} from {from}");
        sees(&now, &Transform::IDENTITY, &own, &own, Fineness { bow: 2e-3, turn: 0.1 }, &|_| false, &told)?;
    }
}

/// A seam beside the place where the edge turns back leaves a corner a millimetre from it: no bit of the edge is left out of the sums.
#[test]
fn a_seam_beside_a_turn_back() {
    let (r, s, off) = (262.0, 245.0, -256.0);
    let want = both(r, s, off, 15.0);
    for seam in [20.0, 0.5, 0.234, 0.1, 0.02] {
        let core =
            made(&bar(r, -3200.0, 3200.0, 84.0, 0.0, 0.0), &bar(s, -3200.0, 3200.0, seam, 15.0, off), Join::Common);
        let m = core.measures();
        assert!((m.volume - want).abs() < 2e-7 * m.area, "{seam}: {} for {want}, with a skin of {}", m.volume, m.area);
    }
}
