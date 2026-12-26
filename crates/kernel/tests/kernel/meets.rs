//! Which parts meet, where some are round: the exact list, and the meetings only two faces or an edge and a face have.

use crate::rig::{arc, circle, moved, rect, round_prism, shuffled, straight, vertex, with};
use ludwig_kernel::{Bend, Body, Cylinder, Draft, DraftArc, DraftFace, Fault, Part, Step, Surface};
use ludwig_math::curve::Plane;
use ludwig_math::sorted::sort_by;
use ludwig_math::transform::{Frame, Transform};
use ludwig_math::vec::{Dir3, Point3, Vec3};
use proptest::prelude::*;

/// A loop over these vertices, some of whose steps follow an arc.
fn steps<const N: usize>(l: [(usize, Option<usize>); N]) -> Vec<Step> {
    l.map(|(from, arc)| Step { from, arc }).to_vec()
}

fn meet(a: Part, b: Part) -> Fault {
    Fault::Meet { a, b }
}

/// What the check finds in every order of a draft, told in the draft's own numbers.
fn found(d: &Draft, want: &[Fault]) {
    assert_eq!(Body::new(d.clone()).unwrap_err(), want);
    // Listed otherwise the numbers change, but not how many parts of which kind meet.
    let kinds = |f: &[Fault]| {
        let mut all: Vec<_> = f.iter().map(|f| format!("{f:?}").replace(|c: char| c.is_ascii_digit(), "")).collect();
        sort_by(&mut all, |a, b| a.cmp(b));
        all
    };
    for seed in 0..60 {
        let by = Transform::rotation(Point3::ORIGIN, Dir3::Z, 6.0 * seed as f64);
        let got = Body::new(shuffled(&moved(d.clone(), &by), seed)).unwrap_err();
        assert_eq!(kinds(&got), kinds(want), "seed {seed}");
    }
}

/// Skins of two sides: the back whole, and the front in two parts whose common edge lies across the back.
#[test]
fn an_arc_or_an_upright_line_across_a_face_is_named() {
    // A square with a bow from corner to corner.
    let mut d = Draft::default();
    d.vertices.extend([(0.0, 0.0), (4.0, 0.0), (4.0, 4.0), (0.0, 4.0)].map(|p| vertex(p.0, p.1, 0.0)));
    d.arcs.push(DraftArc { center: Point3::new(4.0, 0.0, 0.0), axis: Dir3::Z, ends: [2, 0], bend: Bend::Circle });
    let flat = |normal| Surface::Plane(Plane::new(Point3::ORIGIN, normal));
    let whole = steps([(0, None), (3, None), (2, None), (1, None)]);
    d.faces.push(DraftFace { surface: flat(-Dir3::Z), loops: vec![whole] });
    d.faces.push(DraftFace { surface: flat(Dir3::Z), loops: vec![steps([(0, None), (1, None), (2, Some(0))])] });
    d.faces.push(DraftFace { surface: flat(Dir3::Z), loops: vec![steps([(0, Some(0)), (2, None), (3, None)])] });
    found(&d, &[meet(Part::Arc(0), Part::Face(0))]);

    // A patch of a cylinder, three places round by three high.
    let round = |hollow| Surface::Cylinder(Cylinder { axis: Frame::WORLD, radius: 5.0, hollow });
    let at = |a: f64, z: f64| vertex(5.0 * f64::cos(a), 5.0 * f64::sin(a), z);
    let bow = |z: f64, ends| DraftArc { center: Point3::new(0.0, 0.0, z), axis: Dir3::Z, ends, bend: Bend::Circle };
    // In two parts one above the other: an arc lies across the back.
    let mut d = Draft::default();
    d.vertices.extend([at(0.0, 0.0), at(1.0, 0.0), at(1.0, 2.0), at(1.0, 4.0), at(0.0, 4.0), at(0.0, 2.0)]);
    d.arcs.extend([bow(0.0, [0, 1]), bow(2.0, [5, 2]), bow(4.0, [4, 3])]);
    let low = steps([(0, Some(0)), (1, None), (2, Some(1)), (5, None)]);
    let high = steps([(5, Some(1)), (2, None), (3, Some(2)), (4, None)]);
    let back = steps([(1, Some(0)), (0, None), (5, None), (4, Some(2)), (3, None), (2, None)]);
    d.faces.extend(
        [(true, back), (false, low), (false, high)]
            .map(|(hollow, l)| DraftFace { surface: round(hollow), loops: vec![l] }),
    );
    found(&d, &[meet(Part::Arc(1), Part::Face(0))]);
    // Side by side: an upright line does.
    let mut d = Draft::default();
    d.vertices.extend([at(0.0, 0.0), at(0.5, 0.0), at(1.0, 0.0), at(1.0, 4.0), at(0.5, 4.0), at(0.0, 4.0)]);
    d.arcs.extend([bow(0.0, [0, 1]), bow(0.0, [1, 2]), bow(4.0, [4, 3]), bow(4.0, [5, 4])]);
    let left = steps([(0, Some(0)), (1, None), (4, Some(3)), (5, None)]);
    let right = steps([(1, Some(1)), (2, None), (3, Some(2)), (4, None)]);
    let back = steps([(2, Some(1)), (1, Some(0)), (0, None), (5, Some(3)), (4, Some(2)), (3, None)]);
    d.faces.extend(
        [(true, back), (false, left), (false, right)]
            .map(|(hollow, l)| DraftFace { surface: round(hollow), loops: vec![l] }),
    );
    found(&d, &[meet(Part::Edge([1, 4]), Part::Face(0))]);
}

