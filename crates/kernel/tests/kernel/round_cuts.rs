//! Regions with arcs swept into bodies, those bodies cut by planes, and drawn.

use crate::rig::{Round, arc, circle, moved, rect, round_prism, shuffled, straight};
use crate::round::{arched, bends, moments, petals};
use ludwig_kernel::{
    Body, Counts, CutArc, Draft, Drawing, Fault, Fineness, Meridian, Section, Source, Surface, Unclear, sweep,
};
use ludwig_math::area::{Span, loop_crossings};
use ludwig_math::curve::Plane;
use ludwig_math::sorted::sort_by;
use ludwig_math::tol::Tol;
use ludwig_math::transform::{Frame, Transform};
use ludwig_math::vec::{Dir2, Dir3, Point2, Point3, Vec3};
use proptest::prelude::*;
use std::collections::HashMap;
use std::f64::consts::PI;

fn corners(ring: &Round) -> Vec<(Point2, Span)> {
    ring.iter().map(|(p, s)| (Point2::new(p.0, p.1), *s)).collect()
}

#[test]
fn a_region_with_arcs_sweeps_to_the_same_body_as_its_parts_by_hand() {
    let mut outline = straight(&vec![(0.0, 0.0), (1200.0, 0.0), (1200.0, 1450.0), (0.0, 1450.0)]);
    outline[2].1 = arc(600.0, 325.0, true);
    let hole = circle(600.0, 700.0, 300.0);
    let by_hand = Body::new(round_prism(&outline, std::slice::from_ref(&hole), 0.0, 90.0)).unwrap();
    // Either way round.
    let back = |r: &Round| -> Round {
        let n = r.len();
        let turned = |s: Span| match s {
            Span::Arc { center, ccw } => Span::Arc { center, ccw: !ccw },
            Span::Line => Span::Line,
            Span::Free { .. } => unreachable!("these outlines are lines and arcs"),
        };
        (0..n).map(|i| (r[n - 1 - i].0, turned(r[(2 * n - 2 - i) % n].1))).collect()
    };
    for (one, two) in [(outline.clone(), hole.clone()), (back(&outline), hole.clone()), (outline.clone(), back(&hole))]
    {
        let s = sweep(&[corners(&one), corners(&two)], &Frame::WORLD, 90.0, Tol::RESOLUTION).unwrap();
        assert_eq!(s.body.counts(), Counts { vertices: 12, edges: 18, faces: 8, holes: 2, shells: 1 });
        let (a, b) = (s.body.measures(), by_hand.measures());
        assert!((a.volume / b.volume - 1.0).abs() < 1e-14 && a.centroid.distance(b.centroid) < 1e-9);
        for (f, source) in s.sources.iter().enumerate() {
            let &Source::Side { ring, span } = source else { continue };
            match ([&one, &two][ring][span].1, s.body.face_surface(f).unwrap()) {
                (Span::Line, Surface::Plane(_)) => {}
                (Span::Arc { center, .. }, Surface::Cylinder(c)) => {
                    assert_eq!((c.axis.origin.x, c.axis.origin.y, c.hollow), (center.x, center.y, ring == 1));
                }
                other => panic!("{other:?}"),
            }
        }
    }
    // An arc whose ends lie at two distances from its centre, and a circle in one arc.
    let lame = vec![((0.0, 0.0), Span::Line), ((9.0, 0.0), arc(4.0, 0.0, true))];
    let refused = |r: &Round| sweep(&[corners(r)], &Frame::WORLD, 9.0, Tol::RESOLUTION).unwrap_err();
    assert_eq!(refused(&lame), [Fault::Arc { arc: 0 }, Fault::Arc { arc: 1 }]);
    assert!(matches!(refused(&vec![((5.0, 0.0), arc(0.0, 0.0, true))])[0], Fault::Loop { .. }));
}

