//! From one outline to another above it, and to a point: what they hold is known from the two outlines and the one halfway.

use crate::rig::{Round, circle, rect, straight};
use crate::turns::ring;
use crate::winds::close;
use ludwig_kernel::{Source, Surface, Sweep, Top, Unlofted, loft, sweep, taper};
use ludwig_math::curve::Plane;
use ludwig_math::tol::Tol;
use ludwig_math::transform::Frame;
use ludwig_math::vec::{Dir3, Point2, Point3};
use proptest::prelude::*;
use std::collections::BTreeSet;
use std::f64::consts::TAU;

const T: Tol = Tol::RESOLUTION;

fn ground() -> Frame {
    Frame::new(Point3::ORIGIN, Dir3::Z, Some(Dir3::X))
}

fn flat(all: &[(f64, f64)]) -> Vec<Point2> {
    all.iter().map(|(x, y)| Point2::new(*x, *y)).collect()
}

fn lofted(rings: &[Round], top: Top, height: f64) -> Result<Sweep, Unlofted> {
    loft(&rings.iter().map(ring).collect::<Vec<_>>(), top, &ground(), height, T)
}

fn tapered(rings: &[Round], lean: f64, height: f64) -> Result<Sweep, Unlofted> {
    taper(&rings.iter().map(ring).collect::<Vec<_>>(), lean, &ground(), height, T)
}

fn area(all: &[(f64, f64)]) -> f64 {
    let next = all.iter().cycle().skip(1);
    0.5 * all.iter().zip(next).map(|(a, b)| a.0 * b.1 - a.1 * b.0).sum::<f64>()
}

fn volume(s: &Sweep) -> f64 {
    s.body.measures().volume
}

/// An L with its corner at the origin, wide and deep, its arms so thick.
fn ell(wide: f64, deep: f64, thick: f64) -> Vec<(f64, f64)> {
    vec![(0.0, 0.0), (wide, 0.0), (wide, thick), (thick, thick), (thick, deep), (0.0, deep)]
}

#[test]
fn a_tapered_column_is_a_pyramid_without_its_top() {
    // 600 square at its foot, each side in by a tenth of its height.
    let foot = rect(-300.0, -300.0, 300.0, 300.0);
    let column = tapered(&[straight(&foot)], 0.1, 2000.0).unwrap();
    let c = column.body.counts();
    assert_eq!((c.vertices, c.edges, c.faces), (8, 12, 6));
    close(volume(&column), 2000.0 / 3.0 * (360_000.0 + 40_000.0 + 120_000.0), 1e-13);
    close(column.body.measures().area, 360_000.0 + 40_000.0 + 2.0 * (600.0 + 200.0) * 2000.0_f64.hypot(200.0), 1e-13);
    let sides = (0..4).map(|span| Source::Side { ring: 0, span });
    assert_eq!(column.sources, sides.chain([Source::Start, Source::End]).collect::<Vec<_>>());
    // Outward it is a hopper, as much as the column upside down.
    let hopper = tapered(&[straight(&rect(-100.0, -100.0, 100.0, 100.0))], -0.1, 2000.0).unwrap();
    close(volume(&hopper), volume(&column), 1e-13);
}

#[test]
fn without_a_lean_it_is_the_plain_sweep_to_the_bit() {
    let rings = [straight(&ell(900.0, 700.0, 200.0)), circle(100.0, 100.0, 50.0)];
    let own: Vec<_> = rings.iter().map(ring).collect();
    let plain = sweep(&own, &ground(), 300.0, T).unwrap();
    assert_eq!(tapered(&rings, 0.0, 300.0).unwrap(), plain);
}

#[test]
fn to_a_point_it_holds_a_third() {
    let many: Vec<_> = (0..12).map(|k| f64::from(k) * TAU / 12.0).map(|a| (500.0 * a.cos(), 500.0 * a.sin())).collect();
    for foot in
        [rect(0.0, 0.0, 400.0, 300.0), vec![(0.0, 0.0), (500.0, 0.0), (100.0, 400.0)], many, ell(900.0, 700.0, 300.0)]
    {
        let n = foot.len();
        // Over the outline or far beside it, and drawn either way round.
        for tip in [(100.0, 100.0), (2000.0, -300.0)] {
            let back: Vec<_> = foot.iter().rev().copied().collect();
            for foot in [&foot, &back] {
                let spire = lofted(&[straight(foot)], Top::Point(Point2::new(tip.0, tip.1)), 900.0).unwrap();
                let c = spire.body.counts();
                assert_eq!((c.vertices, c.edges, c.faces), (n + 1, 2 * n, n + 1));
                close(volume(&spire), area(foot).abs() * 300.0, 1e-12);
                assert!(!spire.sources.contains(&Source::End), "a point is no face");
            }
        }
    }
}