/// Faces on the planes of their first three vertices.
fn through(d: &mut Draft, l: &[usize]) {
    let [a, b, c] = [l[0], l[1], l[2]].map(|v| d.vertices[v].at);
    d.faces.push(DraftFace::flat(Plane::through(a, b, c).unwrap(), vec![l.to_vec()]));
}

/// Two kites cross, as in `damage.rs`, but the first is in two parts along an arc, and the second too when asked. Each
/// arc leaves the lowest corner and comes back to the line where the kites cross.
fn kites(both: bool) -> Draft {
    let mut d = Draft::default();
    let v = [(0.0, 0.0, 0.0), (0.0, 0.0, 10.0), (5.0, 0.0, 5.0), (-5.0, 0.0, 5.0), (0.0, 5.0, 5.0), (0.0, -5.0, 5.0)];
    d.vertices.extend(v.map(|p| vertex(p.0, p.1, p.2)));
    // Seen from −y, x to the right and z up.
    d.arcs.push(DraftArc { center: Point3::new(-3.0, 0.0, 2.0), axis: -Dir3::Y, ends: [0, 3], bend: Bend::Circle });
    let surface = Surface::Plane(Plane::new(Point3::ORIGIN, -Dir3::Y));
    d.faces.push(DraftFace { surface, loops: vec![steps([(0, Some(0)), (3, None)])] });
    d.faces.push(DraftFace { surface, loops: vec![steps([(0, None), (2, None), (1, None), (3, Some(0))])] });
    if both {
        d.arcs.push(DraftArc { center: Point3::new(0.0, -3.0, 2.0), axis: Dir3::X, ends: [0, 5], bend: Bend::Circle });
        let surface = Surface::Plane(Plane::new(Point3::ORIGIN, Dir3::X));
        d.faces.push(DraftFace { surface, loops: vec![steps([(0, Some(1)), (5, None)])] });
        d.faces.push(DraftFace { surface, loops: vec![steps([(0, None), (4, None), (1, None), (5, Some(1))])] });
    } else {
        through(&mut d, &[0, 4, 1, 5]);
    }
    for l in [[0, 3, 4], [3, 1, 4], [2, 0, 5], [1, 2, 5]] {
        through(&mut d, &l);
    }
    d
}

#[test]
fn an_arc_that_returns_to_what_it_shares_a_corner_with_is_named() {
    found(&kites(false), &[meet(Part::Arc(0), Part::Face(2))]);
    found(&kites(true), &[meet(Part::Arc(0), Part::Arc(1))]);
}

/// Arcs that cross though their chords are far apart, and one that runs back over another.
#[test]
fn arcs_that_meet_each_other_are_named() {
    let pin = |x: f64| round_prism(&circle(x, 0.0, 5.0), &[], 0.0, 4.0);
    let pair = with(pin(0.0), moved(pin(0.0), &Transform::translation(Vec3::new(1.0, 9.0, 0.0))));
    for seed in 0..60 {
        let turn = Transform::rotation(Point3::ORIGIN, Dir3::new(Vec3::new(1.0, 2.0, 3.0)).unwrap(), 6.0 * seed as f64);
        let got = Body::new(shuffled(&moved(pair.clone(), &turn), seed)).unwrap_err();
        let arcs = |f: &Fault| matches!(f, Fault::Meet { a: Part::Arc(_), b: Part::Arc(_) });
        assert!(got.len() == 2 && got.iter().all(arcs), "seed {seed}: {got:?}");
    }
    let there_and_back = vec![((5.0, 0.0), arc(0.0, 0.0, true)), ((-5.0, 0.0), arc(0.0, 0.0, false))];
    let d = round_prism(&there_and_back, &[], 0.0, 4.0);
    found(&d, &[meet(Part::Arc(0), Part::Arc(2)), meet(Part::Arc(1), Part::Arc(3))]);
}

