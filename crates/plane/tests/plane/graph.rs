//! The arrangement (`docs/PLANE.md` M8): each case of `fixtures/plane/arrangement.json` against its counts and its
//! face areas from the closed forms and the oracle; the same graph to the bit for any order and direction of the
//! input; circles, nested pieces, dangling edges and the refusals.
#![allow(clippy::disallowed_methods)] // tests never reach the page modules: the standard sorts are fine here

use ludwig_math::tol::Tol;
use ludwig_math::vec::Point2;
use ludwig_plane::curve::{Arc, Circle, Curve, Seg};
use ludwig_plane::graph::{Graph, Refusal, arrange};
use serde_json::Value;
use std::f64::consts::PI;

const FIXTURE: &str = include_str!("../../../../fixtures/plane/arrangement.json");
/// Each case's graph as written on the native build; `LUDWIG_GOLDEN=write` rewrites it after a deliberate change.
const GOLDEN: &str = include_str!("../golden/arrangement.txt");
const T: Tol = Tol::RESOLUTION;

fn point(v: &Value) -> Point2 {
    Point2::new(v[0].as_f64().unwrap(), v[1].as_f64().unwrap())
}

fn curve(v: &Value) -> Curve {
    if let Some(l) = v.get("line") {
        return Seg::new(point(&l["from"]), point(&l["to"]), T).unwrap().into();
    }
    let a = &v["arc"];
    Arc::new(point(&a["center"]), point(&a["from"]), point(&a["to"]), a["ccw"].as_bool().unwrap(), T).unwrap().into()
}

fn cases() -> Vec<(String, Vec<Curve>, Value)> {
    let fixture: Value = serde_json::from_str(FIXTURE).unwrap();
    let cases = fixture["cases"].as_array().unwrap();
    cases
        .iter()
        .map(|c| {
            (
                c["id"].as_str().unwrap().to_owned(),
                c["curves"].as_array().unwrap().iter().map(curve).collect(),
                c.clone(),
            )
        })
        .collect()
}

fn seg(a: (f64, f64), b: (f64, f64)) -> Curve {
    Seg::new(Point2::new(a.0, a.1), Point2::new(b.0, b.1), T).unwrap().into()
}

/// `V − E + F = 1 + C`, counting components directly from the complete graph, wires included.
fn euler(g: &Graph) {
    let mut seen = vec![false; g.vertices.len()];
    let mut pieces = 0;
    for seed in 0..seen.len() {
        if seen[seed] {
            continue;
        }
        pieces += 1;
        let mut frontier = vec![seed];
        while let Some(v) = frontier.pop() {
            if std::mem::replace(&mut seen[v], true) {
                continue;
            }
            for e in &g.edges {
                if e.from == v {
                    frontier.push(e.to);
                } else if e.to == v {
                    frontier.push(e.from);
                }
            }
        }
    }
    assert_eq!(g.vertices.len() + g.faces.len(), g.edges.len() + pieces, "{g:?}");
}

#[test]
fn fixture_cases_have_their_counts_and_areas() {
    for (id, curves, case) in cases() {
        let g = arrange(&curves, T).unwrap_or_else(|e| panic!("{id}: {e:?}"));
        assert_eq!(g.vertices.len() as u64, case["vertices"].as_u64().unwrap(), "{id} vertices");
        assert_eq!(g.edges.len() as u64, case["edges"].as_u64().unwrap(), "{id} edges");
        for (h, e) in g.edges.iter().enumerate() {
            let (a, b) = g.curve(2 * h).ends().unwrap();
            assert!(a == g.vertices[e.from] && b == g.vertices[e.to], "{id} edge {h} ends off its vertices");
            assert_eq!(g.origin(2 * h + 1), e.to);
        }
        euler(&g);
        let mut got: Vec<(usize, f64)> = g.faces.iter().map(|f| (f.holes.len(), f.area)).collect();
        let mut want: Vec<(usize, f64, f64)> = case["bounded_faces"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| {
                (
                    f["holes"].as_u64().unwrap() as usize,
                    f["area_mm2"].as_f64().unwrap(),
                    f["oracle_mm2"].as_f64().unwrap(),
                )
            })
            .collect();
        got.sort_by(|a, b| a.1.total_cmp(&b.1));
        want.sort_by(|a, b| a.1.total_cmp(&b.1));
        assert_eq!(got.len(), want.len(), "{id} faces");
        for ((holes, area), (want_holes, closed, oracle)) in got.into_iter().zip(want) {
            assert_eq!(holes, want_holes, "{id} holes");
            assert!((area - closed).abs() <= 1e-6, "{id}: {area} against the closed form {closed}");
            assert!((area - oracle).abs() <= 1e-6, "{id}: {area} against the oracle {oracle}");
        }
    }
    // The overlapping arcs share one edge that names both.
    let (_, curves, _) = &cases()[1];
    assert!(arrange(curves, T).unwrap().edges.iter().any(|e| e.sources == [0, 1]));
}