#[test]
fn a_hole_leans_the_other_way_and_leaves_an_even_wall() {
    // A hopper 400 square with walls 20 thick, seen square to its height; each side goes out by half its height.
    let [out, own] = [200.0, 180.0].map(|r| straight(&rect(-r, -r, r, r)));
    let hopper = tapered(&[out.clone(), own.clone()], 0.0, 600.0).unwrap();
    let c = hopper.body.counts();
    assert_eq!((c.vertices, c.edges, c.faces), (16, 24, 10));
    let tops = [flat(&rect(-500.0, -500.0, 500.0, 500.0)), flat(&rect(-480.0, -480.0, 480.0, 480.0))];
    let wide = lofted(&[out, own], Top::Rings(&tops), 600.0).unwrap();
    let full = |a: f64, b: f64| 600.0 / 3.0 * (a * a + b * b + a * b);
    close(volume(&wide), full(400.0, 1000.0) - full(360.0, 960.0), 1e-12);
    assert_eq!(wide.body.genus(), 1);
    // By a lean both the outline and the hole give way to the solid, which so grows thinner.
    let [out, own] = [200.0, 100.0].map(|r| straight(&rect(-r, -r, r, r)));
    let thin = tapered(&[out, own], 0.05, 600.0).unwrap();
    close(volume(&thin), full(400.0, 340.0) - full(200.0, 260.0), 1e-12);
}

/// Two outlines with no inward corner, however many each has: a face for each side, two that run beside each other share one, and
/// the volume that the two areas and the one halfway give.
#[test]
fn unlike_outlines_make_the_least_body_that_holds_both() {
    let eight: Vec<(f64, f64)> =
        (0..8).map(|k| f64::from(k) * TAU / 8.0).map(|a| (90.0 * a.cos(), 90.0 * a.sin())).collect();
    let turned: Vec<_> =
        (0..8).map(|k| (f64::from(k) + 0.5) * TAU / 8.0).map(|a| (90.0 * a.cos(), 90.0 * a.sin())).collect();
    let (square, back) = (rect(-200.0, -150.0, 200.0, 150.0), |mut all: Vec<_>| {
        all.reverse();
        all
    });
    let three = vec![(-50.0, -40.0), (60.0, -40.0), (0.0, 70.0)];
    for (foot, top, faces) in [
        (square.clone(), eight.clone(), 12),
        (square.clone(), turned.clone(), 8),
        (square.clone(), back(turned.clone()), 8),
        (back(square.clone()), three.clone(), 6),
        (three, square, 6),
    ] {
        let s = lofted(&[straight(&foot)], Top::Rings(&[flat(&top)]), 500.0).unwrap();
        assert_eq!(s.sources.len(), faces + 2, "{:?}", s.sources);
        let own: BTreeSet<_> = s.sources.iter().collect();
        assert_eq!(own.len(), faces + 2);
        close(volume(&s), between(&foot, &top, 500.0), 1e-12);
    }
}

/// By the areas and the mixed area, which is half of what each side of the one is long times how far the other reaches out from it.
fn between(foot: &[(f64, f64)], top: &[(f64, f64)], height: f64) -> f64 {
    let sign = area(top).signum();
    let mixed: f64 = (0..top.len())
        .map(|i| {
            let (a, b) = (top[i], top[(i + 1) % top.len()]);
            let out = (sign * (b.1 - a.1), sign * (a.0 - b.0));
            foot.iter().map(|p| p.0 * out.0 + p.1 * out.1).fold(f64::MIN, f64::max)
        })
        .sum();
    height / 3.0 * (area(foot).abs() + 0.5 * mixed + area(top).abs())
}

proptest! {
    #[test]
    fn any_two_outlines_without_an_inward_corner_go_together(
        foot in prop::collection::vec(0.15..1.0f64, 3..12), top in prop::collection::vec(0.15..1.0f64, 3..12),
        turn in 0.0..6.0f64, off in (-400.0..400.0f64, -400.0..400.0f64), wide in 20.0..900.0f64,
    ) {
        // Corners on a circle, each on from the last by its share of the round.
        let ring = |shares: &[f64], turn: f64, r: f64, at: (f64, f64)| -> Vec<(f64, f64)> {
            let all: f64 = shares.iter().sum();
            let mut a = turn;
            shares.iter().map(|s| { a += s / all * TAU; (at.0 + r * a.cos(), at.1 + r * a.sin()) }).collect()
        };
        let (foot, top) = (ring(&foot, 0.0, 300.0, (0.0, 0.0)), ring(&top, turn, wide, off));
        prop_assume!(foot.len() != top.len());
        let s = lofted(&[straight(&foot)], Top::Rings(&[flat(&top)]), 500.0).unwrap();
        close(volume(&s), between(&foot, &top, 500.0), 1e-9);
    }
}