/// A level kite goes through the side of a cylinder along the arc between the two corners they share.
#[test]
fn a_flat_face_through_a_round_one_between_two_shared_corners_is_named() {
    let mut d = Draft::default();
    let at = |a: f64, z: f64| vertex(5.0 * f64::cos(a), 5.0 * f64::sin(a), z);
    // The shared corners, the kite's outer and inner ones, the patch's four, and a point below and above.
    d.vertices.extend([at(-0.5, 0.0), at(0.5, 0.0), vertex(9.0, 0.0, 0.0), vertex(0.0, 0.0, 0.0)]);
    d.vertices.extend([at(-0.5, -1.0), at(0.5, -1.0), at(0.5, 1.0), at(-0.5, 1.0)]);
    d.vertices.extend([vertex(8.0, 0.0, -1.0), vertex(0.0, 0.0, 1.0)]);
    for (z, ends) in [(-1.0, [4, 5]), (1.0, [7, 6])] {
        d.arcs.push(DraftArc { center: Point3::new(0.0, 0.0, z), axis: Dir3::Z, ends, bend: Bend::Circle });
    }
    through(&mut d, &[0, 3, 1, 2]);
    let surface = Surface::Cylinder(Cylinder { axis: Frame::WORLD, radius: 5.0, hollow: false });
    let patch = steps([(4, Some(0)), (5, None), (1, None), (6, Some(1)), (7, None), (0, None)]);
    d.faces.push(DraftFace { surface, loops: vec![patch] });
    for (z, l) in [(-1.0, [(5, Some(0)), (4, None), (8, None)]), (1.0, [(7, Some(1)), (6, None), (9, None)])] {
        let plane = Plane::new(Point3::new(0.0, 0.0, z), Dir3::Z);
        d.faces.push(DraftFace { surface: Surface::Plane(plane), loops: vec![steps(l)] });
    }
    for l in [[4, 0, 8], [1, 5, 8], [8, 0, 2], [2, 1, 8], [0, 7, 9], [6, 1, 9], [3, 0, 9], [1, 3, 9]] {
        through(&mut d, &l);
    }
    found(&d, &[meet(Part::Face(0), Part::Face(1))]);
}

/// The points of an edge, from 0 to 1.
type Edge = Box<dyn Fn(f64) -> Point3>;

/// Where an edge goes through a face, by small steps along it: `Some(true)` when it does, `None` when it is too close to
/// tell. `off` tells the sides of the face's surface and `room` how far inside its edges a point lies.
fn goes_through(
    edge: &dyn Fn(f64) -> Point3,
    off: &dyn Fn(Point3) -> f64,
    room: &dyn Fn(Point3) -> f64,
) -> Option<bool> {
    let n = 400;
    let at = |k: i32| f64::from(k) / f64::from(n);
    let mut through = false;
    for k in 0..n {
        let (mut a, mut b) = (at(k), at(k + 1));
        let (fa, fb) = (off(edge(a)), off(edge(b)));
        if fa * fb > 0.0 {
            // Near it without a change of sides on either side of this step: a touch, or two crossings in one step.
            let away = |k: i32| k < 0 || k > n || off(edge(at(k))) * fa.signum() > fa.abs().min(fb.abs());
            if fa.abs().min(fb.abs()) < 0.05 && room(edge(a)) > -0.1 && away(k - 1) && away(k + 2) {
                return None;
            }
            continue;
        }
        for _ in 0..50 {
            let m = 0.5 * (a + b);
            if off(edge(m)) * fa > 0.0 { a = m } else { b = m }
        }
        let r = room(edge(a));
        if r.abs() < 1e-3 {
            return None;
        }
        through |= r > 0.0;
    }
    Some(through)
}