/// A section, each of whose pieces must lie on its face and in the plane, and end where the next one starts.
pub fn cut(b: &Body, plane: &Plane) -> Result<Section, Unclear> {
    let s = b.section(plane)?;
    for l in &s.loops {
        let n = l.points.len();
        assert!(n > 1 && l.faces.len() == n && l.arcs.len() == n);
        for i in 0..n {
            let (p, q) = (l.points[i], l.points[(i + 1) % n]);
            assert!(p != q && plane.signed_distance(p).abs() < 3e-6);
            let middle = match &l.arcs[i] {
                None => p.lerp(q, 0.5),
                Some(CutArc::Round(a)) => {
                    // The more a plane only grazes a ball, the farther a corner a little off lies from its circle.
                    let far = match b.face_surface(l.faces[i]).unwrap() {
                        Surface::Turned(t) if let Meridian::Arc { circle, .. } = &t.meridian => {
                            3e-6 * (circle.radius / a.circle.radius).max(1.0)
                        }
                        _ => 3e-6,
                    };
                    assert!(
                        a.ends()[0].distance(p) < far && a.ends()[1].distance(q) < far,
                        "{a:?} from {p:?} to {q:?}"
                    );
                    a.middle()
                }
                // A corner a little off moves farther along it, the more it slants, and the flatter a cone lies.
                Some(CutArc::Oval(a)) => {
                    let flat = match b.face_surface(l.faces[i]).unwrap() {
                        Surface::Turned(t) if let Meridian::Line(m) = &t.meridian => m.dir.vec().y.abs(),
                        _ => 1.0,
                    };
                    let far = 3e-6 / flat * a.long.length() / a.short.length();
                    assert!(
                        a.ends()[0].distance(p) < far && a.ends()[1].distance(q) < far,
                        "{a:?} from {p:?} to {q:?}"
                    );
                    a.middle()
                }
                Some(CutArc::Bent([a, b])) => p.lerp(q, 0.5).lerp(a.lerp(*b, 0.5), 0.75),
            };
            let off = match b.face_surface(l.faces[i]).unwrap() {
                Surface::Plane(f) => f.signed_distance(middle),
                Surface::Cylinder(c) => c.axis.to_uv(middle).to_vec().length() - c.radius,
                Surface::Rising(_) => unreachable!("its body is refused"),
                Surface::Turned(t) => {
                    let l = t.axis.to_local(middle);
                    let q = Point2::new(l.x.hypot(l.y), l.z);
                    match &t.meridian {
                        Meridian::Line(m) => m.signed_distance(q),
                        Meridian::Arc { circle, .. } => q.distance(circle.center) - circle.radius,
                    }
                }
            };
            assert!(off.abs() < 3e-6 && plane.signed_distance(middle).abs() < 3e-6, "piece {i} of {l:?}");
        }
    }
    Ok(s)
}

fn sum(s: &Section) -> (usize, f64) {
    (s.loops.len(), s.area)
}

#[test]
fn the_arched_frame_cuts_as_the_fixture_says() {
    for (left, right, net) in [(110.0, 1090.0, 705_086.878_491), (100.0, 1100.0, 681_486.878_491)] {
        let b = Body::new(arched(left, right)).unwrap();
        let s = cut(&b, &Plane::new(Point3::new(0.0, 0.0, 45.0), Dir3::Z)).unwrap();
        assert!(s.loops.len() == 2 && (s.area - net).abs() < 1e-6, "{s:?}");
        let below = cut(&b, &Plane::new(Point3::new(0.0, 0.0, 45.0), -Dir3::Z)).unwrap();
        assert!(below.loops.len() == 2 && (below.area - net).abs() < 1e-6, "{below:?}");
        let crown: Vec<_> = s.loops.iter().flat_map(|l| l.arcs.iter().flatten()).collect();
        assert!(matches!(crown[..], [CutArc::Round(a)] if (a.circle.radius - 1275.0).abs() < 1e-9));
        // Upright through the crown: at 1,500 it is 2·√(1275² − 1175²) wide.
        let up = |y: f64| Plane::new(Point3::new(0.0, y, 0.0), Dir3::Y);
        let wide = 2.0 * (1275.0f64.powi(2) - 1175.0f64.powi(2)).sqrt();
        let s = cut(&b, &up(1500.0)).unwrap();
        assert!(s.loops.len() == 1 && (s.area - 90.0 * wide).abs() < 1e-8);
        // At the springing: all of the width hangs below, and as much stands above.
        for plane in [up(1450.0), up(1450.0).reversed()] {
            assert_eq!(sum(&cut(&b, &plane).unwrap()), (1, 1200.0 * 90.0));
        }
        // At the very top the plane only touches it.
        assert_eq!(sum(&cut(&b, &up(1600.0)).unwrap()), (0, 0.0));
        assert_eq!(sum(&cut(&b, &up(1600.0).reversed()).unwrap()), (0, 0.0));
    }
}

