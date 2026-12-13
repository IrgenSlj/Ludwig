//! Snap: kinds in priority, the nearest target within a kind, exact targets, and constructions that find the point
//! again.

use ludwig_math::tol::Tol;
use ludwig_math::vec::{Dir2, Point2};
use ludwig_plane::curve::{Arc, Circle, Curve, Seg};
use ludwig_plane::guide::Guide;
use ludwig_plane::hit::{Hit, hits};
use ludwig_plane::snap::{Ask, Grid, Kind, Kinds, On, Snap, snap};
use proptest::prelude::*;

mod common;
use common::any_curve;

const T: Tol = Tol::RESOLUTION;

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn seg(a: (f64, f64), b: (f64, f64)) -> Curve {
    Seg::new(p(a.0, a.1), p(b.0, b.1), T).unwrap().into()
}

fn circle(c: (f64, f64), r: f64) -> Curve {
    Circle::new(p(c.0, c.1), r, T).unwrap().into()
}

fn ask(x: f64, y: f64, aperture: f64) -> Ask<'static> {
    Ask { cursor: p(x, y), aperture, kinds: Kinds::ALL, last: None, grid: None, guides: &[], tol: T }
}

fn only(a: Ask<'_>, kind: Kind) -> Ask<'_> {
    Ask { kinds: Kinds::NONE.with(kind), ..a }
}

fn run(a: &Ask, curves: &[Curve]) -> Option<Snap<usize>> {
    snap(a, curves.iter().enumerate())
}

#[test]
fn an_end_beats_a_nearer_middle() {
    let c = [seg((0.0, 0.0), (10.0, 0.0))];
    let s = run(&ask(4.9, 0.2, 6.0), &c).unwrap();
    assert_eq!(s, Snap { at: p(0.0, 0.0), on: On::End { curve: 0, t: 0.0 } });
    let s = run(&Ask { kinds: Kinds::ALL.without(Kind::End), ..ask(4.9, 0.2, 6.0) }, &c).unwrap();
    assert_eq!((s.kind(), s.at), (Kind::Middle, p(5.0, 0.0)));
}

#[test]
fn within_a_kind_the_nearest_wins_and_a_tie_goes_to_the_first() {
    let c = [seg((0.0, 0.0), (10.0, 0.0)), seg((10.0, 1.0), (10.0, 9.0)), seg((10.0, -1.0), (20.0, -1.0))];
    assert_eq!(run(&ask(10.0, 0.6, 2.0), &c).unwrap().on, On::End { curve: 1, t: 0.0 });
    assert_eq!(run(&ask(10.0, 0.0, 2.0), &c).unwrap().on, On::End { curve: 0, t: 1.0 });
    assert_eq!(run(&ask(10.0, -0.5, 0.5), &c).unwrap().on, On::End { curve: 0, t: 1.0 }, "tie at 0.5");
}

#[test]
fn nothing_outside_the_aperture() {
    let c = [seg((0.0, 0.0), (10.0, 0.0))];
    assert_eq!(run(&ask(5.0, 3.0, 2.9), &c), None);
    let s = run(&ask(3.0, 2.9, 3.0), &c).unwrap();
    assert_eq!(s, Snap { at: p(3.0, 0.0), on: On::Nearest { curve: 0, t: 0.3 } });
    assert_eq!(run(&Ask { kinds: Kinds::NONE, ..ask(0.0, 0.0, 1.0) }, &c), None);
}

#[test]
fn where_two_curves_cross() {
    let c = [seg((0.0, 0.0), (10.0, 10.0)), seg((0.0, 10.0), (10.0, 0.0)), circle((5.0, 5.0), 3.0)];
    let s = run(&ask(5.2, 4.9, 1.0), &c).unwrap();
    assert_eq!(s.kind(), Kind::Intersection);
    assert!(s.at.distance(p(5.0, 5.0)) <= 1e-12);
    assert!(matches!(s.on, On::Intersection { a: 0, b: 1, .. }));
    // A segment through a circle: the crossing nearer the cursor.
    let s = run(&ask(7.0, 7.3, 1.0), &c).unwrap();
    let h = 5.0 + 3.0 / 2f64.sqrt();
    assert!(s.at.distance(p(h, h)) <= 1e-12 && matches!(s.on, On::Intersection { a: 0, b: 2, .. }));
}

#[test]
fn centres_and_quadrants_are_exact() {
    let c = [circle((100.1, 200.2), 7.3)];
    assert_eq!(run(&ask(100.0, 200.0, 0.5), &c).unwrap(), Snap { at: p(100.1, 200.2), on: On::Centre { curve: 0 } });
    let s = run(&ask(100.2, 207.4, 0.5), &c).unwrap();
    assert_eq!(s, Snap { at: p(100.1, 200.2 + 7.3), on: On::Quadrant { curve: 0, quarter: 1 } });
    // A quarter arc from east to north has no west quadrant: the nearest point of it is all there is.
    let arc: Curve = Arc::new(p(0.0, 0.0), p(5.0, 0.0), p(0.0, 5.0), true, T).unwrap().into();
    assert_eq!(run(&only(ask(-5.0, 0.1, 1.0), Kind::Quadrant), &[arc]), None);
    assert_eq!(run(&ask(4.9, 0.2, 0.5), &[arc]).unwrap().on, On::End { curve: 0, t: 0.0 });
}

#[test]
fn perpendicular_from_the_last_point() {
    let c = [seg((0.0, 0.0), (10.0, 0.0)), circle((0.0, 30.0), 5.0)];
    let from =
        |x, y, last: (f64, f64)| Ask { last: Some(p(last.0, last.1)), ..only(ask(x, y, 1.0), Kind::Perpendicular) };
    let s = run(&from(3.2, 0.1, (3.0, 5.0)), &c).unwrap();
    assert_eq!(s.on, On::Perpendicular { curve: 0, from: p(3.0, 5.0), t: 0.3 });
    assert_eq!(s.at, p(3.0, 0.0));
    assert_eq!(run(&from(9.9, 0.1, (12.0, 5.0)), &c), None, "the foot is past the end");
    // On a circle, both points on the line through the centre; the cursor says which.
    assert_eq!(run(&from(0.2, 34.8, (0.0, 50.0)), &c).unwrap().at, p(0.0, 35.0));
    assert_eq!(run(&from(0.2, 25.2, (0.0, 50.0)), &c).unwrap().at, p(0.0, 25.0));
    assert_eq!(run(&from(0.2, 34.8, (0.0, 30.0)), &c), None, "from the centre every point is a foot");
    assert_eq!(run(&Ask { last: None, ..from(3.2, 0.1, (0.0, 0.0)) }, &c), None, "no last point");
}

#[test]
fn tangent_from_the_last_point() {
    let c = [circle((0.0, 0.0), 5.0)];
    let from = |x, y, last: (f64, f64)| Ask { last: Some(p(last.0, last.1)), ..only(ask(x, y, 1.0), Kind::Tangent) };
    let s = run(&from(2.4, 4.2, (10.0, 0.0)), &c).unwrap();
    let y = 5.0 * 75f64.sqrt() / 10.0;
    assert!(s.at.distance(p(2.5, y)) <= 1e-12, "{s:?}");
    assert!((s.at - p(0.0, 0.0)).dot(s.at - p(10.0, 0.0)).abs() <= 1e-12, "the radius is square to the line");
    assert!(run(&from(2.4, -4.2, (10.0, 0.0)), &c).unwrap().at.distance(p(2.5, -y)) <= 1e-12);
    assert_eq!(run(&from(2.4, 4.2, (1.0, 1.0)), &c), None, "from inside");
    assert_eq!(run(&from(5.0, 0.0, (5.0, 0.0)), &c), None, "from on the circle");
}

#[test]
fn the_grid_comes_last() {
    let g = Grid { origin: p(0.5, 0.5), step: 10.0 };
    let a = Ask { grid: Some(g), ..ask(21.0, -9.0, 2.0) };
    assert_eq!(run(&a, &[]).unwrap(), Snap { at: p(20.5, -9.5), on: On::Grid { i: 2, j: -1 } });
    let c = [seg((21.0, -20.0), (21.0, 20.0))];
    assert_eq!(run(&a, &c).unwrap().kind(), Kind::Nearest);
    assert_eq!(run(&Ask { aperture: 0.5, ..a }, &[]), None);
}

#[test]
fn a_snap_follows_its_curves() {
    let mut c = vec![seg((0.0, 0.0), (10.0, 10.0)), seg((0.0, 10.0), (10.0, 0.0))];
    let s = run(&ask(5.0, 5.2, 1.0), &c).unwrap();
    c[1] = seg((0.0, 8.0), (10.0, 0.0));
    let moved = s.on.locate(|k| c.get(k), None, T).unwrap();
    assert!(moved.distance(p(40.0 / 9.0, 40.0 / 9.0)) <= 1e-12, "{moved:?}");
    c[1] = seg((20.0, 0.0), (30.0, 10.0));
    assert_eq!(s.on.locate(|k| c.get(k), None, T), None, "they no longer meet");
    assert_eq!(s.on.locate(|k| c.get(k + 5), None, T), None, "a curve is gone");
}

#[test]
fn a_construction_keeps_the_hosts_names() {
    let c = [seg((0.0, 0.0), (10.0, 10.0)), seg((0.0, 10.0), (10.0, 0.0))];
    let s = run(&ask(5.0, 5.2, 1.0), &c).unwrap();
    let names = ["wall", "beam"];
    let named = s.on.map(|&k| names[k]);
    assert_eq!(named.curves(), [&"wall", &"beam"]);
    let back = named.map(|n| names.iter().position(|m| m == n).unwrap());
    assert_eq!(back, s.on);
    assert_eq!(back.locate(|k| c.get(k), None, T).map(|p| p.x.to_bits()), Some(s.at.x.to_bits()));
}

proptest! {
    /// A snap lies within the aperture, on its curves and guides, and its construction finds it again bit for bit.
    #[test]
    fn a_snap_is_found_again(
        curves in proptest::collection::vec(any_curve(), 1..5),
        pick in 0usize..5, t in 0.0..1.0f64, dx in -5.0..5.0f64, dy in -5.0..5.0f64,
        aperture in prop_oneof![0.1..50.0f64, Just(1e5)], last in proptest::option::of((-1e4..1e4f64, -1e4..1e4f64)),
        kinds in proptest::sample::subsequence(Kind::ALL.to_vec(), 1..=11),
        step in prop_oneof![Just(15u16), Just(90)], rested in (-1e4..1e4f64, -1e4..1e4f64),
    ) {
        let near = curves[pick % curves.len()].at(t);
        let g = Grid { origin: p(0.25, -0.5), step: 7.5 };
        let kinds = kinds.into_iter().fold(Kinds::NONE, Kinds::with);
        let last = last.map(|(x, y)| p(x, y));
        let mut guides: Vec<Guide> = last.map(|l| Guide::polar(l, step)).unwrap_or_default();
        guides.extend(Guide::ortho(p(rested.0, near.y + dy)));
        let a = Ask { last, grid: Some(g), kinds, guides: &guides, ..ask(near.x + dx, near.y + dy, aperture) };
        let Some(s) = run(&a, &curves) else { return Ok(()) };
        prop_assert!(s.at.distance(a.cursor) <= aperture);
        prop_assert_eq!(s.on.locate(|k| curves.get(k), Some(&g), T), Some(s.at));
        let on = |k: usize| curves[k].point_on(s.at, Tol::new(2e-6).unwrap()).is_some();
        let along = |g: &Guide| g.distance(s.at) <= 2e-6;
        match s.on {
            On::End { curve, .. } | On::Middle { curve } | On::Quadrant { curve, .. } | On::Perpendicular { curve, .. }
            | On::Tangent { curve, .. } | On::Nearest { curve, .. } => prop_assert!(on(curve)),
            On::Intersection { a, b, .. } => prop_assert!(on(a) && on(b)),
            On::Guides { a, b } => prop_assert!(along(&a) && along(&b)),
            On::GuideCurve { guide, curve, .. } => prop_assert!(along(&guide) && on(curve)),
            On::Along { guide, .. } => prop_assert!(along(&guide)),
            On::Centre { .. } | On::Grid { .. } => {}
        }
    }

    /// Near a crossing of two curves, the intersection snap finds it, and finds it again.
    #[test]
    fn crossings_are_snapped(a in any_curve(), b in any_curve(), dx in -0.5..0.5f64, dy in -0.5..0.5f64) {
        let curves = [a, b];
        let Some(at) = hits(&a, &b, T).iter().find_map(|h| match *h {
            Hit::Cross { at, .. } | Hit::Touch { at, .. } => Some(at),
            Hit::Overlap { .. } => None,
        }) else { return Ok(()) };
        let s = run(&only(ask(at.x + dx, at.y + dy, 1.0), Kind::Intersection), &curves).unwrap();
        let both = matches!(s.on, On::Intersection { a: 0, b: 1, .. });
        prop_assert!(both, "{:?}", s);
        prop_assert_eq!(s.on.locate(|k| curves.get(k), None, T), Some(s.at));
    }

    /// A foot is square to its curve, a tangent point square to its radius, and each is found again.
    #[test]
    fn feet_and_tangents_are_square(c in any_curve(), x in -1e4..1e4f64, y in -1e4..1e4f64, t in 0.0..1.0f64) {
        let curves = [c];
        let from = p(x, y);
        let near = c.at(t);
        for kind in [Kind::Perpendicular, Kind::Tangent] {
            let a = Ask { last: Some(from), ..only(ask(near.x, near.y, 1e5), kind) };
            let Some(s) = run(&a, &curves) else { continue };
            prop_assert_eq!(s.on.locate(|k| curves.get(k), None, T), Some(s.at));
            let Some(n) = Dir2::new(s.at - from).map(Dir2::vec) else { continue };
            let tangent = match s.on {
                On::Perpendicular { t, .. } | On::Tangent { t, .. } => c.tangent(t).vec(),
                _ => unreachable!(),
            };
            let (dot, cross) = (n.dot(tangent).abs(), n.cross(tangent).abs());
            // Perpendicular: the line from the last point meets the curve square; tangent: it runs along it.
            let off = if kind == Kind::Perpendicular { dot } else { cross };
            prop_assert!(off <= 1e-6, "{:?} {:?}: {}", kind, s, off);
        }
    }
}