/// The graph with each source named by its index in the unpermuted input.
fn named(g: &Graph, input: &[usize]) -> String {
    let mut g = g.clone();
    for e in &mut g.edges {
        e.sources = e.sources.iter().map(|&s| input[s]).collect();
        e.sources.sort_unstable();
    }
    format!("{g:?}")
}

#[test]
fn every_build_gives_the_same_bits() {
    let text: String =
        cases().iter().map(|(id, curves, _)| format!("{id}: {:?}\n", arrange(curves, T).unwrap())).collect();
    if std::env::var_os("LUDWIG_GOLDEN").is_some_and(|v| v == "write") {
        std::fs::write(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/arrangement.txt"), &text)
            .unwrap();
        return;
    }
    assert!(text == GOLDEN, "the arrangement drifted:\n got {text}\nwant {GOLDEN}");
}

#[test]
fn any_order_and_direction_gives_the_same_bits() {
    let mut seed: u64 = 0x2545_f491_4f6c_dd1d;
    let mut next = move |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % n as u64) as usize
    };
    for (id, curves, _) in cases() {
        let base = format!("{:?}", arrange(&curves, T).unwrap());
        for _ in 0..48 {
            let mut input: Vec<usize> = (0..curves.len()).collect();
            for k in (1..input.len()).rev() {
                input.swap(k, next(k + 1));
            }
            let shuffled: Vec<Curve> =
                input.iter().map(|&k| if next(2) == 0 { curves[k] } else { curves[k].reversed() }).collect();
            assert_eq!(named(&arrange(&shuffled, T).unwrap(), &input), base, "{id} as {input:?}");
        }
    }
}

#[test]
fn circles_split_in_halves_and_nest() {
    let c = Point2::new(5.0, 5.0);
    let lone: Curve = Circle::new(c, 2.0, T).unwrap().into();
    let g = arrange(&[lone], T).unwrap();
    assert_eq!((g.vertices.len(), g.edges.len(), g.faces.len()), (2, 2, 1));
    assert!((g.faces[0].area - 4.0 * PI).abs() < 1e-12);
    // A ring: the inner circle is a hole of the outer disc and a face of its own.
    let inner: Curve = Circle::new(c, 1.0, T).unwrap().into();
    let g = arrange(&[inner, lone], T).unwrap();
    euler(&g);
    let ring = g.faces.iter().find(|f| f.holes.len() == 1).unwrap();
    assert!((ring.area - 3.0 * PI).abs() < 1e-12, "{}", ring.area);
    assert_eq!(g.outside.len(), 1);
    // A chord through the disc: two faces that make it up; a tangent line only cuts the circle where it touches.
    let g = arrange(&[lone, seg((0.0, 5.0), (10.0, 5.0))], T).unwrap();
    assert_eq!((g.vertices.len(), g.edges.len(), g.faces.len()), (4, 5, 2));
    assert!((g.faces.iter().map(|f| f.area).sum::<f64>() - 4.0 * PI).abs() < 1e-12);
    let g = arrange(&[lone, seg((0.0, 3.0), (10.0, 3.0))], T).unwrap();
    assert_eq!((g.vertices.len(), g.edges.len(), g.faces.len()), (4, 4, 1));
    euler(&g);
}

#[test]
fn loose_and_dangling_edges_bound_nothing() {
    let square = [seg((0.0, 0.0), (10.0, 0.0)), seg((10.0, 0.0), (10.0, 10.0)), seg((10.0, 10.0), (0.0, 10.0))];
    let mut curves = square.to_vec();
    curves.push(seg((0.0, 10.0), (0.0, 0.0)));
    // A stroke loose inside, and one from the edge inwards.
    curves.push(seg((2.0, 2.0), (4.0, 3.0)));
    curves.push(seg((10.0, 5.0), (7.0, 5.0)));
    let g = arrange(&curves, T).unwrap();
    euler(&g);
    assert_eq!(g.faces.len(), 1);
    assert!(g.faces[0].holes.is_empty());
    assert_eq!(g.faces[0].area, 100.0);
    assert_eq!(g.measure(0).length, 40.0);
    assert_eq!(g.faces[0].boundary.len(), 5, "the point where the spur joined still splits the side");
    assert_eq!(g.open_ends(Point2::new(1.0, 1.0)).len(), 3);
    // The open square bounds nothing: one piece, outside.
    let g = arrange(&square, T).unwrap();
    assert_eq!((g.faces.len(), g.outside.len()), (0, 1));
}