#[test]
fn a_plane_through_a_circle_s_own_corners_or_beside_it_has_one_meaning() {
    let pin = Body::new(round_prism(&circle(0.0, 0.0, 5.0), &[], 0.0, 4.0)).unwrap();
    let up = |n: Dir3, d: f64| Plane::new(Point3::ORIGIN + n * d, n);
    // The halves join at ±5 along x: a plane through both corners, and one that touches a corner.
    for n in [Dir3::Y, -Dir3::Y] {
        let (loops, area) = sum(&cut(&pin, &up(n, 0.0)).unwrap());
        assert!(loops == 1 && (area - 40.0).abs() < 1e-9);
    }
    for n in [Dir3::X, -Dir3::X, Dir3::Y, -Dir3::Y] {
        for by in [0.0, 5e-7, -5e-7, 3e-6] {
            assert_eq!(sum(&cut(&pin, &up(n, 5.0 + by)).unwrap()), (0, 0.0), "{n:?} {by}");
        }
        for by in [0.0, 5e-7, 3e-6] {
            assert_eq!(sum(&cut(&pin, &up(n, -5.0 - by)).unwrap()), (0, 0.0), "{n:?} {by}");
        }
        // Half a millionth into it, what stands on the plane is a sliver, 2·√(2 · 5 · 5e-7) wide.
        let (loops, area) = sum(&cut(&pin, &up(n, -5.0 + 5e-7)).unwrap());
        assert!(loops == 1 && (area / 4.0 - 2.0 * 5e-6f64.sqrt()).abs() < 1e-5, "{n:?} {area}");
        let (loops, area) = sum(&cut(&pin, &up(n, 4.0)).unwrap());
        assert!(loops == 1 && (area - 24.0).abs() < 1e-9);
    }
    // A plate with a hole: just above a plane that touches the hole's lowest point the plate is whole, or is not.
    let plate = straight(&rect(-9.0, -9.0, 9.0, 9.0));
    let plate = Body::new(round_prism(&plate, &[circle(0.0, 0.0, 5.0)], 0.0, 4.0)).unwrap();
    for (n, d, want) in
        [(Dir3::Y, -5.0, 2), (Dir3::Y, -5.1, 1), (Dir3::Y, 5.0, 1), (Dir3::X, -5.0, 2), (Dir3::X, 5.0, 1)]
    {
        let (loops, area) = sum(&cut(&plate, &up(n, d)).unwrap());
        assert!(loops == want && (area - 72.0).abs() < 1e-6, "{n:?} {d}: {loops} loops, {area}");
    }
}

/// A horn between two circles that touch: at its tip both arcs start out level, so their slopes cannot tell them apart.
#[test]
fn a_horn_is_cut_just_above_its_tip() {
    let right = vec![((0.0, 0.0), arc(0.0, 5.0, true)), ((5.0, 5.0), Span::Line), ((3.0, 3.0), arc(0.0, 3.0, false))];
    let left = vec![((0.0, 0.0), arc(0.0, 3.0, false)), ((-3.0, 3.0), Span::Line), ((-5.0, 5.0), arc(0.0, 5.0, true))];
    let plate = straight(&rect(-9.0, -9.0, 9.0, 9.0));
    for horn in [right, left] {
        // By itself it has no width at its tip; as a hole it parts the plate and takes nothing. At 3 up it is √21 − 3 wide.
        let wide = 21.0f64.sqrt() - 3.0;
        for (d, tip, up) in [
            (round_prism(&horn, &[], 0.0, 4.0), (0, 0.0), (1, 4.0 * wide)),
            (round_prism(&plate, std::slice::from_ref(&horn), 0.0, 4.0), (2, 72.0), (2, 72.0 - 4.0 * wide)),
        ] {
            for degrees in 0..24 {
                let turn = Transform::rotation(Point3::new(3.0, 1.0, 4.0), Dir3::Z, 15.0 * f64::from(degrees));
                let b = Body::new(moved(d.clone(), &turn)).unwrap();
                let at = |y: f64| Plane::new(turn.apply_point(Point3::new(0.0, y, 0.0)), turn.apply_dir(Dir3::Y));
                // Cut the other way its tip points into the cut, and the arcs part by their bend alone.
                let way = turn.apply_dir(Dir3::X);
                let ahead = Plane::new(turn.apply_point(Point3::ORIGIN), if horn[1].0.0 > 0.0 { way } else { -way });
                for (plane, want) in [(at(0.0), tip), (at(3.0), up), (ahead, tip)] {
                    let is = sum(&cut(&b, &plane).unwrap());
                    assert!(is.0 == want.0 && (is.1 - want.1).abs() < 1e-9, "{degrees}: {is:?} for {want:?}");
                }
            }
        }
    }
}

