//! Offsets of one span: closed forms, the side by the sense of travel, the same bits run backwards, and a collapse on
//! an arc's inner side only. Then the raw offset of a path: each join by its closed form, on both sides of a corner.

use ludwig_math::angle::degree;
use ludwig_math::tol::{EXTENT, Tol};
use ludwig_math::vec::Point2;
use ludwig_plane::curve::{Arc, Circle, Curve, Refusal, Seg};
use ludwig_plane::offset::{Fault, Join, curve, raw};
use ludwig_plane::path::{Path, Span};
use proptest::prelude::*;

const TOL: Tol = Tol::RESOLUTION;

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn seg(a: Point2, b: Point2) -> Curve {
    Seg::new(a, b, TOL).unwrap().into()
}

fn arc(center: Point2, start: Point2, end: Point2, ccw: bool) -> Curve {
    Arc::new(center, start, end, ccw, TOL).unwrap().into()
}

fn circle(center: Point2, radius: f64) -> Curve {
    Circle::new(center, radius, TOL).unwrap().into()
}

#[test]
fn a_segment_moves_to_the_left_of_its_travel() {
    let slanted = seg(p(100.0, 200.0), p(130.0, 240.0));
    assert_eq!(curve(&slanted, 5.0, TOL), Ok(seg(p(96.0, 203.0), p(126.0, 243.0))));
    assert_eq!(curve(&slanted, -5.0, TOL), Ok(seg(p(104.0, 197.0), p(134.0, 237.0))));
    assert_eq!(curve(&slanted, 0.0, TOL), Ok(slanted));
}

#[test]
fn an_arc_moves_to_the_concentric_arc_and_a_circle_to_the_concentric_circle() {
    let c = p(1000.0, -500.0);
    let (east, north) = (p(1300.0, -500.0), p(1000.0, -200.0));
    let ccw = arc(c, east, north, true);
    assert_eq!(curve(&ccw, 100.0, TOL), Ok(arc(c, p(1200.0, -500.0), p(1000.0, -300.0), true)));
    assert_eq!(curve(&ccw, -100.0, TOL), Ok(arc(c, p(1400.0, -500.0), p(1000.0, -100.0), true)));
    let cw = arc(c, east, north, false);
    assert_eq!(curve(&cw, 100.0, TOL), Ok(arc(c, p(1400.0, -500.0), p(1000.0, -100.0), false)));
    assert_eq!(curve(&circle(c, 300.0), 100.0, TOL), Ok(circle(c, 200.0)));
    assert_eq!(curve(&circle(c, 300.0), -100.0, TOL), Ok(circle(c, 400.0)));
}

#[test]
fn a_distance_at_or_past_the_radius_collapses_on_the_inner_side_only() {
    let c = p(0.0, 0.0);
    let half = arc(c, p(300.0, 0.0), p(-300.0, 0.0), true);
    for round in [half, circle(c, 300.0)] {
        for d in [300.0 - TOL.mm(), 300.0, 301.0, 1.0e6] {
            assert_eq!(curve(&round, d, TOL), Err(Fault::Collapsed), "{round:?} at {d}");
            assert!(curve(&round, -d, TOL).is_ok(), "{round:?} at {}", -d);
        }
        assert!(curve(&round, 300.0 - 3.0 * TOL.mm(), TOL).is_ok());
    }
    assert_eq!(curve(&half.reversed(), -300.0, TOL), Err(Fault::Collapsed));
}

/// A short arc shrinks away before its radius does; a nearly whole one keeps its length while its ends meet.
#[test]
fn an_arc_with_no_length_left_collapses_and_one_whose_ends_meet_is_refused() {
    let c = p(0.0, 0.0);
    let short = arc(c, p(1000.0, 0.0), p(1000.0 * 0.999_999_5, 0.999_999_833), true);
    assert!(curve(&short, 900.0, TOL).is_ok());
    assert_eq!(curve(&short, 1000.0 - 50.0 * TOL.mm(), TOL), Err(Fault::Collapsed));
    let nearly_whole = short.reversed();
    let Curve::Arc(a) = nearly_whole else { panic!("an arc") };
    let nearly_whole = arc(c, a.start(), a.end(), true);
    assert!(nearly_whole.length() > 6000.0);
    let d = 1000.0 - 50.0 * TOL.mm();
    assert_eq!(curve(&nearly_whole, d, TOL), Err(Fault::Refused(Refusal::Degenerate)));
}

