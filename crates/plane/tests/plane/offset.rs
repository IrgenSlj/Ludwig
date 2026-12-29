//! Offsets of one span: closed forms, the side by the sense of travel, the same bits run backwards, and a collapse on
//! an arc's inner side only. Then the raw offset of a path: each join by its closed form, on both sides of a corner.

use crate::common::{circle, p, seg};
use ludwig_math::angle::degree;
use ludwig_math::area;
use ludwig_math::sorted::sort_by;
use ludwig_math::tol::{EXTENT, Tol};
use ludwig_math::vec::Point2;
use ludwig_plane::curve::{Arc, Circle, Curve, Refusal, Seg};
use ludwig_plane::offset::{self, Fault, Join, curve, raw};
use ludwig_plane::path::{Path, Span};
use proptest::prelude::*;
use proptest::strategy::ValueTree;
use proptest::test_runner::TestRunner;
use serde_json::Value;

const TOL: Tol = Tol::RESOLUTION;

fn arc(center: Point2, start: Point2, end: Point2, ccw: bool) -> Curve {
    Arc::new(center, start, end, ccw, TOL).unwrap().into()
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

/// On the inner side every join is the same: the neighbours are cut where they cross, or the path goes through the
/// corner when that would take more than a quarter of one.
#[test]
fn on_a_corners_inner_side_neighbours_are_cut_or_go_through_the_corner() {
    for join in JOINS {
        let cut = path(p(0.0, 25.0), &[line(75.0, 25.0), line(75.0, 100.0)]);
        assert_eq!(raw(&corner(), 25.0, join, TOL), Ok(cut), "{join:?}");
        let through = path(p(0.0, 30.0), &[line(100.0, 30.0), line(100.0, 0.0), line(70.0, 0.0), line(70.0, 100.0)]);
        assert_eq!(raw(&corner(), 30.0, join, TOL), Ok(through), "{join:?}");
    }
}

/// A joint a little off tangent, as drawings have: a line, then an arc or a line. With the distance.
fn nearly_tangent() -> impl Strategy<Value = (Path, f64)> {
    let off = (-9.0..-1.0f64, any::<bool>()).prop_map(|(e, up)| 10f64.powf(e) * if up { 1.0 } else { -1.0 });
    (off, 1.0..200.0f64, any::<bool>(), -90.0..90.0f64).prop_filter_map("a path", |(off, r, arc, d)| {
        let c = p(100.0 - r * off.sin(), r * off.cos());
        let (x, mut spans) = (if arc { c.x + r } else { 300.0 }, vec![line(100.0, 0.0)]);
        spans.push(if arc { turn(c, x, c.y, true) } else { line(x, 200.0 * off.tan()) });
        spans.extend([line(x, 500.0), line(0.0, 500.0), line(0.0, 0.0)]);
        Path::new(p(0.0, 0.0), &spans, TOL).ok().map(|path| (path, d))
    })
}

/// The arrangement may refuse what it cannot tell apart, by name. The samples are the same on every run.
#[test]
fn paths_are_seldom_refused() {
    let mut runner = TestRunner::deterministic();
    let mut refused = |loops: BoxedStrategy<(Path, f64)>| {
        (0..500)
            .filter(|_| {
                let (path, d) = loops.new_tree(&mut runner).unwrap().current();
                matches!(offset::path(&path, d, Join::Round, TOL), Err(Fault::Arranged(_)))
            })
            .count()
    };
    assert_eq!(refused(nearly_tangent().boxed()), 0);
    assert_eq!(refused((prop_oneof![blobs(), rooflines()], -100.0..100.0).boxed()), 0);
    assert_eq!(refused((paths(), -300.0..300.0).boxed()), 0);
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
fn a_fillet_vanishes_at_its_radius_and_goes_through_its_centre_past_that() {
    for join in JOINS {
        let at = path(p(0.0, 50.0), &[line(100.0, 50.0), line(100.0, 200.0)]);
        assert_eq!(raw(&filleted(), 50.0, join, TOL), Ok(at), "{join:?}");
        let past = path(p(0.0, 60.0), &[line(100.0, 60.0), line(100.0, 50.0), line(90.0, 50.0), line(90.0, 200.0)]);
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
    let small = path(p(10.0, 10.0), &[line(90.0, 10.0), line(90.0, 90.0), line(10.0, 90.0), line(10.0, 10.0)]);
    assert_eq!(raw(&square, 10.0, Join::Round, TOL), Ok(small));
    let circle = Path::from_circle(Circle::new(p(5.0, 5.0), 40.0, TOL).unwrap(), TOL).unwrap();
    let grown = raw(&circle, -10.0, Join::Round, TOL).unwrap();
    assert_eq!(grown.circle().map(|c| c.radius()), Some(50.0));
    assert_eq!(raw(&circle, 40.0, Join::Round, TOL), Err(Fault::Collapsed));
}

fn polygon(points: &[(f64, f64)]) -> Path {
    let spans: Vec<_> = points[1..].iter().chain(&points[..1]).map(|&(x, y)| line(x, y)).collect();
    path(p(points[0].0, points[0].1), &spans)
}

/// The polygon and distance of the stalled Offset call from seed 292.
#[test]
fn a_many_sided_polygon_can_shrink_or_disappear() {
    use ludwig_plane::build::{PolygonRadius, regular_polygon};

    let centre = p(4000.0, 3600.0);
    let ring = regular_polygon(centre, p(5000.0, 4700.0), u16::MAX, PolygonRadius::Inscribed, TOL).unwrap();
    let join = Join::Miter { limit: 4.0 };
    assert_eq!(offset::path(&ring, 3000.0, join, TOL), Err(Fault::Collapsed));
    let inner = offset::path(&ring, 1400.0, join, TOL).unwrap();
    assert_eq!(inner.len(), 1);
    let inset = &inner[0];
    assert!(inset.closed());
    assert_eq!(inset.curves().len(), ring.curves().len());
    assert!((far(&ring, centre) - far(inset, centre) - 1400.0).abs() <= TOL.mm());
}

/// The points turned about the origin by an angle that no axis shares.
fn turned(points: &[(f64, f64)]) -> Vec<(f64, f64)> {
    points.iter().map(|&(x, y)| (0.8 * x - 0.6 * y, 0.6 * x + 0.8 * y)).collect()
}

fn outline(path: &Path) -> (Vec<Point2>, Vec<area::Span>) {
    let spans = path.curves().iter().map(|c| match c {
        Curve::Arc(a) => area::Span::Arc { center: a.center(), ccw: a.ccw() },
        _ => area::Span::Line,
    });
    (path.curves().iter().map(|c| c.ends().unwrap().0).collect(), spans.collect())
}

/// Signed areas, the greatest first.
fn areas(loops: &[Path]) -> Vec<f64> {
    let of = |path: &Path| {
        assert!(path.closed());
        let (points, spans) = outline(path);
        area::loop_area(&points, &spans, TOL).unwrap()
    };
    let mut areas: Vec<f64> = loops.iter().map(of).collect();
    sort_by(&mut areas, |a, b| b.total_cmp(a));
    areas
}

fn winds(path: &Path, at: Point2) -> i32 {
    let (points, spans) = outline(path);
    area::loop_winding(&points, &spans, at)
}

fn far(path: &Path, at: Point2) -> f64 {
    path.curves().iter().filter_map(|c| c.nearest(at)).map(|(_, n)| n.distance(at)).fold(f64::MAX, f64::min)
}

/// Every loop of `fixtures/plane/offset.json`, run either way, against its closed form and the oracle.
#[test]
fn closed_offsets_match_the_closed_forms_and_the_oracle() {
    let fixture: Value = serde_json::from_str(include_str!("../../../../fixtures/plane/offset.json")).unwrap();
    let within = fixture["area_absolute_tolerance_mm2"].as_f64().unwrap();
    for case in fixture["cases"].as_array().unwrap() {
        let id = case["id"].as_str().unwrap();
        let number = |v: &Value| v.as_f64().unwrap();
        let points: Vec<_> = case["loop"].as_array().unwrap().iter().map(|p| (number(&p[0]), number(&p[1]))).collect();
        let join = if case["join"] == "miter" { Join::Miter { limit: 4.0 } } else { Join::Round };
        let want = case["loops"].as_array().unwrap();
        // The outside is right of a counter-clockwise loop.
        let (ccw, d) = (polygon(&points), -number(&case["outward_mm"]));
        for (path, d, way) in [(reversed(&ccw), -d, -1.0), (ccw, d, 1.0)] {
            let got = offset::path(&path, d, join, TOL);
            if want.is_empty() {
                assert_eq!(got, Err(Fault::Collapsed), "{id}");
                continue;
            }
            let got = areas(&got.unwrap());
            assert_eq!(got.len(), want.len(), "{id}");
            for (area, want) in got.iter().map(|a| a * way).zip(want) {
                assert!((area - number(&want["area_mm2"])).abs() <= within, "{id}: {area}");
                assert!((area - number(&want["oracle_mm2"])).abs() <= within, "{id}: {area} against the oracle");
            }
        }
    }
}

#[test]
fn a_side_stays_one_span_and_a_circle_one_circle() {
    let rect = polygon(&[(0.0, 0.0), (100.0, 0.0), (100.0, 60.0), (0.0, 60.0)]);
    for join in JOINS {
        let inner = offset::path(&rect, 10.0, join, TOL).unwrap();
        assert_eq!(inner.iter().map(|l| l.curves().len()).collect::<Vec<_>>(), [4], "{join:?}");
    }
    let circle = Path::from_circle(Circle::new(p(5.0, 5.0), 40.0, TOL).unwrap(), TOL).unwrap();
    let inner = offset::path(&circle, 10.0, Join::Round, TOL).unwrap();
    assert_eq!(inner.iter().map(|l| l.circle().map(|c| c.radius())).collect::<Vec<_>>(), [Some(30.0)]);
    assert_eq!(offset::path(&circle, 40.0, Join::Round, TOL), Err(Fault::Collapsed));
}

/// O2 and O3: opposite sides that fall on each other cancel, on the axes and off them.
#[test]
fn a_width_of_twice_the_distance_leaves_nothing() {
    let rect = [(0.0, 0.0), (100.0, 0.0), (100.0, 60.0), (0.0, 60.0)];
    let neck = [
        (0.0, 0.0),
        (40.0, 0.0),
        (40.0, 15.0),
        (80.0, 15.0),
        (80.0, 0.0),
        (120.0, 0.0),
        (120.0, 40.0),
        (80.0, 40.0),
        (80.0, 25.0),
        (40.0, 25.0),
        (40.0, 40.0),
        (0.0, 40.0),
    ];
    for join in JOINS {
        for points in [rect.to_vec(), turned(&rect)] {
            for d in [30.0, 35.0, 60.0, 500.0] {
                assert_eq!(offset::path(&polygon(&points), d, join, TOL), Err(Fault::Collapsed), "{join:?} {d}");
            }
        }
        for points in [neck.to_vec(), turned(&neck)] {
            // The neck is 10 mm wide.
            assert_eq!(offset::path(&polygon(&points), 5.0, join, TOL).unwrap().len(), 2, "{join:?}");
        }
    }
}

/// The bevels at the two corners of a 1 mm step lie on one line and overlap.
#[test]
fn bevels_that_overlap_make_one_span_either_way() {
    let step = polygon(&[(0.0, 0.0), (2.0, 0.0), (2.0, 9.0), (1.0, 9.0), (1.0, 10.0), (0.0, 10.0)]);
    for (path, d) in [(reversed(&step), 4.0), (step, -4.0)] {
        let got = offset::path(&path, d, Join::Bevel, TOL).unwrap();
        assert_eq!(got.iter().map(|l| l.curves().len()).collect::<Vec<_>>(), [8]);
    }
}

#[test]
fn an_offset_outwards_that_closes_round_a_pocket_has_the_pocket_too() {
    // A square ring, open 10 mm wide on its left side.
    let ring = [
        (0.0, 0.0),
        (100.0, 0.0),
        (100.0, 100.0),
        (0.0, 100.0),
        (0.0, 55.0),
        (20.0, 55.0),
        (20.0, 80.0),
        (80.0, 80.0),
        (80.0, 20.0),
        (20.0, 20.0),
        (20.0, 45.0),
        (0.0, 45.0),
    ];
    let got = areas(&offset::path(&polygon(&ring), -6.0, Join::Miter { limit: 2.0 }, TOL).unwrap());
    assert_eq!(got.len(), 2);
    assert!((got[0] - 112.0 * 112.0).abs() < 1e-6 && (got[1] + 48.0 * 48.0).abs() < 1e-6, "{got:?}");
}

/// A crescent between two circles that touch at (100, 0): its tip is a cusp, which only the bends tell the side of.
#[test]
fn a_cusp_is_capped_on_its_outer_side() {
    let crescent = path(
        p(100.0, 0.0),
        &[turn(p(0.0, 0.0), -100.0, 0.0, true), line(-60.0, 0.0), turn(p(20.0, 0.0), 100.0, 0.0, false)],
    );
    let got = offset::path(&crescent, -10.0, Join::Round, TOL).unwrap();
    assert_eq!(got.len(), 1);
    assert_eq!(winds(&got[0], p(105.0, 0.0)), 1);
    assert_eq!(winds(&got[0], p(111.0, 0.0)), 0);
}

#[test]
fn a_closed_path_that_meets_itself_is_refused_by_name() {
    let bow = [(0.0, 0.0), (100.0, 100.0), (100.0, 0.0), (0.0, 100.0)];
    let touching = [(0.0, 0.0), (100.0, 0.0), (100.0, 100.0), (50.0, 0.0), (0.0, 100.0)];
    let spur = [(0.0, 0.0), (100.0, 0.0), (100.0, 100.0), (150.0, 150.0), (100.0, 100.0), (0.0, 100.0)];
    for (points, at) in [(&bow[..], Some(p(50.0, 50.0))), (&touching, Some(p(50.0, 0.0))), (&spur, None)] {
        for d in [5.0, -5.0] {
            let got = offset::path(&polygon(points), d, Join::Round, TOL);
            let Err(Fault::MeetsItself { at: got }) = got else { panic!("{got:?}") };
            assert!(at.is_none_or(|at| got.distance(at) < 1e-9), "{got:?}");
        }
    }
}

/// Going down one side, along the bottom and up the other: the left side is the inside.
#[test]
fn an_open_paths_offset_ends_where_the_path_comes_nearer() {
    // Upright sides 30 mm apart: nothing inside is 20 mm from both.
    let narrow = path(p(0.0, 100.0), &[line(0.0, 0.0), line(30.0, 0.0), line(30.0, 100.0)]);
    assert_eq!(offset::path(&narrow, 20.0, Join::Round, TOL), Err(Fault::Collapsed));
    assert_eq!(offset::path(&narrow, 40.0, Join::Round, TOL), Err(Fault::Collapsed));
    assert_eq!(
        offset::path(&narrow, -20.0, Join::Round, TOL),
        Ok(vec![raw(&narrow, -20.0, Join::Round, TOL).unwrap()])
    );
    // A funnel, 3-4-5 sides over a 10 mm bottom: 20 mm from both sides the offsets meet on its axis.
    let funnel = path(p(-75.0, 100.0), &[line(0.0, 0.0), line(10.0, 0.0), line(85.0, 100.0)]);
    for join in JOINS {
        let got = offset::path(&funnel, 20.0, join, TOL).unwrap();
        assert_eq!(got.len(), 1);
        let ends: Vec<_> = got[0].curves().iter().map(|c| c.ends().unwrap().1).collect();
        assert_eq!(ends.len(), 2, "{join:?}");
        // 4 + 0.6 y = 20 on the axis.
        assert!(ends[0].distance(p(5.0, 80.0 / 3.0)) < 1e-9, "{ends:?}");
        assert!(got[0].start().distance(p(-75.0 + 16.0, 112.0)) < 1e-9, "{:?}", got[0].start());
    }
}

#[test]
fn a_points_side_is_read_at_the_paths_nearest_point() {
    let bend = corner();
    for (at, side) in [
        (p(50.0, 1.0), 1.0),
        (p(50.0, -1.0), -1.0),
        // Past the corner on its outer side, past both ends, and on the path.
        (p(101.0, -1.0), -1.0),
        (p(130.0, -1.0), -1.0),
        (p(-10.0, 1.0), 1.0),
        (p(-10.0, -1.0), -1.0),
        (p(99.0, 200.0), 1.0),
        (p(50.0, 0.0), 0.0),
    ] {
        assert_eq!(offset::side(&bend, at), side, "{at:?}");
        assert_eq!(offset::side(&reversed(&bend), at), -side, "{at:?} backwards");
    }
    let circle = Path::from_circle(Circle::new(p(5.0, 5.0), 40.0, TOL).unwrap(), TOL).unwrap();
    for (at, side) in [(p(44.9, 5.0), 1.0), (p(45.1, 5.0), -1.0), (p(5.0, -34.0), 1.0), (p(5.0, 46.0), -1.0)] {
        assert_eq!(offset::side(&circle, at), side, "{at:?}");
    }
}

#[test]
fn a_circle_and_every_refusal_cross_the_bytes() {
    let ask = |path: &Path, d| offset::answer(&offset::serve(&offset::ask(path, d, JOINS[1], TOL)).unwrap(), TOL);
    let circle = Path::from_circle(Circle::new(p(5.0, 5.0), 40.0, TOL).unwrap(), TOL).unwrap();
    assert_eq!(ask(&circle, 10.0).unwrap().unwrap()[0].circle().unwrap().radius(), 30.0);
    assert_eq!(ask(&circle, 50.0), Some(Err(Fault::Collapsed)));
    assert_eq!(ask(&corner(), 1e300), Some(Err(Fault::Refused(Refusal::OutOfSpace))));
    let bow = polygon(&[(0.0, 0.0), (100.0, 100.0), (100.0, 0.0), (0.0, 100.0)]);
    assert_eq!(ask(&bow, 5.0), Some(offset::path(&bow, 5.0, JOINS[1], TOL)));
    // Two sides a tolerance and a half apart.
    let slit = path(p(0.0, 0.0), &[line(100.0, 0.0), line(100.0, 1.5e-6), line(0.0, 1.5e-6), line(0.0, 0.0)]);
    let refused = offset::path(&slit, 5.0, JOINS[1], TOL);
    assert_eq!(ask(&slit, 5.0), Some(refused));
    let other = [2, 0, 0];
    assert_eq!(offset::serve(&other), None, "a region question");
    assert_eq!(offset::answer(&[], TOL), None);
}

/// Closed paths that do not meet themselves: corners at rising angles round a centre, sides straight or bent.
fn blobs() -> impl Strategy<Value = Path> {
    let corner = (0.15..1.0f64, 100.0..1.0e3f64, prop::option::of((0.6..3.0f64, any::<bool>(), any::<bool>())));
    prop::collection::vec(corner, 3..10).prop_filter_map("a simple loop", |corners| {
        let whole: f64 = corners.iter().map(|c| c.0).sum();
        let mut angle = 0.0f64;
        let points: Vec<_> = corners
            .iter()
            .map(|&(step, r, _)| {
                angle += step / whole * std::f64::consts::TAU;
                p(r * angle.cos(), r * angle.sin())
            })
            .collect();
        let spans: Vec<_> = corners
            .iter()
            .enumerate()
            .map(|(i, &(_, _, bend))| {
                let (from, to) = (points[i], points[(i + 1) % points.len()]);
                match bend {
                    Some((off, side, ccw)) => {
                        let off = if side { off } else { -off };
                        Span::Arc { center: from.midpoint(to) + (to - from).perp() * off, to, ccw }
                    }
                    None => Span::Line { to },
                }
            })
            .collect();
        let path = Path::new(points[0], &spans, TOL).ok()?;
        // Refused in any words, it is not known to be simple.
        offset::path(&path, 0.0, Join::Round, TOL).is_ok().then_some(path)
    })
}

/// The arc starts back along the side before it, then goes right round and across two others. A random loop on CI, 2026-12-24.
#[test]
fn a_loop_that_runs_back_along_its_side_is_refused_and_not_taken_for_a_simple_one() {
    let spans = [
        Span::Line { to: p(34.77, 93.76) },
        Span::Line { to: p(-57.16, -82.05) },
        Span::Line { to: p(-51.004796471273444, -256.6378731624566) },
        Span::Line { to: p(209.14560475292495, -294.0753894235836) },
        Span::Arc { center: p(293.62369749623974, 293.1361281385716), to: p(809.3999327874019, 0.0), ccw: false },
        Span::Line { to: p(929.5882639422649, 291.56904320518305) },
    ];
    let path = Path::new(p(929.5882639422649, 291.56904320518305), &spans, TOL).unwrap();
    for d in [0.0, 1.0, -1.0] {
        let got = offset::path(&path, d, Join::Round, TOL);
        assert!(matches!(got, Err(Fault::Arranged(_) | Fault::MeetsItself { .. })), "{d}: {got:?}");
    }
}

/// Roofline loops on whole millimetres: steps, slots and equal widths, where offsets fall on each other.
fn rooflines() -> impl Strategy<Value = Path> {
    prop::collection::vec((1..5i32, 1..12i32), 1..9).prop_filter_map("a simple loop", |bars| {
        let mut points = vec![(0.0, 0.0)];
        let whole: i32 = bars.iter().map(|b| b.0).sum();
        points.push((f64::from(whole), 0.0));
        let mut x = whole;
        for &(width, height) in bars.iter().rev() {
            points.push((f64::from(x), f64::from(height)));
            x -= width;
            points.push((f64::from(x), f64::from(height)));
        }
        points.dedup();
        Some(polygon(&points))
    })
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
            let near = far(&path, c.at(t));
            prop_assert!(near <= d.abs() * reach + 1e-6, "{} from the path for {}", near, d);
        }
    }

    /// The whole contract without a winding: a point lies in the offset where the path has it inside and farther off
    /// than the distance, or outside and nearer.
    #[test]
    fn a_closed_offset_holds_exactly_the_points_at_the_distance(
        path in prop_oneof![blobs(), rooflines(), nearly_tangent().prop_map(|(path, _)| path)], share in -0.6..0.6, half in 1..12i32, grid in any::<bool>(),
        at in prop::collection::vec((0.0..1.0, 0.0..1.0), 40),
    ) {
        let (min, max) = path.curves().iter().map(Curve::bbox).fold((p(1e9, 1e9), p(-1e9, -1e9)), |(a, b), c| {
            (p(a.x.min(c.min.x), a.y.min(c.min.y)), p(b.x.max(c.max.x), b.y.max(c.max.y)))
        });
        let size = (max.x - min.x).min(max.y - min.y);
        // Half millimetres land on the roofline's own grid.
        let d = if grid { f64::from(half) * 0.5f64.copysign(share) } else { share * size };
        prop_assume!(d.abs() > 1e-3);
        let loops = match offset::path(&path, d, Join::Round, TOL) {
            Ok(loops) => loops,
            Err(Fault::Collapsed) => Vec::new(),
            // Counted by `paths_are_seldom_refused`.
            Err(Fault::Arranged(_)) => return Err(TestCaseError::reject("refused by name")),
            Err(why) => return Err(TestCaseError::fail(format!("{why:?}"))),
        };
        let reach = d.abs() * 1.2;
        for (x, y) in at {
            let q = p(min.x - reach + x * (max.x - min.x + 2.0 * reach), min.y - reach + y * (max.y - min.y + 2.0 * reach));
            let near = far(&path, q);
            if (near - d.abs()).abs() < 1e-4 || near < 1e-4 {
                continue;
            }
            let way: i32 = winds(&path, q);
            let sense = area::loop_area(&outline(&path).0, &outline(&path).1, TOL).unwrap().signum();
            let inner = d * sense > 0.0;
            let want = if inner { way != 0 && near > d.abs() } else { way != 0 || near < d.abs() };
            let got: i32 = loops.iter().map(|l| winds(l, q)).sum();
            prop_assert_eq!(got, if want { sense as i32 } else { 0 }, "{:?}, {} from the path, d {}", q, near, d);
        }
    }

    #[test]
    fn a_loop_run_backwards_on_the_other_side_has_the_same_offset_to_the_bit(
        path in prop_oneof![blobs(), rooflines()], d in -8.0..8.0, join in prop::sample::select(JOINS.to_vec()),
    ) {
        // The same loops, whichever span each starts on.
        let ends = |loops: Vec<Path>| {
            let mut ends: Vec<Vec<_>> = loops
                .iter()
                .map(|l| {
                    let mut at: Vec<_> = outline(l).0.iter().map(|p| (p.x.to_bits(), p.y.to_bits())).collect();
                    sort_by(&mut at, Ord::cmp);
                    at
                })
                .collect();
            sort_by(&mut ends, Ord::cmp);
            ends
        };
        let (there, back) = (offset::path(&path, d, join, TOL), offset::path(&reversed(&path), -d, join, TOL));
        prop_assert_eq!(there.map(ends), back.map(ends));
    }

    /// The parts of an open path's offset are the points of its raw offset that no part of the path comes nearer to:
    /// those and all of those.
    #[test]
    fn an_open_offset_is_all_of_the_raw_one_that_is_far_enough(
        path in paths(), d in -300.0..300.0f64, at in prop::collection::vec((any::<prop::sample::Index>(), 0.0..1.0), 20),
    ) {
        prop_assume!(!path.closed() && d.abs() > 1e-3);
        let parts = match offset::path(&path, d, Join::Round, TOL) {
            Ok(parts) => parts,
            Err(Fault::Collapsed) => Vec::new(),
            Err(Fault::Arranged(_)) => return Err(TestCaseError::reject("refused by name")),
            Err(why) => return Err(TestCaseError::fail(format!("{why:?}"))),
        };
        let raw = raw(&path, d, Join::Round, TOL);
        let raw = raw.iter();
        let any = |paths: &[&Path], q| paths.iter().map(|path| far(path, q)).fold(f64::MAX, f64::min);
        let (raw, parts): (Vec<_>, Vec<_>) = (raw.collect(), parts.iter().collect());
        for (i, t) in &at {
            for part in &parts {
                let q = part.curves()[i.index(part.curves().len())].at(*t);
                prop_assert!(far(&path, q) >= d.abs() - 1e-6, "{:?} is {} from the path, d {}", q, far(&path, q), d);
                // Two pieces between the same two points are one where they lie within twice the tolerance.
                prop_assert!(any(&raw, q) <= 2e-6, "{:?} is not on the raw offset, d {}", q, d);
            }
            for raw in &raw {
                let q = raw.curves()[i.index(raw.curves().len())].at(*t);
                if far(&path, q) >= d.abs() - 1e-10 {
                    prop_assert!(any(&parts, q) <= 1e-3, "{:?} is left out, d {}", q, d);
                }
            }
        }
    }

    #[test]
    fn an_open_path_run_backwards_on_the_other_side_has_the_same_parts_to_the_bit(
        path in paths(), d in -300.0..300.0, join in prop::sample::select(JOINS.to_vec()),
    ) {
        prop_assume!(!path.closed());
        let (there, back) = (offset::path(&path, d, join, TOL), offset::path(&reversed(&path), -d, join, TOL));
        // One part can span another, so which starts first depends on the way.
        let sorted = |mut parts: Vec<Path>| {
            sort_by(&mut parts, |a, b| a.start().x.total_cmp(&b.start().x).then(a.start().y.total_cmp(&b.start().y)));
            parts
        };
        let there = there.map(|parts| sorted(parts.iter().map(reversed).collect()));
        prop_assert_eq!(there, back.map(sorted));
    }

    #[test]
    fn a_closed_paths_sides_are_its_inside_and_outside(path in blobs(), x in -1.2e3..1.2e3, y in -1.2e3..1.2e3) {
        let q = p(x, y);
        prop_assume!(far(&path, q) > 1e-3);
        // Counter-clockwise, or not: by a point past the path's right edge, always on its outer side.
        let right = path.curves().iter().map(|c| c.bbox().max.x).fold(f64::MIN, f64::max);
        let outer = offset::side(&path, p(right + 1e3, 0.0));
        prop_assert_eq!(offset::side(&path, q), if winds(&path, q) == 0 { outer } else { -outer });
    }

    /// The page's drafting module asks its analysis module, in bytes: the native offset to the bit.
    #[test]
    fn an_offset_crosses_the_bytes_to_the_bit(
        path in prop_oneof![paths(), blobs()], d in -300.0..300.0, join in prop::sample::select(JOINS.to_vec()),
    ) {
        let question = offset::ask(&path, d, join, TOL);
        let got = offset::answer(&offset::serve(&question).unwrap(), TOL);
        prop_assert_eq!(got, Some(offset::path(&path, d, join, TOL)));
        prop_assert_eq!(offset::serve(&question[..question.len() - 1]), Some(Vec::new()));
    }
}

#[test]
fn an_offset_through_a_point_comes_through_it_at_a_side_a_corner_and_past_an_end() {
    let path = Path::new(
        p(0.0, 0.0),
        &[
            Span::Line { to: p(1000.0, 0.0) },
            Span::Line { to: p(1300.0, 800.0) },
            Span::Arc { center: p(1300.0, 1300.0), to: p(1300.0, 1800.0), ccw: false },
        ],
        TOL,
    )
    .unwrap();
    let joins = [Join::Miter { limit: 4.0 }, Join::Round, Join::Bevel];
    let mut tried = 0;
    for join in joins {
        for (x, y) in (-1..9).flat_map(|i| (-2..11).map(move |j| (f64::from(i) * 170.0, f64::from(j) * 190.0 + 7.0))) {
            let at = p(x, y);
            let by = offset::side(&path, at) * offset::through(&path, at, join);
            // Far off on the inner side of a corner nothing of that part is left.
            let Ok(made) = offset::path(&path, by, join, TOL) else { continue };
            let far = |c: &Curve| c.nearest(at).map_or(f64::MAX, |(_, q)| q.distance(at));
            let near = made.iter().flat_map(|m| m.curves()).map(far).fold(f64::MAX, f64::min);
            let ends = [path.start(), path.end()].map(|e| e.distance(at)).into_iter().fold(f64::MAX, f64::min);
            let end = ends <= path.curves().iter().map(far).fold(f64::MAX, f64::min) + 1e-9;
            assert!(near < 1e-6 || end, "{at:?} {join:?}: {near} off at {by}");
            tried += usize::from(near < 1e-6);
        }
    }
    assert!(tried > 200, "{tried}");
}

#[test]
fn past_an_open_end_it_is_as_far_as_the_line_of_that_end() {
    let path = Path::new(p(0.0, 0.0), &[Span::Line { to: p(1000.0, 0.0) }], TOL).unwrap();
    for x in [-400.0, 500.0, 1700.0] {
        assert_eq!(offset::through(&path, p(x, 250.0), Join::Round), 250.0);
    }
    assert_eq!(offset::through(&path, p(500.0, 0.0), Join::Round), 0.0);
}