/// Half a millionth above a corner where the solid spreads out nearly level, the cut is already far wider than that, and
/// it is not drawn in to the corner.
#[test]
fn a_cut_near_a_corner_is_no_nearer_to_it_than_it_is() {
    let up = |y: f64| Plane::new(Point3::new(0.0, y, 0.0), Dir3::Y);
    // The circle's halves join at its lowest point.
    let low = |r: f64| vec![((0.0, -r), arc(0.0, 0.0, true)), ((0.0, r), arc(0.0, 0.0, true))];
    let wheel = Body::new(round_prism(&low(5000.0), &[], 0.0, 4.0)).unwrap();
    let wide = cut(&wheel, &up(-5000.0 + 5e-7)).unwrap().area / 4.0;
    assert!((wide - 2.0 * (2.0 * 5000.0 * 5e-7f64).sqrt()).abs() < 1e-3, "{wide}");
    let kite = straight(&vec![(0.0, 0.0), (1000.0, 1.0), (0.0, 9.0), (-1000.0, 1.0)]);
    let kite = Body::new(round_prism(&kite, &[], 0.0, 4.0)).unwrap();
    let wide = cut(&kite, &up(5e-7)).unwrap().area / 4.0;
    assert!((wide - 1e-3).abs() < 1e-9, "{wide}");
    // As far below it the plane passes the solid by, though the corner still counts as below.
    assert_eq!(sum(&cut(&kite, &up(-5e-7)).unwrap()), (0, 0.0));
    assert_eq!(sum(&cut(&wheel, &up(-5000.0 - 5e-7)).unwrap()), (0, 0.0));
}

/// A bay whose floor is an arc that begins a hair before its own top, and so never gets a resolution above its corner.
#[test]
fn an_arc_that_hardly_rises_from_its_corner_still_leaves_it_the_right_way() {
    let rise = 2e-7;
    let t = 5.0 * (1.0 - rise / 5.0f64).acos().sin();
    let bay = vec![
        ((0.0, 0.0), arc(t, rise - 5.0, false)),
        ((3.0 + t, rise - 1.0), Span::Line),
        ((9.0, 9.0), Span::Line),
        ((-9.0, 9.0), Span::Line),
    ];
    let b = Body::new(round_prism(&bay, &[], 0.0, 4.0)).unwrap();
    // The corner lies 0.9 millionths above the plane and counts as below. The solid stands to the right of the arc.
    let (loops, area) = sum(&cut(&b, &Plane::new(Point3::new(0.0, -9e-7, 0.0), Dir3::Y)).unwrap());
    let right = 3.0 + t + (6.0 - t) * 0.1;
    assert!(loops == 1 && (area / 4.0 - right).abs() < 0.01, "{loops} {area}");
}

/// The top circle lies 0.3 mm above the plane. One of its corners may be 0.5 mm off and so counts as below, and no point
/// of a level arc is the one where it goes through.
#[test]
fn a_level_arc_with_corners_of_unlike_tolerance_is_refused() {
    let mut d = round_prism(&circle(0.0, 0.0, 5.0), &[], 0.0, 4.0);
    let top = d.vertices.iter().position(|v| v.at.z == 4.0).unwrap();
    d.vertices[top].tol = Tol::new(0.5).unwrap();
    let b = Body::new(d).unwrap();
    let at = |z: f64| b.section(&Plane::new(Point3::new(0.0, 0.0, z), Dir3::Z));
    assert!(matches!(at(3.7), Err(Unclear::Corners { .. })));
    assert_eq!(at(3.0).unwrap().loops.len(), 1);
    // The same between the two ends of an upright edge, a hair above a plane that leans a hair towards them.
    let up = Dir3::new(Vec3::new(1.0, 0.0, -1e-11)).unwrap();
    let e = b.section(&Plane::new(Point3::new(4.7, 0.0, 0.0), up));
    assert!(matches!(e, Err(Unclear::Corners { .. })));
}

