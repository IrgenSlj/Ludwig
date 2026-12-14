//! Curve against curve: each case of `fixtures/plane/hit.json` against its closed form and the oracle's answer, then
//! properties on random input.

use ludwig_math::tol::Tol;
use ludwig_math::vec::{Point2, Vec2};
use ludwig_plane::curve::{Arc, Circle, Curve, Seg};
use ludwig_plane::hit::{Hit, hits};
use proptest::prelude::*;
use serde_json::Value;
use std::f64::consts::{PI, TAU};

mod common;
use common::any_curve;

const FIXTURE: &str = include_str!("../../../fixtures/plane/hit.json");

fn pt(v: &Value) -> Point2 {
    Point2::new(v[0].as_f64().unwrap(), v[1].as_f64().unwrap())
}

fn curve(v: &Value, tol: Tol) -> Curve {
    if let Some(s) = v.get("seg") {
        return Seg::new(pt(&s[0]), pt(&s[1]), tol).unwrap().into();
    }
    if let Some(a) = v.get("arc") {
        let ccw = a["ccw"].as_bool().unwrap();
        return Arc::new(pt(&a["center"]), pt(&a["start"]), pt(&a["end"]), ccw, tol).unwrap().into();
    }
    let c = &v["circle"];
    Circle::new(pt(&c["center"]), c["radius"].as_f64().unwrap(), tol).unwrap().into()
}

/// Closed forms agree to rounding: a few units in the last place of the coordinates.
fn same(p: Point2, q: Point2) -> bool {
    p.distance(q) <= 1e-9 * (1.0 + p.x.abs().max(p.y.abs()))
}

fn ends(c: &Curve) -> Vec<Point2> {
    c.ends().map_or(Vec::new(), |(s, e)| vec![s, e])
}

/// Distance from a point to a chain of points joined by straight pieces.
fn to_chain(p: Point2, chain: &[Point2]) -> f64 {
    chain
        .windows(2)
        .map(|w| match Seg::new(w[0], w[1], Tol::RESOLUTION) {
            Ok(s) => s.nearest(p).map_or(f64::INFINITY, |(_, q)| q.distance(p)),
            Err(_) => w[0].distance(p),
        })
        .fold(chain[0].distance(p), f64::min)
}

/// The oracle's segments joined where they share an end (it splits a circle's overlap at its own seam, and a touch
/// into two zones that meet at the touch point).
fn chains(segments: &[Value], tol: Tol) -> Vec<Vec<Point2>> {
    let mut out: Vec<Vec<Point2>> = segments.iter().map(|s| vec![pt(&s[0]), pt(&s[1])]).collect();
    let mut joined = true;
    while joined {
        joined = false;
        'scan: for i in 0..out.len() {
            for j in 0..out.len() {
                if i != j && out[i].last().unwrap().distance(out[j][0]) <= tol.mm() {
                    let tail = out.remove(j);
                    let i = if j < i { i - 1 } else { i };
                    out[i].extend_from_slice(&tail[1..]);
                    joined = true;
                    break 'scan;
                }
            }
        }
    }
    out
}