#[test]
fn a_bridge_to_a_hole_is_removed_and_a_divider_between_faces_stays() {
    let square = [
        seg((0.0, 0.0), (10.0, 0.0)),
        seg((10.0, 0.0), (10.0, 10.0)),
        seg((10.0, 10.0), (0.0, 10.0)),
        seg((0.0, 10.0), (0.0, 0.0)),
    ];
    let divider = seg((5.0, 0.0), (5.0, 10.0));
    let mut bisected = square.to_vec();
    bisected.push(divider);
    let g = arrange(&bisected, T).unwrap();
    euler(&g);
    let left = g.face_at(Point2::new(1.0, 1.0)).unwrap();
    let right = g.face_at(Point2::new(9.0, 1.0)).unwrap();
    assert_ne!(left, right);
    for face in [left, right] {
        assert_eq!((g.faces[face].area, g.measure(face).length), (50.0, 30.0));
        assert_eq!(g.faces[face].boundary.len(), 4);
    }

    let mut bridged = square.to_vec();
    bridged.extend([
        seg((3.0, 3.0), (7.0, 3.0)),
        seg((7.0, 3.0), (7.0, 7.0)),
        seg((7.0, 7.0), (3.0, 7.0)),
        seg((3.0, 7.0), (3.0, 3.0)),
        seg((0.0, 5.0), (3.0, 5.0)),
    ]);
    let graph = arrange(&bridged, T).unwrap();
    euler(&graph);
    assert_eq!(graph.faces.len(), 2);
    assert!(graph.open_ends(Point2::new(1.0, 1.0)).is_empty());
    let band = graph.face_at(Point2::new(1.0, 1.0)).unwrap();
    let inside = graph.face_at(Point2::new(5.0, 5.0)).unwrap();
    assert_ne!(band, inside);
    assert_eq!((graph.faces[band].area, graph.measure(band).length), (84.0, 56.0));
    assert_eq!(graph.faces[band].holes.len(), 1);
    assert_eq!(graph.faces[band].boundary.len(), 5);
    assert_eq!(graph.faces[band].holes[0].len(), 5);
    assert_eq!((graph.faces[inside].area, graph.measure(inside).length), (16.0, 16.0));

    let reversed = bridged.iter().rev().map(Curve::reversed).collect::<Vec<_>>();
    let sources = (0..reversed.len()).rev().collect::<Vec<_>>();
    assert_eq!(named(&arrange(&reversed, T).unwrap(), &sources), format!("{graph:?}"));
}

#[test]
fn ambiguous_points_are_refused() {
    // An arc's end within the tolerance of two segment ends that are farther apart than it.
    let a = seg((0.0, 0.0), (0.0, 10.0));
    let b = seg((1.5e-6, 0.0), (10.0, -3.0));
    let end = Point2::new(7.5e-7, 0.0);
    let arc: Curve =
        Arc::new(Point2::new(7.5e-7, -5.0), end, Point2::new(-5.0 + 7.5e-7, -5.0), true, T).unwrap().into();
    assert_eq!(
        arrange(&[a, b, arc], T),
        Err(Refusal::Crowded { at: end, near: [Point2::new(0.0, 0.0), Point2::new(1.5e-6, 0.0)] })
    );
    // A short segment leaving an arc's start a hair off its tangent, which the hits call a crossing.
    let (r, alpha) = (1000.0, 1e-4_f64);
    let center = Point2::new(-r * alpha.sin(), r * alpha.cos());
    let o = Point2::new(0.0, 0.0);
    let arc: Curve = Arc::new(center, o, Point2::new(center.x + r * alpha.cos(), center.y + r * alpha.sin()), true, T)
        .unwrap()
        .into();
    assert_eq!(arrange(&[arc, seg((0.0, 0.0), (0.005, 0.0))], T), Err(Refusal::MissedTouch { at: o }));
}