/// On a disc 2 km wide a plane so nearly level that the round side counts as upright to it still cuts across the rim.
#[test]
fn a_nearly_level_plane_across_a_wide_rim_cuts_what_lies_above_it() {
    let disc = Body::new(round_prism(&circle(0.0, 0.0, 1e6), &[], 0.0, 4.0)).unwrap();
    let at =
        |z: f64| disc.section(&Plane::new(Point3::new(0.0, 0.0, z), Dir3::new(Vec3::new(2e-11, 0.0, 1.0)).unwrap()));
    let (half, whole) = (at(4.0).unwrap(), at(2.0).unwrap());
    assert!(half.loops.len() == 1 && whole.loops.len() == 1);
    // It rises only twenty times a corner's tolerance over the disc, so the line lies up to a twentieth beside the middle.
    assert!((half.area / whole.area - 0.5).abs() < 0.05, "{} of {}", half.area, whole.area);
}

#[test]
fn a_turned_section_with_an_arc_has_the_same_bits_everywhere() {
    let turn = Transform::rotation(Point3::new(3.0, 1.0, 4.0), Dir3::new(Vec3::new(1.0, 2.0, 3.0)).unwrap(), 17.3);
    let b = Body::new(moved(arched(110.0, 1090.0), &turn)).unwrap();
    let plane = Plane::new(turn.apply_point(Point3::new(0.0, 1500.0, 0.0)), turn.apply_dir(Dir3::Y));
    let s = cut(&b, &plane).unwrap();
    let last = s.loops.last().unwrap().points.last().unwrap();
    let bits = [s.area, last.x, last.y, last.z].map(f64::to_bits);
    let pinned = [0x40f5_c077_4557_df69, 0x4086_5f19_adae_b14b, 0x409a_c73e_a6ae_1a2c, 0x4052_7495_546f_aa72];
    assert_eq!(bits, pinned, "{bits:#x?}");
}

/// A drawing must close: every side of a triangle is another's the other way round, to the bit. Gives its volume.
fn closed(d: &Drawing) -> f64 {
    closed_but(d, 0.0)
}

/// The same, where a triangle no higher than `thin` may look anywhere: on a round face one thinner than its bow can.
pub fn closed_but(d: &Drawing, thin: f64) -> f64 {
    let bits = |p: Point3| [p.x, p.y, p.z].map(|x| (x + 0.0).to_bits());
    let mut sides: HashMap<_, i32> = HashMap::new();
    let mut volume = 0.0;
    let o = d.faces[0].points[0];
    for f in &d.faces {
        assert_eq!(f.points.len(), f.normals.len());
        for t in &f.triangles {
            let [a, b, c] = t.map(|i| f.points[i]);
            volume += (a - o).dot((b - o).cross(c - o)) / 6.0;
            // It looks where its corners say.
            let n = (b - a).cross(c - a);
            let looks = t.iter().all(|i| n.dot(f.normals[*i].vec()) > -1e-9 * n.length());
            let longest = [b - a, c - b, a - c].iter().fold(0.0, |m, s| s.length().max(m));
            let looks = looks || n.length() <= thin * longest;
            assert!(looks, "a triangle looks away from its normals: {a:?} {b:?} {c:?}");
            for (p, q) in [(a, b), (b, c), (c, a)] {
                *sides.entry((bits(p), bits(q))).or_default() += 1;
                *sides.entry((bits(q), bits(p))).or_default() -= 1;
            }
        }
    }
    assert!(sides.values().all(|n| *n == 0), "a gap");
    volume
}