#[test]
fn an_offset_out_of_model_space_is_refused() {
    let edge = seg(p(EXTENT - 1.0, 0.0), p(EXTENT - 1.0, 10.0));
    assert!(curve(&edge, 10.0, TOL).is_ok());
    for (c, d) in [(edge, -10.0), (circle(p(0.0, 0.0), 1.0), -EXTENT), (edge, f64::NAN), (edge, f64::INFINITY)] {
        assert_eq!(curve(&c, d, TOL), Err(Fault::Refused(Refusal::OutOfSpace)), "{c:?} at {d}");
    }
}

const JOINS: [Join; 3] = [Join::Round, Join::Miter { limit: 4.0 }, Join::Bevel];

fn line(x: f64, y: f64) -> Span {
    Span::Line { to: p(x, y) }
}

fn turn(center: Point2, x: f64, y: f64, ccw: bool) -> Span {
    Span::Arc { center, to: p(x, y), ccw }
}

fn path(start: Point2, spans: &[Span]) -> Path {
    Path::new(start, spans, TOL).unwrap()
}

/// East, then north: a corner turning left at (100, 0).
fn corner() -> Path {
    path(p(0.0, 0.0), &[line(100.0, 0.0), line(100.0, 100.0)])
}

#[test]
fn a_corner_is_joined_round_mitred_or_bevelled_on_its_outer_side() {
    let start = p(0.0, -10.0);
    let round = path(start, &[line(100.0, -10.0), turn(p(100.0, 0.0), 110.0, 0.0, true), line(110.0, 100.0)]);
    let miter = path(start, &[line(110.0, -10.0), line(110.0, 100.0)]);
    let bevel = path(start, &[line(100.0, -10.0), line(110.0, 0.0), line(110.0, 100.0)]);
    // A right angle's miter point is √2 distances from the corner.
    for (join, want) in [
        (Join::Round, &round),
        (Join::Miter { limit: 4.0 }, &miter),
        (Join::Miter { limit: 1.415 }, &miter),
        (Join::Miter { limit: 1.414 }, &bevel),
        (Join::Miter { limit: f64::NAN }, &bevel),
        (Join::Bevel, &bevel),
    ] {
        assert_eq!(raw(&corner(), -10.0, join, TOL).as_ref(), Ok(want), "{join:?}");
    }
    assert_eq!(raw(&corner(), 0.0, Join::Round, TOL), Ok(corner()));
}

#[test]
fn on_a_corners_inner_side_every_join_is_a_segment_between_the_crossing_ends() {
    let want = path(p(0.0, 10.0), &[line(100.0, 10.0), line(90.0, 0.0), line(90.0, 100.0)]);
    for join in JOINS {
        assert_eq!(raw(&corner(), 10.0, join, TOL).as_ref(), Ok(&want), "{join:?}");
    }
}

/// O4: a corner of any sharpness has an offset on both sides, and turning straight back is a corner too.
#[test]
fn a_sharp_corner_never_fails() {
    let out = p(1000.0, 0.0);
    for back in [p(0.0, 1.0), p(0.0, 1.0e-3), p(0.0, -1.0e-3), p(0.0, 0.0), p(500.0, 0.0)] {
        let needle = path(p(0.0, 0.0), &[line(out.x, out.y), line(back.x, back.y)]);
        for join in JOINS {
            for d in [10.0, -10.0] {
                let got = raw(&needle, d, join, TOL).unwrap();
                assert!(got.start().distance(p(0.0, d)) < 1e-9);
                // No join passes the miter's limit.
                let far = got.curves().iter().map(|c| c.bbox().max.x).fold(0.0, f64::max);
                assert!(far <= out.x + 40.0, "{back:?} {join:?} {d}: reaches {far}");
            }
        }
    }
    let back = path(p(0.0, 0.0), &[line(1000.0, 0.0), line(500.0, 0.0)]);
    let cap = path(p(0.0, 10.0), &[line(1000.0, 10.0), turn(out, 1000.0, -10.0, false), line(500.0, -10.0)]);
    assert_eq!(raw(&back, 10.0, Join::Round, TOL), Ok(cap));
}

