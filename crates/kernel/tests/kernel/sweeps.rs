//! Regions swept into bodies, and what each face says it was made from.

use crate::rig::{Ring, points, rect, star};
use ludwig_kernel::{Counts, Fault, Part, Source, Sweep, sweep};
use ludwig_math::area::{Span, polygon_area};
use ludwig_math::tol::Tol;
use ludwig_math::transform::Frame;
use ludwig_math::vec::{Dir3, Point2, Point3, Vec3};
use proptest::prelude::*;

const T: Tol = Tol::RESOLUTION;

fn upright(rings: &[Ring], depth: f64) -> Result<Sweep, Vec<Fault>> {
    let rings: Vec<_> = rings.iter().map(|r| lines(&points(r))).collect();
    sweep(&rings, &Frame::new(Point3::ORIGIN, Dir3::Z, None), depth, T)
}

/// A ring's corners with straight sides between them.
fn lines(points: &[Point2]) -> Vec<(Point2, Span)> {
    points.iter().map(|p| (*p, Span::Line)).collect()
}

fn side(ring: usize, span: usize) -> Source {
    Source::Side { ring, span }
}

fn face(s: &Sweep, source: Source) -> usize {
    s.sources.iter().position(|x| *x == source).expect("a face made from it")
}

#[test]
fn the_flat_frame_sweeps_to_the_contract() {
    for (left, right, net, volume) in
        [(110.0, 1090.0, 583_600.0, 52_524_000.0), (100.0, 1100.0, 560_000.0, 50_400_000.0)]
    {
        let s = upright(&[rect(0.0, 0.0, 1200.0, 1450.0), rect(left, 200.0, right, 1380.0)], 90.0).unwrap();
        assert_eq!(s.body.counts(), Counts { vertices: 16, edges: 24, faces: 10, holes: 2, shells: 1 });
        assert_eq!((s.body.genus(), s.body.measures().volume), (1, volume));
        assert_eq!(s.body.face_area(face(&s, Source::End)), Some(net));
        let caps = [Source::Start, Source::End].map(|c| s.body.face_surface(face(&s, c)).unwrap().plane().unwrap());
        assert_eq!(caps.map(|p| (p.origin().z, p.normal())), [(0.0, -Dir3::Z), (90.0, Dir3::Z)]);
        assert_eq!(s.body.face_area(face(&s, side(0, 1))), Some(1450.0 * 90.0), "the outline's right side");
        assert_eq!(s.body.face_area(face(&s, side(1, 0))), Some((right - left) * 90.0), "the sill");
        assert_eq!(s.body.face_area(face(&s, side(1, 3))), Some(1180.0 * 90.0), "the left jamb");
    }
}

/// The case that broke names made from geometry: two openings whose sills lie on one plane, and their heads on another.
#[test]
fn openings_in_line_have_a_sill_and_a_head_each() {
    let (a, b) = (rect(200.0, 300.0, 500.0, 900.0), rect(700.0, 300.0, 1100.0, 900.0));
    let s = upright(&[rect(0.0, 0.0, 1300.0, 1200.0), a, b], 90.0).unwrap();
    let [sill_a, sill_b, head_a, head_b] = [side(1, 0), side(2, 0), side(1, 2), side(2, 2)].map(|x| face(&s, x));
    assert_eq!([sill_a, head_a].map(|f| s.body.face_area(f)), [Some(300.0 * 90.0); 2]);
    assert_eq!([sill_b, head_b].map(|f| s.body.face_area(f)), [Some(400.0 * 90.0); 2]);
    let mut all = s.sources.clone();
    ludwig_math::sorted::sort_by(&mut all, |a, b| a.cmp(b));
    all.dedup();
    assert_eq!((all.len(), s.body.genus()), (14, 2), "every face has a source of its own");
}

#[test]
fn two_spans_on_one_line_stay_two_faces() {
    let s = upright(&[vec![(0.0, 0.0), (4.0, 0.0), (10.0, 0.0), (10.0, 5.0), (0.0, 5.0)]], 2.0).unwrap();
    assert_eq!([side(0, 0), side(0, 1)].map(|x| s.body.face_area(face(&s, x))), [Some(8.0), Some(12.0)]);
}