fn check_case(case: &Value) {
    let name = case["name"].as_str().unwrap();
    let tol = Tol::new(case["tol"].as_f64().unwrap()).unwrap();
    let (a, b) = (curve(&case["a"], tol), curve(&case["b"], tol));
    let got = hits(&a, &b, tol);
    let expect = case["expect"].as_array().unwrap();
    assert_eq!(got.len(), expect.len(), "{name}: {got:?}");
    let shared: Vec<Point2> = ends(&a).into_iter().chain(ends(&b)).collect();
    let mut points = Vec::new();
    let mut spans = Vec::new();
    for (h, e) in got.iter().zip(expect) {
        let at: Vec<Point2> = match *h {
            Hit::Cross { at, t1, t2 } | Hit::Touch { at, t1, t2 } => {
                let kind = if matches!(h, Hit::Cross { .. }) { "cross" } else { "touch" };
                assert!(e.get(kind).is_some_and(|w| same(at, pt(w))), "{name}: {h:?} against {e}");
                assert!(a.at(t1).distance(at) <= tol.mm() && b.at(t2).distance(at) <= tol.mm(), "{name}: {h:?}");
                points.push(at);
                vec![at]
            }
            Hit::Overlap { at, t1, t2 } => {
                let o = e.get("overlap").unwrap_or_else(|| panic!("{name}: {h:?} against {e}"));
                assert!(same(at[0], pt(&o[0])) && same(at[1], pt(&o[1])), "{name}: {h:?} against {e}");
                for i in 0..2 {
                    assert!(a.at(t1[i]).distance(at[i]) <= tol.mm(), "{name}: t1 of {h:?}");
                    assert!(b.at(t2[i]).distance(at[i]) <= tol.mm(), "{name}: t2 of {h:?}");
                }
                assert!(t1[0] < t1[1], "{name}: t1 ascends");
                spans.push(at);
                at.to_vec()
            }
        };
        // A hit within the tolerance of an end is that end, bit for bit.
        for p in at {
            if let Some(end) = shared.iter().find(|e| e.distance(p) <= tol.mm()) {
                assert!(shared.contains(&p), "{name}: {p:?} is near {end:?} but not on it");
            }
        }
    }
    let oracle = &case["oracle"];
    if oracle.get("error").is_some() {
        // The oracle throws on co-circular arcs that meet end to end; the closed form above holds the answer.
        assert_eq!(name, "arcs of one circle end to end");
        return;
    }
    let near = |p: Point2, q: Point2| p.distance(q) <= tol.mm();
    let opoints: Vec<Point2> = oracle["points"].as_array().unwrap().iter().map(pt).collect();
    let ochains = chains(oracle["segments"].as_array().unwrap(), tol);
    let is_span = |c: &[Point2], s: &[Point2; 2]| {
        let (f, l) = (c[0], *c.last().unwrap());
        (near(f, s[0]) && near(l, s[1])) || (near(f, s[1]) && near(l, s[0]))
    };
    // Each oracle answer is one of ours: a point is a crossing or touch; a chain is an overlap, or else a zone that
    // holds a crossing or touch.
    for &o in &opoints {
        assert!(points.iter().any(|&p| near(p, o)), "{name}: oracle point {o:?} not in {got:?}");
    }
    for c in &ochains {
        let ok = spans.iter().any(|s| is_span(c, s)) || points.iter().any(|&p| to_chain(p, c) <= tol.mm());
        assert!(ok, "{name}: oracle segment {c:?} not in {got:?}");
    }
    // And each of ours is in the oracle's answer.
    for &p in &points {
        let ok = opoints.iter().any(|&o| near(p, o)) || ochains.iter().any(|c| to_chain(p, c) <= tol.mm());
        assert!(ok, "{name}: {p:?} not in the oracle's answer");
    }
    for s in &spans {
        assert!(ochains.iter().any(|c| is_span(c, s)), "{name}: overlap {s:?} not in the oracle's answer");
    }
}

#[test]
fn fixture_cases() {
    let doc: Value = serde_json::from_str(FIXTURE).unwrap();
    assert_eq!(doc["format"], "ludwig.fixture.plane-hit/1");
    let cases = doc["cases"].as_array().unwrap();
    assert!(cases.len() >= 30);
    for case in cases {
        check_case(case);
    }
}

#[test]
fn shared_ends_come_back_exactly() {
    let tol = Tol::RESOLUTION;
    let a =
        Curve::from(Arc::new(Point2::new(0.1, 0.2), Point2::new(5.1, 0.2), Point2::new(0.1, 5.2), true, tol).unwrap());
    let b = Curve::from(Seg::new(Point2::new(0.1, 5.2), Point2::new(-3.3, 17.9), tol).unwrap());
    assert_eq!(hits(&a, &b, tol), vec![Hit::Cross { at: Point2::new(0.1, 5.2), t1: 1.0, t2: 0.0 }]);
    assert_eq!(hits(&b, &a, tol), vec![Hit::Cross { at: Point2::new(0.1, 5.2), t1: 0.0, t2: 1.0 }]);
}