#[test]
fn what_has_no_flat_sides_is_refused_by_name() {
    let foot = straight(&rect(0.0, 0.0, 400.0, 300.0));
    let no = |rings: &[Round], top: Top| lofted(rings, top, 500.0).unwrap_err();
    // Turned by a little on its way up.
    let turned = [flat(&[(0.0, 0.0), (400.0, 30.0), (400.0, 330.0), (0.0, 300.0)])];
    assert!(matches!(no(std::slice::from_ref(&foot), Top::Rings(&turned)), Unlofted::Twisted { ring: 0, span: 0, .. }));
    let dent = [flat(&[(0.0, 0.0), (400.0, 0.0), (400.0, 300.0), (200.0, 100.0), (0.0, 300.0)])];
    assert_eq!(no(std::slice::from_ref(&foot), Top::Rings(&dent)), Unlofted::Inward);
    assert_eq!(no(std::slice::from_ref(&foot), Top::Rings(&[])), Unlofted::Unlike { ring: 0 });
    assert_eq!(no(&[circle(0.0, 0.0, 100.0)], Top::Point(Point2::ORIGIN)), Unlofted::Round { ring: 0, span: 0 });
    let hole = straight(&rect(100.0, 100.0, 200.0, 200.0));
    assert_eq!(no(&[foot.clone(), hole], Top::Point(Point2::ORIGIN)), Unlofted::Holed);
    // The short sides are used up at 1,500, before the top.
    assert_eq!(tapered(std::slice::from_ref(&foot), 0.1, 1600.0).unwrap_err(), Unlofted::Gone { ring: 0, span: 1 });
    assert!(tapered(std::slice::from_ref(&foot), 0.1, 1400.0).is_ok());
    assert!(matches!(tapered(std::slice::from_ref(&foot), 0.1, -100.0).unwrap_err(), Unlofted::Unsound(_)));
    for (e, words) in [
        (Unlofted::Twisted { ring: 0, span: 1, off: 3.0 }, "side 2"),
        (Unlofted::Gone { ring: 0, span: 1 }, "side 2"),
        (Unlofted::Holed, "hole"),
    ] {
        assert!(e.to_string().contains(words), "{e}");
    }
}

/// An outline round the origin with a corner at each of these angles and distances.
fn star() -> impl Strategy<Value = Vec<(f64, f64)>> {
    proptest::collection::vec((0.15..0.85_f64, 300.0..900.0_f64), 3..9).prop_map(|all| {
        let n = all.len() as f64;
        all.iter()
            .enumerate()
            .map(|(k, (a, r))| ((k as f64 + a) * TAU / n, *r))
            .map(|(a, r)| (r * a.cos(), r * a.sin()))
            .collect()
    })
}

proptest! {
    /// Cut anywhere on its way it is as wide as the two outlines say, and in all it holds what Simpson's rule says, which is exact here.
    #[test]
    fn any_outline_leans_to_its_like(
        foot in star(), share in 0.2..2.5_f64, by in (-900.0..900.0_f64, -900.0..900.0_f64), height in 100.0..3000.0_f64,
        at in 0.05..0.95_f64, back: bool,
    ) {
        let mut foot = foot;
        if back {
            foot.reverse();
        }
        let up = |t: f64| -> Vec<(f64, f64)> {
            let k = 1.0 + (share - 1.0) * t;
            foot.iter().map(|(x, y)| (k * x + t * by.0, k * y + t * by.1)).collect()
        };
        let made = lofted(&[straight(&foot)], Top::Rings(&[flat(&up(1.0))]), height).unwrap();
        let [a, b, c] = [0.0, 0.5, 1.0].map(|t| area(&up(t)).abs());
        close(volume(&made), height / 6.0 * (a + 4.0 * b + c), 1e-11);
        let level = Plane::new(Point3::new(0.0, 0.0, at * height), Dir3::Z);
        close(made.body.section(&level).unwrap().area, area(&up(at)).abs(), 1e-10);
    }

    /// Each side in by as much: the area falls by the outline's length and by what its corners take.
    #[test]
    fn any_outline_leans_in_by_as_much_on_each_side(foot in star(), lean in 0.0..0.05_f64, height in 100.0..800.0_f64) {
        let made = match tapered(&[straight(&foot)], lean, height) {
            Ok(made) => made,
            Err(Unlofted::Gone { .. } | Unlofted::Unsound(_)) => return Err(TestCaseError::reject("too narrow")),
            Err(e) => panic!("{e}"),
        };
        for f in 0..foot.len() {
            let Some(Surface::Plane(p)) = made.body.face_surface(f) else { panic!("a flat side") };
            let up = p.normal().dot(Dir3::Z);
            prop_assert!((up - lean / lean.hypot(1.0)).abs() < 1e-9, "{up}");
        }
    }
}