proptest! {
    /// A pin run into a box: every edge of one that goes through a face of the other is named, and no other pair.
    #[test]
    fn every_edge_through_a_face_is_named(
        r in 0.5..6.0f64, h in 0.5..12.0f64, axis in (-1.0..1.0f64, -1.0..1.0f64, 0.1..1.0f64),
        degrees in -180.0..180.0f64, to in (-6.0..6.0f64, -6.0..6.0f64, -6.0..6.0f64), seed in any::<u64>(),
    ) {
        let turn = Transform::rotation(Point3::ORIGIN, Dir3::new(Vec3::new(axis.0, axis.1, axis.2)).unwrap(), degrees);
        let place = turn.then(&Transform::translation(Vec3::new(to.0, to.1, to.2)));
        let back = place.inverse();
        let block = round_prism(&straight(&rect(-4.0, -3.0, 4.0, 3.0)), &[], -2.0, 4.0);
        let pin = moved(round_prism(&circle(0.0, 0.0, r), &[], 0.0, h), &place);
        let own = |f: &DraftFace, d: &Draft| -> Vec<Point3> { f.loops[0].iter().map(|s| d.vertices[s.from].at).collect() };
        let mut want = vec![];
        // The box's edges through the pin's faces: its two sides and its ends.
        let n = block.vertices.len();
        for i in 0..4 {
            for (v, w) in [(i, (i + 1) % 4), (4 + i, 4 + (i + 1) % 4), (i, 4 + i)] {
                let (a, b) = (back.apply_point(block.vertices[v].at), back.apply_point(block.vertices[w].at));
                let edge = |t: f64| a.lerp(b, t);
                for (f, face) in pin.faces.iter().enumerate() {
                    let on = own(face, &pin);
                    let through = if let Surface::Cylinder(_) = face.surface {
                        // The half it is: where its middle lies.
                        let side = back.apply_point(on[0]).x.signum();
                        let room = |p: Point3| (p.y * side).min(p.z).min(h - p.z);
                        goes_through(&edge, &|p| p.x.hypot(p.y) - r, &room)
                    } else {
                        let z = back.apply_point(on[0]).z;
                        goes_through(&edge, &|p| p.z - z, &|p| r - p.x.hypot(p.y))
                    };
                    let Some(through) = through else { return Ok(()) };
                    if through {
                        want.push(meet(Part::Edge([v.min(w), v.max(w)]), Part::Face(block.faces.len() + f)));
                    }
                }
            }
        }
        // The pin's edges through the box's faces.
        let mut edges: Vec<(Part, Edge)> = vec![];
        for (i, arc) in pin.arcs.iter().enumerate() {
            let from = back.apply_point(pin.vertices[arc.ends[0]].at);
            let start = from.y.atan2(from.x);
            let curve = move |t: f64| {
                let a = start + t * std::f64::consts::PI;
                place.apply_point(Point3::new(r * a.cos(), r * a.sin(), from.z))
            };
            edges.push((Part::Arc(i), Box::new(curve)));
        }
        for v in 0..2 {
            let (a, b) = (pin.vertices[v].at, pin.vertices[v + 2].at);
            edges.push((Part::Edge([n + v, n + v + 2]), Box::new(move |t| a.lerp(b, t))));
        }
        for (part, edge) in &edges {
            for (f, face) in block.faces.iter().enumerate() {
                let plane = crate::rig::plane(face);
                let (o, m) = (plane.origin(), plane.normal().vec());
                let room = |p: Point3| {
                    let by = [(4.0 - p.x.abs(), m.x), (3.0 - p.y.abs(), m.y), (2.0 - p.z.abs(), m.z)];
                    by.iter().filter(|b| b.1.abs() < 0.5).fold(f64::INFINITY, |r, b| r.min(b.0))
                };
                let through = goes_through(edge.as_ref(), &|p| (p - o).dot(m), &room);
                let Some(through) = through else { return Ok(()) };
                if through {
                    want.push(meet(*part, Part::Face(f)));
                }
            }
        }
        if want.is_empty() {
            return Ok(());
        }
        sort_by(&mut want, |a, b| format!("{a:?}").cmp(&format!("{b:?}")));
        let both = with(block, pin);
        let mut got = Body::new(both.clone()).unwrap_err();
        sort_by(&mut got, |a, b| format!("{a:?}").cmp(&format!("{b:?}")));
        prop_assert_eq!(&got, &want);
        prop_assert_eq!(Body::new(shuffled(&both, seed)).unwrap_err().len(), want.len());
    }
}