proptest! {
    /// Every hit lies on both curves within the tolerance, and swapping the curves finds the same points.
    #[test]
    fn hits_lie_on_both_and_are_symmetric(a in any_curve(), b in any_curve()) {
        let tol = Tol::RESOLUTION;
        let slack = tol.mm() * (1.0 + 1e-6);
        let points = |hs: &[Hit]| -> Vec<Point2> {
            hs.iter().flat_map(|h| match *h {
                Hit::Cross { at, .. } | Hit::Touch { at, .. } => vec![at],
                Hit::Overlap { at, .. } => at.to_vec(),
            }).collect()
        };
        let (ab, ba) = (hits(&a, &b, tol), hits(&b, &a, tol));
        for p in points(&ab) {
            prop_assert!(a.point_on(p, Tol::new(slack).unwrap()).is_some());
            prop_assert!(b.point_on(p, Tol::new(slack).unwrap()).is_some());
        }
        prop_assert_eq!(ab.len(), ba.len());
        for p in points(&ab) {
            prop_assert!(points(&ba).iter().any(|q| q.distance(p) <= 2.0 * slack), "{:?} against {:?}", ab, ba);
        }
    }

    /// Two segments through one point at different angles cross there exactly once.
    #[test]
    fn crossing_segments_cross_once(
        x in -1e4..1e4f64, y in -1e4..1e4f64, u in 0.0..TAU, du in 0.01..(PI - 0.01),
        l in proptest::array::uniform4(1.0..5e3f64),
    ) {
        let c = Point2::new(x, y);
        let dir = |a: f64| Vec2::new(a.cos(), a.sin());
        let (d1, d2) = (dir(u), dir(u + du));
        let s = Curve::from(Seg::new(c - d1 * l[0], c + d1 * l[1], Tol::RESOLUTION).unwrap());
        let t = Curve::from(Seg::new(c - d2 * l[2], c + d2 * l[3], Tol::RESOLUTION).unwrap());
        let h = hits(&s, &t, Tol::RESOLUTION);
        prop_assert!(matches!(h[..], [Hit::Cross { at, .. }] if at.distance(c) <= 1e-6), "{:?}", h);
    }
}

#[test]
fn nearly_internally_tangent_circles_report_a_contact_on_both_curves() {
    let tol = Tol::RESOLUTION;
    // Near-coincident centres magnify the displacement of the chord midpoint.
    let small: Curve = Circle::new(Point2::ORIGIN, 1000.0, tol).unwrap().into();
    for (gap, expected) in [(-2e-6, 0), (-0.5e-6, 1), (0.0, 1), (0.5e-6, 1), (2e-6, 2)] {
        let large: Curve = Circle::new(Point2::new(0.01 + gap, 0.0), 1000.01, tol).unwrap().into();
        for (a, b) in [(&small, &large), (&large, &small)] {
            let got = hits(a, b, tol);
            assert_eq!(got.len(), expected, "gap {gap}: {got:?}");
            for hit in got {
                let (at, t1, t2) = match hit {
                    Hit::Touch { at, t1, t2 } if expected == 1 => (at, t1, t2),
                    Hit::Cross { at, t1, t2 } if expected == 2 => (at, t1, t2),
                    _ => panic!("gap {gap}: {hit:?}"),
                };
                assert!(at.distance(a.at(t1)) <= tol.mm());
                assert!(at.distance(b.at(t2)) <= tol.mm());
                if expected == 1 {
                    assert!(at.distance(Point2::new(-1000.0, 0.0)) <= tol.mm());
                }
            }
        }
    }
}