#[test]
fn a_region_that_makes_no_body_is_refused_with_its_parts() {
    let square = rect(0.0, 0.0, 10.0, 10.0);
    let refused = |rings: &[Ring], depth: f64| upright(rings, depth).unwrap_err();
    let bow = vec![(0.0, 0.0), (10.0, 10.0), (10.0, 0.0), (0.0, 10.0)];
    assert!(matches!(refused(&[bow], 2.0)[0], Fault::Meet { .. }));
    // The caps are the last two faces, and the hole is their second loop.
    assert!(refused(&[square.clone(), rect(20.0, 0.0, 30.0, 10.0)], 2.0).contains(&Fault::Astray { face: 9, ring: 1 }));
    assert!(matches!(refused(&[square.clone(), rect(0.0, 2.0, 5.0, 5.0)], 2.0)[0], Fault::Meet { .. }));
    let twice = vec![(0.0, 0.0), (10.0, 0.0), (10.0, 0.0), (10.0, 10.0)];
    assert!(refused(&[twice], 2.0).contains(&Fault::Meet { a: Part::Vertex(1), b: Part::Vertex(2) }));
    assert!(matches!(refused(std::slice::from_ref(&square), 0.0)[0], Fault::Meet { .. }));
    assert!(matches!(refused(std::slice::from_ref(&square), -2.0)[0], Fault::Turned { .. }));
    assert!(matches!(refused(std::slice::from_ref(&square), f64::NAN)[0], Fault::Outside { .. }));
    assert!(matches!(refused(&[vec![(0.0, 0.0), (1.0, 0.0)]], 2.0)[0], Fault::Loop { .. } | Fault::Twice { .. }));
    assert!(!refused(&[], 2.0).is_empty());
    assert!(!refused(&[square, vec![]], 2.0).is_empty());
}

#[test]
fn the_corners_carry_the_tolerance_given() {
    // A hole 0.3 mm from the edge: clear at the resolution, too near for corners that may each be 0.2 mm off.
    let rings = [rect(0.0, 0.0, 10.0, 10.0), rect(0.3, 2.0, 5.0, 5.0)].map(|r| lines(&points(&r)));
    let at = |tol: Tol| sweep(&rings, &Frame::new(Point3::ORIGIN, Dir3::Z, None), 2.0, tol);
    assert!(at(T).is_ok());
    assert!(matches!(at(Tol::new(0.2).unwrap()).unwrap_err()[0], Fault::Meet { .. }));
}

proptest! {
    /// Wherever the frame lies and whichever way the rings run, each side stands on its own span and the volume is the
    /// region's area times the depth.
    #[test]
    fn each_side_stands_on_its_span(
        outer in prop::collection::vec(600.0..5000.0f64, 5..14), inner in prop::collection::vec(50.0..300.0f64, 3..9),
        turned in (any::<bool>(), any::<bool>()), depth in 10.0..9000.0f64,
        normal in (-1.0..1.0f64, -1.0..1.0f64, 0.1..1.0f64), far in -8.0e6..8.0e6f64,
    ) {
        let near = (std::f64::consts::PI / outer.len() as f64).cos().min(1.0);
        let inner: Vec<f64> = inner.iter().map(|r| r * near).collect();
        let mut rings = [points(&star(&outer)), points(&star(&inner))];
        let area = polygon_area(&rings[0]) - polygon_area(&rings[1]);
        if turned.0 { rings[0].reverse() }
        if turned.1 { rings[1].reverse() }
        let normal = Dir3::new(Vec3::new(normal.0, normal.1, normal.2)).unwrap();
        let frame = Frame::new(Point3::new(far, -far, 0.5 * far), normal, None);
        let s = sweep(&rings.each_ref().map(|r| lines(r)), &frame, depth, T).map_err(|f| TestCaseError::fail(format!("{f:?}")))?;
        prop_assert!((s.body.measures().volume / (area * depth) - 1.0).abs() < 1e-9);
        prop_assert_eq!(s.sources.len(), s.body.counts().faces);
        for (f, source) in s.sources.iter().enumerate() {
            let &Source::Side { ring, span } = source else { continue };
            let (a, b) = (rings[ring][span], rings[ring][(span + 1) % rings[ring].len()]);
            let plane = s.body.face_surface(f).unwrap().plane().unwrap();
            for p in [a, b] {
                prop_assert!(plane.signed_distance(frame.at_uv(p)).abs() < 1e-6);
            }
            prop_assert!((s.body.face_area(f).unwrap() - a.distance(b) * depth).abs() < 1e-6 * depth);
            // It looks away from the material, which lies on the left of the outline and the right of a hole.
            let out = frame.at_uv(a.midpoint(b)) + plane.normal() * 1e-3;
            let uv = [frame.to_uv(out)];
            let inside = |r: &[Point2]| ludwig_math::area::winding(r, uv[0]).is_some_and(|w| w != 0);
            prop_assert_eq!(inside(&rings[0]) && !inside(&rings[1]), false);
        }
    }
}
