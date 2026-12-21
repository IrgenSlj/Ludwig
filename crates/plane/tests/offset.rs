//! Offsets of one span: closed forms, the side by the sense of travel, the same bits run backwards, and a collapse on
//! an arc's inner side only.

use ludwig_math::angle::degree;
use ludwig_math::tol::{EXTENT, Tol};
use ludwig_math::vec::Point2;
use ludwig_plane::curve::{Arc, Circle, Curve, Refusal, Seg};
use ludwig_plane::offset::{Fault, curve};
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
}