#[test]
fn round_faces_are_drawn_as_finely_as_asked_and_close() {
    let pin = Body::new(round_prism(&circle(0.0, 0.0, 5.0), &[], 0.0, 4.0)).unwrap();
    // A half turn in parts of a bow of 0.1: each 2·acos(1 − 0.02) wide at most, so eight.
    let d = pin.draw(Fineness { bow: 0.1, turn: 9.0 }).unwrap();
    let count = |k: usize| d.edges.iter().filter(|e| e.len() == k).count();
    assert_eq!((count(9), count(2), d.edges.len()), (4, 2, 6));
    for e in d.edges.iter().filter(|e| e.len() > 2) {
        let bow = |w: &[Point3]| 5.0 - Vec3::new(w[0].x + w[1].x, w[0].y + w[1].y, 0.0).length() / 2.0;
        assert!(e.windows(2).all(|w| bow(w) > 0.05 && bow(w) < 0.1));
    }
    let gon = |n: f64| 0.5 * n * 25.0 * (2.0 * PI / n).sin() * 4.0;
    assert!((closed(&d) - gon(16.0)).abs() < 1e-9);
    // By angle instead, and never without end.
    assert!((closed(&pin.draw(Fineness { bow: 9.0, turn: 0.2 }).unwrap()) - gon(32.0)).abs() < 1e-9);
    let most = pin.draw(Fineness { bow: 0.0, turn: 0.0 }).unwrap();
    assert!(most.edges.iter().all(|e| e.len() < 5_000));
    // A pipe with a wall thinner than the bow asked for: its circles, begun a quarter turn apart, stay apart.
    let quarter = |r: f64| vec![((0.0, r), arc(0.0, 0.0, true)), ((0.0, -r), arc(0.0, 0.0, true))];
    let pipe = Body::new(round_prism(&circle(0.0, 0.0, 5.0), &[quarter(4.98)], 0.0, 4.0)).unwrap();
    let v = closed(&pipe.draw(Fineness { bow: 0.5, turn: 9.0 }).unwrap());
    assert!((v / pipe.measures().volume - 1.0).abs() < 0.1, "{v}");
    // A wall far thinner than the bow, so the chords are made finer many times over.
    let (x, y) = (4.9999 * 1.0f64.cos(), 4.9999 * 1.0f64.sin());
    let aslant = vec![((x, y), arc(0.0, 0.0, true)), ((-x, -y), arc(0.0, 0.0, true))];
    let pipe = Body::new(round_prism(&circle(0.0, 0.0, 5.0), &[aslant], 0.0, 4.0)).unwrap();
    let d = pipe.draw(Fineness { bow: 0.5, turn: 9.0 }).unwrap();
    closed(&d);
    assert!(d.edges.iter().any(|e| e.len() > 100));
}

/// Two arcs one above the other are the same but for rounding, or for as much as a corner may be off. Both are drawn in as
/// many parts, on the very border between two counts too.
#[test]
fn both_rims_of_a_round_face_are_drawn_in_as_many_parts() {
    let slice = vec![((5.0, 0.0), arc(0.0, 0.0, true)), ((5.0 * 1.0f64.cos(), 5.0 * 1.0f64.sin()), Span::Line)];
    for k in 0..60 {
        let turn = Transform::rotation(
            Point3::new(3.0, 1.0, 4.0),
            Dir3::new(Vec3::new(1.0, 2.0, 3.0)).unwrap(),
            6.1 * f64::from(k),
        );
        let b = Body::new(moved(round_prism(&slice, &[], 0.0, 4.0), &turn)).unwrap();
        let d = b.draw(Fineness { bow: 9.0, turn: 0.125 }).unwrap();
        closed(&d);
        assert_eq!(d.edges.iter().map(Vec::len).max(), Some(9));
    }
    // A pin whose top is 0.4 millionths wider: a bow just between the two asks for 100 parts here and 101 there.
    let mut d = round_prism(&circle(0.0, 0.0, 5.0), &[], 0.0, 4.0);
    for v in d.vertices.iter_mut().filter(|v| v.at.z == 4.0) {
        v.at.x += 4e-7f64.copysign(v.at.x);
    }
    let bow = 2.0 * (5.0 + 2e-7) * (PI / 400.0).sin().powi(2);
    closed(&Body::new(d).unwrap().draw(Fineness { bow, turn: 9.0 }).unwrap());
}

