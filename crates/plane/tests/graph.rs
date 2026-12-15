//! The arrangement (`docs/PLANE.md` M8): each case of `fixtures/plane/arrangement.json` against its counts; the same
//! graph to the bit for any order and direction of the input; circles and the refusals.

use ludwig_math::tol::Tol;
use ludwig_math::vec::Point2;
use ludwig_plane::curve::{Arc, Circle, Curve, Seg};
use ludwig_plane::graph::{Graph, Refusal, arrange};
use serde_json::Value;

const FIXTURE: &str = include_str!("../../../fixtures/plane/arrangement.json");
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

#[test]
fn fixture_cases_split_into_their_vertices_and_edges() {
    for (id, curves, case) in cases() {
        let g = arrange(&curves, T).unwrap_or_else(|e| panic!("{id}: {e:?}"));
        assert_eq!(g.vertices.len() as u64, case["vertices"].as_u64().unwrap(), "{id} vertices");
        assert_eq!(g.edges.len() as u64, case["edges"].as_u64().unwrap(), "{id} edges");
        for (h, e) in g.edges.iter().enumerate() {
            let (a, b) = g.curve(2 * h).ends().unwrap();
            assert!(a == g.vertices[e.from] && b == g.vertices[e.to], "{id} edge {h} ends off its vertices");
            assert_eq!(g.origin(2 * h + 1), e.to);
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
fn circles_split_in_halves() {
    let lone: Curve = Circle::new(Point2::new(5.0, 5.0), 2.0, T).unwrap().into();
    let g = arrange(&[lone], T).unwrap();
    assert_eq!((g.vertices.len(), g.edges.len()), (2, 2));
    // A chord cuts the circle twice; a tangent line cuts it once, so the circle splits at its middle too.
    let g = arrange(&[lone, seg((0.0, 5.0), (10.0, 5.0))], T).unwrap();
    assert_eq!((g.vertices.len(), g.edges.len()), (4, 5));
    let g = arrange(&[lone, seg((0.0, 3.0), (10.0, 3.0))], T).unwrap();
    assert_eq!((g.vertices.len(), g.edges.len()), (4, 4));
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
}