#[test]
fn a_hole_may_sit_in_an_arcs_bulge() {
    // A half disc bulging left past its vertices, with a square inside the bulge.
    let (top, bottom) = (Point2::new(0.0, 10.0), Point2::new(0.0, -10.0));
    let bulge: Curve = Arc::new(Point2::new(0.0, 0.0), top, bottom, true, T).unwrap().into();
    let square = [
        seg((-8.0, -0.5), (-7.0, -0.5)),
        seg((-7.0, -0.5), (-7.0, 0.5)),
        seg((-7.0, 0.5), (-8.0, 0.5)),
        seg((-8.0, 0.5), (-8.0, -0.5)),
    ];
    let mut curves = vec![seg((0.0, -10.0), (0.0, 10.0)), bulge];
    curves.extend(square);
    let g = arrange(&curves, T).unwrap();
    euler(&g);
    let d = g.faces.iter().find(|f| f.holes.len() == 1).unwrap();
    assert!((d.area - (50.0 * PI - 1.0)).abs() < 1e-12, "{}", d.area);
    assert!(g.outside.len() == 1 && g.faces.len() == 2);
}

#[test]
fn a_pick_finds_its_face_or_the_open_ends() {
    let (_, curves, _) = cases().into_iter().find(|c| c.0 == "arched_frame_with_opening").unwrap();
    let g = arrange(&curves, T).unwrap();
    // In the arch above every vertex, and in a corner of the frame.
    let frame = g.face_at(Point2::new(600.0, 1550.0)).unwrap();
    assert_eq!(g.faces[frame].holes.len(), 1);
    assert_eq!(g.face_at(Point2::new(50.0, 50.0)), Some(frame));
    let opening = g.face_at(Point2::new(600.0, 700.0)).unwrap();
    assert_eq!(g.faces[opening].area, 1_156_400.0);
    assert_eq!(g.face_at(Point2::new(-5.0, 700.0)), None);
    assert!(g.open_ends(Point2::ORIGIN).is_empty());
    // A ring and the disc in its hole.
    let c = Point2::new(5.0, 5.0);
    let rims: [Curve; 2] = [Circle::new(c, 1.0, T).unwrap().into(), Circle::new(c, 2.0, T).unwrap().into()];
    let g = arrange(&rims, T).unwrap();
    let disc = g.face_at(c).unwrap();
    assert!(g.faces[disc].holes.is_empty() && (g.faces[disc].area - PI).abs() < 1e-12);
    let ring = g.face_at(Point2::new(6.5, 5.0)).unwrap();
    assert_eq!(g.faces[ring].holes.len(), 1);
    // A C bounds nothing: its two ends, nearest the pick first.
    let c = [seg((10.0, 0.0), (0.0, 0.0)), seg((0.0, 0.0), (0.0, 10.0)), seg((0.0, 10.0), (10.0, 10.0))];
    let g = arrange(&c, T).unwrap();
    let pick = Point2::new(8.0, 2.0);
    assert_eq!(g.face_at(pick), None);
    let ends: Vec<Point2> = g.open_ends(pick).iter().map(|&v| g.vertices[v]).collect();
    assert_eq!(ends, [Point2::new(10.0, 0.0), Point2::new(10.0, 10.0)]);
}

#[test]
fn faces_measure_net_of_their_holes() {
    let (_, curves, _) = cases().into_iter().find(|c| c.0 == "arched_frame_with_opening").unwrap();
    let g = arrange(&curves, T).unwrap();
    // Oracles from the closed forms: the arch's segment about its centre, the opening's rectangle.
    let frame = g.measure(g.face_at(Point2::new(50.0, 50.0)).unwrap());
    let c = frame.centroid().unwrap();
    assert!((frame.area - 705_086.878_491_217).abs() < 1e-6, "{}", frame.area);
    assert!((c.x - 600.0).abs() < 1e-9 && (c.y - 753.704_616_723_008_8).abs() < 1e-9, "{c:?}");
    assert!((frame.length - 9_669.391_181_947_007).abs() < 1e-9, "{}", frame.length);
    let opening = g.measure(g.face_at(Point2::new(600.0, 700.0)).unwrap());
    assert_eq!(
        (opening.area, opening.centroid(), opening.length),
        (1_156_400.0, Some(Point2::new(600.0, 790.0)), 4320.0)
    );
    for (k, f) in g.faces.iter().enumerate() {
        assert!((g.measure(k).area - f.area).abs() <= 1e-9 * f.area.abs(), "face {k}");
    }
    // A ring about its centre, its perimeter both rims.
    let c = Point2::new(5.0, 5.0);
    let rims: [Curve; 2] = [Circle::new(c, 1.0, T).unwrap().into(), Circle::new(c, 2.0, T).unwrap().into()];
    let g = arrange(&rims, T).unwrap();
    let ring = g.measure(g.face_at(Point2::new(6.5, 5.0)).unwrap());
    assert!((ring.area - 3.0 * PI).abs() < 1e-12 && (ring.length - 6.0 * PI).abs() < 1e-12);
    assert!((ring.centroid().unwrap() - c).length() < 1e-12);
}