/// A line, a fillet of radius 50 turning left, and a line, tangent where they meet.
fn filleted() -> Path {
    path(p(0.0, 0.0), &[line(100.0, 0.0), turn(p(100.0, 50.0), 150.0, 50.0, true), line(150.0, 200.0)])
}

#[test]
fn tangent_spans_stay_tangent_and_share_one_point() {
    for join in JOINS {
        for (d, start, spans) in [
            (-10.0, p(0.0, -10.0), [line(100.0, -10.0), turn(p(100.0, 50.0), 160.0, 50.0, true), line(160.0, 200.0)]),
            (10.0, p(0.0, 10.0), [line(100.0, 10.0), turn(p(100.0, 50.0), 140.0, 50.0, true), line(140.0, 200.0)]),
        ] {
            assert_eq!(raw(&filleted(), d, join, TOL), Ok(path(start, &spans)), "{join:?} {d}");
        }
    }
}

#[test]
fn a_fillet_vanishes_at_its_radius_and_a_segment_stands_for_it_past_that() {
    for join in JOINS {
        let at = path(p(0.0, 50.0), &[line(100.0, 50.0), line(100.0, 200.0)]);
        assert_eq!(raw(&filleted(), 50.0, join, TOL), Ok(at), "{join:?}");
        let past = path(p(0.0, 60.0), &[line(100.0, 60.0), line(90.0, 50.0), line(90.0, 200.0)]);
        assert_eq!(raw(&filleted(), 60.0, join, TOL), Ok(past), "{join:?}");
    }
    let half = path(p(100.0, 0.0), &[turn(p(0.0, 0.0), -100.0, 0.0, true)]);
    assert_eq!(raw(&half, 100.0, Join::Round, TOL), Err(Fault::Collapsed));
}

#[test]
fn an_arcs_miter_runs_on_along_its_tangent() {
    // A quarter turn from east to north, then a segment west: the arc leaves north, so the corner is square.
    let hook = path(p(0.0, -100.0), &[turn(p(0.0, 0.0), 100.0, 0.0, true), line(0.0, 0.0)]);
    let got = raw(&hook, -10.0, Join::Miter { limit: 2.0 }, TOL).unwrap();
    let want = path(p(0.0, -110.0), &[turn(p(0.0, 0.0), 110.0, 0.0, true), line(110.0, 10.0), line(0.0, 10.0)]);
    assert_eq!(got, want);
}

#[test]
fn a_closed_path_is_joined_round_its_start() {
    let square = path(p(0.0, 0.0), &[line(100.0, 0.0), line(100.0, 100.0), line(0.0, 100.0), line(0.0, 0.0)]);
    let miter = raw(&square, -10.0, Join::Miter { limit: 4.0 }, TOL).unwrap();
    let big = path(p(-10.0, -10.0), &[line(110.0, -10.0), line(110.0, 110.0), line(-10.0, 110.0), line(-10.0, -10.0)]);
    assert_eq!(miter, big);
    let round = raw(&square, -10.0, Join::Round, TOL).unwrap();
    assert!(round.closed());
    assert_eq!(round.curves().len(), 8);
    assert_eq!(round.start(), p(0.0, -10.0));
    let inner = raw(&square, 10.0, Join::Round, TOL).unwrap();
    assert!(inner.closed());
    assert_eq!(inner.curves().len(), 8, "each inner corner has its segment");
    let circle = Path::from_circle(Circle::new(p(5.0, 5.0), 40.0, TOL).unwrap(), TOL).unwrap();
    let grown = raw(&circle, -10.0, Join::Round, TOL).unwrap();
    assert_eq!(grown.circle().map(|c| c.radius()), Some(50.0));
    assert_eq!(raw(&circle, 40.0, Join::Round, TOL), Err(Fault::Collapsed));
}