proptest! {
    /// Any upright cut of a prism is as long as its profile's own cut by the plane's line, and any level one is its
    /// profile, wherever the body lies. Every third plane goes through a corner and every third touches an arc.
    #[test]
    fn cuts_of_a_prism_are_its_profile_s(
        radii in prop::collection::vec(2000.0..2600.0f64, 3..12), bends in bends(prop_oneof![1.5..40.0f64, -40.0..-3.0f64], Just(false)),
        r in 20.0..600.0f64, height in 10.0..900.0f64, degrees in -180.0..180.0f64, way in 0.0..6.2f64,
        at in 0.0..1.0f64, kind in 0..3usize, seed in any::<u64>(),
    ) {
        let rings = [petals(&radii, &bends), circle(150.0, -90.0, r)];
        let turn = Transform::rotation(Point3::ORIGIN, Dir3::new(Vec3::new(1.0, 2.0, 3.0)).unwrap(), degrees);
        let place = turn.then(&Transform::translation(Vec3::new(8.5e6, -8.5e6, 100.0)));
        let draft: Draft = shuffled(&moved(round_prism(&rings[0], &rings[1..], 0.0, height), &place), seed);
        let b = Body::new(draft).map_err(|f| TestCaseError::fail(format!("{f:?}")))?;
        let level = Plane::new(place.apply_point(Point3::new(0.0, 0.0, at * height)), place.apply_dir(Dir3::Z));
        let s = cut(&b, &level).map_err(|e| TestCaseError::fail(e.to_string()))?;
        let area = moments(&rings).area;
        prop_assert!(s.loops.len() == 2 && (s.area / area - 1.0).abs() < 1e-8, "{} for {area}", s.area);

        let n = Dir2::new(ludwig_math::vec::Vec2::new(way.cos(), way.sin())).unwrap();
        let all: Vec<_> = rings.iter().flatten().collect();
        let pick = all[(at * all.len() as f64) as usize % all.len()];
        let along = |x: f64, y: f64| x * n.vec().x + y * n.vec().y;
        let c = match (kind, pick.1) {
            (1, _) => along(pick.0.0, pick.0.1),
            (2, Span::Arc { center, .. }) => {
                along(center.x, center.y) - center.distance(Point2::new(pick.0.0, pick.0.1))
            }
            _ => 5000.0 * at - 2500.0,
        };
        let plane = Plane::new(
            place.apply_point(Point3::new(c * n.vec().x, c * n.vec().y, 0.0)),
            place.apply_dir(Dir3::new(Vec3::new(n.vec().x, n.vec().y, 0.0)).unwrap()),
        );
        let s = cut(&b, &plane).map_err(|e| TestCaseError::fail(e.to_string()))?;
        // The line's own crossings, a hair above the plane.
        let mut x = vec![];
        for ring in &rings {
            let (p, spans): (Vec<_>, Vec<_>) = corners(ring).into_iter().unzip();
            loop_crossings(&p, &spans, Dir2::new(n.vec().perp() * -1.0).unwrap(), c + 1e-5, &mut x);
        }
        sort_by(&mut x, f64::total_cmp);
        let long: f64 = x.chunks_exact(2).map(|w| w[1] - w[0]).sum();
        // At the top of an arc of 100 m a hair is 1.4 mm along it, on either side.
        prop_assert!((s.area - long * height).abs() < 4.0 * height, "{} for {}", s.area, long * height);
        prop_assert!(kind != 0 || (s.area - long * height).abs() < 0.1 * height);
    }

    /// However coarse, a drawing closes and holds about the body's volume.
    #[test]
    fn any_prism_draws_closed(
        radii in prop::collection::vec(2000.0..2600.0f64, 3..12), bends in bends(prop_oneof![1.5..40.0f64, -40.0..-3.0f64], Just(false)),
        r in 20.0..600.0f64, bow in 0.1..60.0f64, turn in 0.05..2.0f64, seed in any::<u64>(),
    ) {
        let rings = [petals(&radii, &bends), circle(150.0, -90.0, r)];
        let b = Body::new(shuffled(&round_prism(&rings[0], &rings[1..], 0.0, 90.0), seed)).unwrap();
        let v = closed(&b.draw(Fineness { bow, turn }).unwrap());
        let m = b.measures();
        // The most the chords can cut off: two thirds of the bow all round.
        prop_assert!((v - m.volume).abs() < bow * m.area, "{v} for {}", m.volume);
    }
}