/// Paths of up to six segments and arcs, corners of every angle.
fn paths() -> impl Strategy<Value = Path> {
    let at = || (-1.0e3..1.0e3, -1.0e3..1.0e3).prop_map(|(x, y)| p(x, y));
    let span = (at(), prop::option::of((-2.0..2.0, any::<bool>())));
    (at(), prop::collection::vec(span, 1..6)).prop_filter_map("a path", |(start, spans)| {
        let mut from = start;
        let spans: Vec<_> = spans
            .into_iter()
            .map(|(to, bend)| {
                let (mid, across) = (from.midpoint(to), (to - from).perp());
                from = to;
                match bend {
                    // The centre on the chord's bisector is as far from both ends, to a rounding.
                    Some((off, ccw)) => Span::Arc { center: mid + across * off, to, ccw },
                    None => Span::Line { to },
                }
            })
            .collect();
        Path::new(start, &spans, TOL).ok()
    })
}

fn reversed(path: &Path) -> Path {
    let back: Vec<_> = path
        .curves()
        .iter()
        .rev()
        .map(|c| match c {
            Curve::Arc(a) => Span::Arc { center: a.center(), to: a.start(), ccw: !a.ccw() },
            _ => Span::Line { to: c.ends().unwrap().0 },
        })
        .collect();
    Path::new(path.end(), &back, TOL).unwrap()
}

fn curves() -> impl Strategy<Value = Curve> {
    let at = || (-1.0e5..1.0e5, -1.0e5..1.0e5).prop_map(|(x, y)| p(x, y));
    prop_oneof![
        (at(), at()).prop_filter_map("a segment", |(a, b)| Some(Seg::new(a, b, TOL).ok()?.into())),
        (at(), 1.0..1.0e4, 0..360i32, 1..359i32, any::<bool>()).prop_filter_map("an arc", |(c, r, from, turn, ccw)| {
            let (start, end) = (c + degree(from).vec() * r, c + degree(from + turn).vec() * r);
            Some(Arc::new(c, start, end, ccw, TOL).ok()?.into())
        }),
    ]
}

proptest! {
    #[test]
    fn run_backwards_on_the_other_side_it_is_the_same_curve_to_the_bit(c in curves(), d in -2.0e4..2.0e4) {
        let (there, back) = (curve(&c, d, TOL), curve(&c.reversed(), -d, TOL));
        // Equal `f64` fields are equal bits here: no coordinate is a NaN, and a zero's sign is compared below.
        prop_assert_eq!(there.map(|c| c.reversed()), back);
        if let (Ok(there), Ok(back)) = (there, back) {
            let (a, b) = back.ends().unwrap();
            let (c, d) = there.ends().unwrap();
            prop_assert_eq!([a, b].map(|p| (p.x.to_bits(), p.y.to_bits())), [d, c].map(|p| (p.x.to_bits(), p.y.to_bits())));
        }
    }

    #[test]
    fn it_lies_at_the_distance_and_runs_the_same_way(c in curves(), d in -900.0..900.0, t in 0.0..1.0) {
        let Ok(moved) = curve(&c, d, TOL) else { return Ok(()) };
        let (from, to) = (c.at(t), moved.at(t));
        prop_assert!((from.distance(to) - d.abs()).abs() < 1e-9, "{} for {}", from.distance(to), d);
        prop_assert!((to - from).dot(c.tangent(t).perp().vec()) * d >= 0.0, "on the left for a positive distance");
        prop_assert!(moved.tangent(t).dot(c.tangent(t)) > 1.0 - 1e-12);
    }

    #[test]
    fn a_path_run_backwards_on_the_other_side_has_the_same_raw_offset_to_the_bit(
        path in paths(), d in -300.0..300.0, join in prop::sample::select(JOINS.to_vec()),
    ) {
        let (there, back) = (raw(&path, d, join, TOL), raw(&reversed(&path), -d, join, TOL));
        prop_assert_eq!(there.map(|path| reversed(&path)), back);
    }

    #[test]
    fn no_point_of_a_raw_offset_is_farther_from_the_path_than_its_join_allows(
        path in paths(), d in -300.0..300.0, join in prop::sample::select(JOINS.to_vec()), t in 0.0..1.0,
    ) {
        let got = raw(&path, d, join, TOL).unwrap();
        let reach = if let Join::Miter { limit } = join { limit } else { 1.0 };
        for c in got.curves() {
            let q = c.at(t);
            let near = path.curves().iter().filter_map(|c| c.nearest(q)).map(|(_, n)| n.distance(q)).fold(f64::MAX, f64::min);
            prop_assert!(near <= d.abs() * reach + 1e-6, "{} from the path for {}", near, d);
        }
    }
}
