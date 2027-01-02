//! Bodies with arcs and cylinder faces: what they measure, and what is refused.

use crate::rig::{
    Ring, Round, arc, at, circle, facing, inside_out, moved, prism, rect, round_prism, shuffled, straight, with,
};
use ludwig_kernel::{Body, Counts, Cylinder, Draft, DraftArc, DraftFace, Fault, Part, Step, Surface};
use ludwig_math::area::{Moments, Span, loop_moments};
use ludwig_math::curve::Plane;
use ludwig_math::sorted::sort_by;
use ludwig_math::tol::Tol;
use ludwig_math::transform::{Frame, Transform};
use ludwig_math::vec::{Dir3, Point2, Point3, Vec3};
use proptest::prelude::*;
use std::f64::consts::PI;

/// The frame of `fixtures/modeling/frame-detail.json`: an arched top, 1200 wide, round an opening.
pub fn arched(left: f64, right: f64) -> Draft {
    let mut outline = straight(&vec![(0.0, 0.0), (1200.0, 0.0), (1200.0, 1450.0), (0.0, 1450.0)]);
    outline[2].1 = arc(600.0, 325.0, true);
    round_prism(&outline, &[straight(&rect(left, 200.0, right, 1380.0))], 0.0, 90.0)
}

/// Two half circles joined by straight sides that run on from them.
pub fn slot(r: f64, long: f64) -> Round {
    vec![
        ((0.0, -r), Span::Line),
        ((long, -r), arc(long, 0.0, true)),
        ((long, r), Span::Line),
        ((0.0, r), arc(0.0, 0.0, true)),
    ]
}

/// A turn about a slanting axis, then a move 8.5 km off.
fn away(degrees: f64) -> Transform {
    let turn = Transform::rotation(Point3::ORIGIN, Dir3::new(Vec3::new(1.0, 2.0, 3.0)).unwrap(), degrees);
    turn.then(&Transform::translation(Vec3::new(8.5e6, -8.5e6, 100.0)))
}

fn close(a: f64, b: f64, within: f64) {
    assert!((a - b).abs() <= within, "{a} for {b}");
}

#[test]
fn the_arched_frame_measures_as_the_fixture_says() {
    for (left, right, net, volume) in
        [(110.0, 1090.0, 705_086.878_491, 63_457_819.064_210), (100.0, 1100.0, 681_486.878_491, 61_333_819.064_210)]
    {
        let draft = arched(left, right);
        let front = facing(&draft, 0.0, 0.0, 1.0);
        let body = Body::new(draft).unwrap();
        assert_eq!(body.counts(), Counts { vertices: 16, edges: 24, faces: 10, holes: 2, shells: 1 });
        close(body.face_area(front).unwrap(), net, 1e-6);
        close(body.measures().volume, volume, 1e-4);
        // The crown's highest point is no vertex.
        let b = body.bounds();
        assert!(b.min.distance(Point3::ORIGIN) < 1e-9 && b.max.distance(Point3::new(1200.0, 1600.0, 90.0)) < 1e-9);
    }
}

#[test]
fn round_bodies_measure_by_their_formulas() {
    let measure = |d: &Draft| Body::new(d.clone()).unwrap().measures();
    let pin = measure(&round_prism(&circle(3.0, 4.0, 5.0), &[], 1.0, 8.0));
    close(pin.volume, 200.0 * PI, 1e-12);
    close(pin.area, 50.0 * PI + 80.0 * PI, 1e-12);
    assert!(pin.centroid.distance(Point3::new(3.0, 4.0, 5.0)) < 1e-14);
    // A pipe, and a plate with a hole off its middle.
    let pipe = measure(&round_prism(&circle(0.0, 0.0, 5.0), &[circle(0.0, 0.0, 4.0)], 0.0, 10.0));
    close(pipe.volume, 90.0 * PI, 1e-12);
    close(pipe.area, 18.0 * PI + 180.0 * PI, 1e-12);
    let plate = measure(&round_prism(&straight(&rect(0.0, 0.0, 10.0, 6.0)), &[circle(7.0, 3.0, 2.0)], 0.0, 4.0));
    let left = 60.0 - 4.0 * PI;
    close(plate.volume, 4.0 * left, 1e-12);
    close(plate.centroid.x, (300.0 - 28.0 * PI) / left, 1e-13);
    // Half a disc: its centre lies 4r/3π from the chord, and the round side is one face of a half turn.
    let half: Round = vec![((3.0, 0.0), arc(0.0, 0.0, true)), ((-3.0, 0.0), Span::Line)];
    let half = measure(&round_prism(&half, &[], -1.0, 2.0));
    close(half.volume, 9.0 * PI, 1e-13);
    assert!(half.centroid.distance(Point3::new(0.0, 4.0 / PI, 0.0)) < 1e-14);
    let slot = measure(&round_prism(&slot(2.0, 7.0), &[], 0.0, 3.0));
    close(slot.volume, 3.0 * (28.0 + 4.0 * PI), 1e-12);
}

/// The same bits on every target (`docs/KERNEL.md` "Determinism").
#[test]
fn a_turned_arched_frame_measures_the_same_bits_everywhere() {
    let turn = Transform::rotation(Point3::new(3.0, 1.0, 4.0), Dir3::new(Vec3::new(1.0, 2.0, 3.0)).unwrap(), 17.3);
    let m = Body::new(moved(arched(110.0, 1090.0), &turn)).unwrap().measures();
    let bits = [m.volume, m.area, m.centroid.x, m.centroid.y, m.centroid.z].map(f64::to_bits);
    let pinned = [
        0x418e_4250_d883_804f,
        0x4141_65f1_7b4f_4dd1,
        0x4079_73b9_9023_4899,
        0x408b_48f4_ad53_4ba2,
        0x403d_a555_0fa1_35cb,
    ];
    assert_eq!(bits, pinned, "{bits:#x?}");
}

#[test]
fn a_face_may_be_split_along_a_chord_or_an_arc() {
    // A pin whose top is two half discs: they lie in one plane and share both their vertices.
    let mut d = round_prism(&circle(0.0, 0.0, 5.0), &[], 0.0, 4.0);
    let top = facing(&d, 0.0, 0.0, 1.0);
    let whole = d.faces.remove(top);
    for s in whole.loops[0].clone() {
        let other = whole.loops[0].iter().find(|o| o.from != s.from).unwrap().from;
        d.faces.push(DraftFace { surface: whole.surface, loops: vec![vec![s, other.into()]] });
    }
    for seed in 0..40 {
        let body = Body::new(shuffled(&d, seed)).unwrap();
        assert_eq!(body.counts(), Counts { vertices: 4, edges: 7, faces: 5, holes: 0, shells: 1 });
        close(body.measures().volume, 100.0 * PI, 1e-12);
    }
}

#[test]
fn round_rooms_and_round_parts_side_by_side_are_solids() {
    let room = with(
        round_prism(&circle(0.0, 0.0, 9.0), &[], 0.0, 10.0),
        inside_out(round_prism(&circle(1.0, 0.0, 5.0), &[], 1.0, 8.0)),
    );
    // A box in the room, and a pin in a hole a hundredth of a millimetre wider.
    let more = with(room.clone(), prism(&rect(0.0, 0.0, 2.0, 2.0), &[], 2.0, 3.0));
    let plate = round_prism(&straight(&rect(-9.0, -9.0, 9.0, 9.0)), &[circle(0.0, 0.0, 5.01)], 0.0, 4.0);
    let fit = with(plate, round_prism(&circle(0.0, 0.0, 5.0), &[], -3.0, 9.0));
    for (d, shells) in [(room, 2), (more, 3), (fit, 2)] {
        for seed in 0..40 {
            let d = moved(shuffled(&d, seed), &away(9.7 * seed as f64));
            assert_eq!(Body::new(d).map(|b| b.counts().shells), Ok(shells), "seed {seed}");
        }
    }
}

/// A curved wall between two radii and two angles, `h` high, round a window.
fn curved_wall([inner, outer]: [f64; 2], [from, to]: [f64; 2], h: f64, window: [[f64; 2]; 2]) -> Draft {
    let mut d = Draft::default();
    let [[left, right], [sill, head]] = window;
    // Vertices by angle, height and radius.
    let (angles, heights) = ([from, to, left, right], [0.0, h, sill, head]);
    for (a, z) in [(0, 0), (1, 0), (1, 1), (0, 1), (2, 2), (3, 2), (3, 3), (2, 3)] {
        for r in [inner, outer] {
            let (x, y) = (r * f64::cos(angles[a]), r * f64::sin(angles[a]));
            d.vertices.push(crate::rig::vertex(x, y, heights[z]));
        }
    }
    // Level arcs, each from the smaller angle: wall foot, wall top, sill and head, inside and then outside.
    for [a, b] in [[0, 2], [6, 4], [8, 10], [14, 12]] {
        for side in 0..2 {
            let center = Point3::new(0.0, 0.0, d.vertices[a].at.z);
            d.arcs.push(DraftArc {
                center,
                axis: Dir3::Z,
                ends: [a + side, b + side],
                bend: ludwig_kernel::Bend::Circle,
            });
        }
    }
    let (at, arc) = (|from| Step { from, arc: None }, |from, arc| Step { from, arc: Some(arc) });
    // Round the outside and the inside, each seen from its own front.
    let ring = |v: usize, foot: usize, side: usize| {
        vec![arc(v + side, foot + side), at(v + 2 + side), arc(v + 4 + side, foot + 2 + side), at(v + 6 + side)]
    };
    let back =
        |l: Vec<Step>| -> Vec<Step> { (0..4).map(|i| Step { from: l[(4 - i) % 4].from, arc: l[3 - i].arc }).collect() };
    let round = |radius, hollow| Surface::Cylinder(Cylinder { axis: Frame::WORLD, radius, hollow });
    d.faces.push(DraftFace { surface: round(outer, false), loops: vec![ring(0, 0, 1), back(ring(8, 4, 1))] });
    d.faces.push(DraftFace { surface: round(inner, true), loops: vec![back(ring(0, 0, 0)), ring(8, 4, 0)] });
    // The ends and jambs, on upright planes through the axis; `way` looks along growing angles.
    for (a, v, w, way) in [(from, 0, 6, -1.0), (to, 2, 4, 1.0), (left, 8, 14, 1.0), (right, 10, 12, -1.0)] {
        let normal = Dir3::new(Vec3::new(-f64::sin(a), f64::cos(a), 0.0) * way).unwrap();
        let l = vec![v, v + 1, w + 1, w];
        let l = if way < 0.0 { l } else { l.into_iter().rev().collect() };
        d.faces.push(DraftFace::flat(Plane::new(d.vertices[v].at, normal), vec![l]));
    }
    // Foot, top, sill and head: level, between an arc inside and one outside.
    for (v, w, foot, up) in [(0, 2, 0, false), (6, 4, 2, true), (8, 10, 4, true), (14, 12, 6, false)] {
        let l = vec![arc(v + 1, foot + 1), at(w + 1), arc(w, foot), at(v)];
        let (normal, l) = if up { (Dir3::Z, l) } else { (-Dir3::Z, back(l)) };
        d.faces.push(DraftFace { surface: Surface::Plane(Plane::new(d.vertices[v].at, normal)), loops: vec![l] });
    }
    d
}

/// Wherever the angles start over: a wall may lie across that place, with its window on either side.
#[test]
fn a_curved_wall_round_a_window_is_a_solid_wherever_it_starts() {
    for i in 0..72 {
        let from = f64::from(i) * 5f64.to_radians();
        let wall = curved_wall([8.0, 10.0], [from, from + 5.8], 6.0, [[from + 4.9, from + 5.4], [2.0, 4.0]]);
        let body = Body::new(shuffled(&wall, i as u64)).unwrap_or_else(|f| panic!("{i}: {f:?}"));
        assert_eq!(body.counts(), Counts { vertices: 16, edges: 24, faces: 10, holes: 2, shells: 1 });
        assert_eq!(body.genus(), 1);
        close(body.measures().volume, 18.0 * (5.8 * 6.0 - 0.5 * 2.0), 1e-11);
        close(body.measures().centroid.z, 3.0, 1e-13);
        // A window past the wall's end stands beside its outline.
        let off = curved_wall([8.0, 10.0], [from, from + 3.0], 6.0, [[from + 3.5, from + 4.0], [2.0, 4.0]]);
        let got = Body::new(shuffled(&off, i as u64)).unwrap_err();
        assert!(got.len() == 2 && got.iter().all(|f| matches!(f, Fault::Astray { ring: 1, .. })), "{i}: {got:?}");
    }
}

/// The first ray cast to tell what lies in what goes through the rim of the pin round the box, where rounding would
/// decide whether it meets the side, the top, both or neither.
#[test]
fn a_ray_through_a_rim_is_not_believed() {
    let (h, turn): (f64, f64) = (39.0 / 40.0, 0.3);
    let slope = (1.0 - h * h).sqrt() / h;
    let rim = Point2::new(8.0 * slope * turn.cos(), 8.0 * slope * turn.sin());
    let small = prism(&rect(0.0, 0.0, 0.5, 0.5), &[], 0.0, 0.5);
    for i in 0..200 {
        let c = Point2::new(-3.0 + 0.01 * f64::from(i), 2.0 - 0.02 * f64::from(i));
        let pin = round_prism(&circle(c.x, c.y, c.distance(rim)), &[], -9.0, 17.0);
        assert_eq!(Body::new(with(pin.clone(), inside_out(small.clone()))).map(|b| b.counts().shells), Ok(2), "{i}");
        assert_eq!(Body::new(with(pin, small.clone())), Err(vec![Fault::InsideOut { face: 4 }]), "{i}");
    }
}

/// What `damage` makes of a draft is refused for exactly the reasons it names, in every order of the draft.
fn refused(what: &str, sound: &Draft, damage: impl Fn(&mut Draft) -> Vec<Fault>) {
    for seed in 0..40 {
        let mut d = shuffled(sound, seed);
        Body::new(d.clone()).unwrap_or_else(|f| panic!("{what}: sound before the damage, seed {seed}: {f:?}"));
        let mut want = damage(&mut d);
        let mut got = Body::new(d).expect_err(what);
        sort_by(&mut want, |a, b| format!("{a:?}").cmp(&format!("{b:?}")));
        sort_by(&mut got, |a, b| format!("{a:?}").cmp(&format!("{b:?}")));
        assert_eq!(got, want, "{what}, seed {seed}");
    }
}

/// The arc whose centre is nearest to a place, and the face of its cylinder.
fn bend(d: &Draft, x: f64, y: f64, z: f64) -> (usize, usize) {
    let far = |a: &usize| d.arcs[*a].center.distance(Point3::new(x, y, z));
    let all: Vec<usize> = (0..d.arcs.len()).collect();
    let a = *all.iter().min_by(|a, b| far(a).total_cmp(&far(b))).unwrap();
    let round =
        |f: &DraftFace| matches!(f.surface, Surface::Cylinder(_)) && f.loops[0].iter().any(|s| s.arc == Some(a));
    (a, d.faces.iter().position(round).unwrap())
}

#[test]
fn an_arc_that_does_not_fit_its_vertices_is_named() {
    let frame = arched(110.0, 1090.0);
    refused("a centre too low for one end", &frame, |d| {
        let (arc, _) = bend(d, 600.0, 325.0, 90.0);
        d.arcs[arc].center.x += 0.01;
        vec![Fault::Arc { arc }]
    });
    refused("a centre out of level", &frame, |d| {
        let (arc, _) = bend(d, 600.0, 325.0, 90.0);
        d.arcs[arc].center.z += 0.01;
        vec![Fault::Arc { arc }]
    });
    refused("the ends of another edge", &frame, |d| {
        let (arc, _) = bend(d, 600.0, 325.0, 90.0);
        d.arcs[arc].ends = [at(d, 0.0, 0.0, 0.0), at(d, 1200.0, 0.0, 0.0)];
        vec![Fault::Arc { arc }]
    });
    refused("an end that does not exist", &frame, |d| {
        let (arc, _) = bend(d, 600.0, 325.0, 90.0);
        d.arcs[arc].ends[1] = 99;
        vec![Fault::Arc { arc }]
    });
    refused("an arc nobody uses", &frame, |d| {
        d.arcs.push(d.arcs[0].clone());
        vec![Fault::Arc { arc: 2 }]
    });
    refused("an arc that does not exist, and two edges that are one", &frame, |d| {
        let n = d.faces.len();
        let surface = d.faces[facing(d, 0.0, 0.0, 1.0)].surface;
        let [from, to] = d.arcs[0].ends;
        let step = |from, arc| Step { from, arc: Some(arc) };
        d.faces.push(DraftFace { surface, loops: vec![vec![step(0, 9), 1.into(), 2.into()]] });
        d.faces.push(DraftFace { surface, loops: vec![vec![step(from, 0), step(to, 0)]] });
        vec![Fault::Loop { face: n, ring: 0 }, Fault::Loop { face: n + 1, ring: 0 }]
    });
}

#[test]
fn edges_off_their_cylinder_are_named_and_so_is_a_face_right_round_one() {
    refused("a cylinder too wide", &arched(110.0, 1090.0), |d| {
        let (_, face) = bend(d, 600.0, 325.0, 90.0);
        let Surface::Cylinder(c) = &mut d.faces[face].surface else { unreachable!() };
        c.radius += 0.5;
        let on: Vec<usize> = d.faces[face].loops[0].iter().map(|s| s.from).collect();
        // The distance is the same to the last digits only.
        let got = Body::new(d.clone()).unwrap_err();
        let by = |v: usize| {
            got.iter().find_map(|f| match f {
                Fault::Off { part, by, .. } if *part == Part::Vertex(v) && (by - 0.5).abs() < 1e-9 => Some(*by),
                _ => None,
            })
        };
        on.iter().map(|v| Fault::Off { part: Part::Vertex(*v), face, by: by(*v).unwrap() }).collect()
    });
    // The crown's side drawn on a plane: its ends lie on it and its arcs do not.
    let mut d = arched(110.0, 1090.0);
    let (_, face) = bend(&d, 600.0, 325.0, 90.0);
    d.faces[face].surface = Surface::Plane(Plane::new(Point3::new(0.0, 1450.0, 0.0), Dir3::Y));
    let off = Body::new(d).unwrap_err();
    assert!(
        matches!(off[..], [Fault::Off { part: Part::Arc(_), by, .. }, Fault::Off { part: Part::Arc(_), .. }] if (by - 150.0).abs() < 1e-9),
        "{off:?}"
    );
    // The crown's arcs flatter than its side.
    let mut d = arched(110.0, 1090.0);
    let (_, face) = bend(&d, 600.0, 325.0, 90.0);
    d.arcs.iter_mut().for_each(|a| a.center.y = 200.0);
    let off = Body::new(d).unwrap_err();
    let arcs = |f: &Fault| matches!(f, Fault::Off { part: Part::Arc(_), face: g, .. } if *g == face);
    assert!(off.len() == 2 && off.iter().all(arcs), "{off:?}");
    // A pin with one side, all the way round: two loops, neither with an inside.
    let mut d = round_prism(&circle(0.0, 0.0, 5.0), &[], 0.0, 4.0);
    let sides: Vec<usize> = (0..4).filter(|f| matches!(d.faces[*f].surface, Surface::Cylinder(_))).collect();
    let ring = |cap: usize| {
        let l = &d.faces[cap].loops[0];
        [Step { from: l[1].from, arc: l[0].arc }, Step { from: l[0].from, arc: l[1].arc }].to_vec()
    };
    let loops = vec![ring(facing(&d, 0.0, 0.0, -1.0)), ring(facing(&d, 0.0, 0.0, 1.0))];
    d.faces[sides[0]].loops = loops;
    d.faces.remove(sides[1]);
    let round = |ring| Fault::Round { face: sides[0], ring };
    assert_eq!(Body::new(d), Err(vec![round(0), round(1)]));
    // A ribbon that climbs as it goes round and passes above its own start, as a skin with two sides.
    let ribbon = [(0.0, 0.0), (3.0, 0.0), (3.0, 2.0), (7.0, 2.0), (7.0, 3.0), (2.0, 3.0), (2.0, 1.0), (0.0, 1.0)];
    let mut d = Draft::default();
    d.vertices.extend(ribbon.map(|(a, z)| crate::rig::vertex(5.0 * f64::cos(a), 5.0 * f64::sin(a), z)));
    for (i, axis) in [(0, Dir3::Z), (2, Dir3::Z), (4, -Dir3::Z), (6, -Dir3::Z)] {
        d.arcs.push(DraftArc {
            center: Point3::new(0.0, 0.0, ribbon[i].1),
            axis,
            ends: [i, i + 1],
            bend: ludwig_kernel::Bend::Circle,
        });
    }
    let front = (0..8).map(|i| Step { from: i, arc: (i % 2 == 0).then_some(i / 2) }).collect();
    let surface = Surface::Cylinder(Cylinder { axis: Frame::WORLD, radius: 5.0, hollow: false });
    d.faces.push(DraftFace { surface, loops: vec![front] });
    d.faces.push(inside_out(d.clone()).faces.remove(0));
    assert_eq!(Body::new(d), Err([0, 1].map(|face| Fault::Round { face, ring: 0 }).to_vec()));
}

/// Two pipes whose axes pass each other may meet in a loop on their sides that no edge finds.
#[test]
fn two_cylinders_that_meet_at_an_angle_are_found_and_named() {
    let pin = |by: &Transform| moved(round_prism(&circle(0.0, 0.0, 5.0), &[], -40.0, 80.0), by);
    // Lying across the first, its side towards it and its edges above and below.
    let turn = Transform::rotation(Point3::ORIGIN, Dir3::Y, 90.0);
    let lying = |y| turn.then(&Transform::translation(Vec3::new(0.0, y, 0.0)));
    let upright = pin(&Transform::translation(Vec3::ZERO));
    for seed in 0..40 {
        // A tenth of a millimetre into it; and so near to touching it that the check cannot know which.
        for (far, known) in [(9.9, true), (10.000_001, false)] {
            let got = Body::new(shuffled(&with(upright.clone(), pin(&lying(far))), seed)).unwrap_err();
            let faces = |f: &Fault| match f {
                Fault::Meet { a: Part::Face(_), b: Part::Face(_) } => known,
                Fault::Unjudged { a: Part::Face(_), b: Part::Face(_) } => !known,
                _ => false,
            };
            assert!(!got.is_empty() && got.iter().all(faces), "{far}: {got:?}");
        }
        // Its end beside the first, a quarter of a millimetre off: a plane goes between them. Less far out it runs into the
        // first, and the arc of that end meets it.
        let beside = |y| pin(&turn.then(&Transform::translation(Vec3::new(43.0, y, 0.0))));
        assert_eq!(Body::new(shuffled(&with(upright.clone(), beside(9.3)), seed)).unwrap().counts().shells, 2);
        let got = Body::new(shuffled(&with(upright.clone(), beside(8.9)), seed)).unwrap_err();
        assert!(
            !got.is_empty() && got.iter().all(|f| matches!(f, Fault::Meet { a: Part::Arc(_), b: Part::Face(_) })),
            "{got:?}"
        );
        // A little farther off nothing is near.
        let d = shuffled(&with(upright.clone(), pin(&lying(10.1))), seed);
        assert_eq!(Body::new(d).unwrap().counts().shells, 2);
    }
}

#[test]
fn a_cylinder_that_looks_the_wrong_way_is_named() {
    refused("a hollow crown", &arched(110.0, 1090.0), |d| {
        let (_, face) = bend(d, 600.0, 325.0, 90.0);
        let Surface::Cylinder(c) = &mut d.faces[face].surface else { unreachable!() };
        c.hollow = true;
        vec![Fault::Turned { face, ring: 0 }]
    });
    let pin = inside_out(round_prism(&circle(0.0, 0.0, 5.0), &[], 0.0, 4.0));
    assert_eq!(Body::new(pin), Err(vec![Fault::InsideOut { face: 0 }]));
}

/// The box from (−4, −3, −2) to (4, 3, 2).
fn block() -> Draft {
    prism(&rect(-4.0, -3.0, 4.0, 3.0), &[], -2.0, 4.0)
}

/// How far a pin (its axis from the origin up by `h`, then placed) and [`block`] are apart: from one to the other and
/// back until it settles, which finds the nearest points of two convex bodies.
fn gap(place: &Transform, r: f64, h: f64) -> f64 {
    let back = place.inverse();
    let mut p = place.apply_point(Point3::new(0.0, 0.0, 0.5 * h));
    let mut d = f64::INFINITY;
    for _ in 0..20_000 {
        let q = Point3::new(p.x.clamp(-4.0, 4.0), p.y.clamp(-3.0, 3.0), p.z.clamp(-2.0, 2.0));
        let l = back.apply_point(q);
        let k = (r / l.x.hypot(l.y)).min(1.0);
        p = place.apply_point(Point3::new(l.x * k, l.y * k, l.z.clamp(0.0, h)));
        let now = p.distance(q);
        if now < 1e-9 || d - now < 1e-13 {
            return now;
        }
        d = now;
    }
    d
}

/// How far the point of [`block`] that lies deepest in the pin is from its skin, below zero when it is inside. [`gap`]
/// closes too slowly on shapes that barely meet; this halves in on them, one axis within the other.
fn deepest(place: &Transform, r: f64, h: f64) -> f64 {
    fn least(half: f64, f: &dyn Fn(f64) -> f64) -> f64 {
        let (mut a, mut b) = (-half, half);
        for _ in 0..48 {
            let (p, q) = (a + (b - a) / 3.0, b - (b - a) / 3.0);
            if f(p) < f(q) { b = q } else { a = p }
        }
        f(0.5 * (a + b))
    }
    let back = place.inverse();
    let out = |x: f64, y: f64, z: f64| {
        let l = back.apply_point(Point3::new(x, y, z));
        (l.x.hypot(l.y) - r).max(-l.z).max(l.z - h)
    };
    least(4.0, &|x| least(3.0, &|y| least(2.0, &|z| out(x, y, z))))
}

/// Whether the pin lies in the block, or the block in the pin.
fn nested(place: &Transform, r: f64, h: f64) -> bool {
    let reach = |n: Vec3| {
        let (z, o) =
            (place.apply_vec(Vec3::new(0.0, 0.0, 1.0)).dot(n), place.apply_point(Point3::ORIGIN).to_vec().dot(n));
        o.abs().max((o + h * z).abs()) + r * (1.0 - z * z).max(0.0).sqrt()
    };
    let [x, y, z] = [Dir3::X, Dir3::Y, Dir3::Z].map(|n| reach(n.vec()));
    let back = place.inverse();
    let within = |v: Point3| {
        let l = back.apply_point(v);
        l.x.hypot(l.y) < r && l.z > 0.0 && l.z < h
    };
    x < 4.0 && y < 3.0 && z < 2.0 || block().vertices.iter().all(|v| within(v.at))
}

/// How a side bends: its centre beside the chord's middle by so many half chords, to the left when positive, and
/// whether it takes the long way round. A straight side has none.
pub type Bend = Option<(f64, bool)>;

pub fn bends(by: impl Strategy<Value = f64>, long: impl Strategy<Value = bool>) -> impl Strategy<Value = Vec<Bend>> {
    prop::collection::vec(prop::option::of((by, long)), 6)
}

/// A ring round the origin with bent sides.
pub fn petals(radii: &[f64], bends: &[Bend]) -> Round {
    let ring: Ring = crate::rig::star(radii);
    let n = ring.len();
    let bent = |i: usize| {
        let (a, b) = (ring[i], ring[(i + 1) % n]);
        let Some((k, long)) = bends[i % bends.len()] else { return Span::Line };
        let (dx, dy) = (0.5 * (b.0 - a.0), 0.5 * (b.1 - a.1));
        arc(a.0 + dx - k * dy, a.1 + dy + k * dx, (k > 0.0) != long)
    };
    (0..n).map(|i| (ring[i], bent(i))).collect()
}

pub fn moments(rings: &[Round]) -> Moments {
    let one = |r: &Round| {
        let p: Vec<Point2> = r.iter().map(|p| Point2::new(p.0.0, p.0.1)).collect();
        let m = loop_moments(&p, &r.iter().map(|p| p.1).collect::<Vec<_>>(), Tol::RESOLUTION).unwrap();
        // Outlines count, and holes take away, whichever way they run.
        if m.area < 0.0 { Moments { area: -m.area, moment: m.moment * -1.0, ..m } } else { m }
    };
    let hole = one(&rings[1]);
    one(&rings[0]) + Moments { area: -hole.area, moment: hole.moment * -1.0, ..hole }
}

/// How far from a corner the lines or circles of its two sides meet again. Beside the corner their pieces are too long to tell.
fn again(ring: &Round, i: usize) -> f64 {
    let n = ring.len();
    let p = |i: usize| Point2::new(ring[i % n].0.0, ring[i % n].0.1);
    let (at, sides) = (p(i), [(ring[(i + n - 1) % n].1, p(i + n - 1)), (ring[i].1, p(i + 1))]);
    // The corner's mirror image in the line through both centres, or square to a straight side through the one.
    let axis = match sides {
        [(Span::Arc { center: a, .. }, _), (Span::Arc { center: b, .. }, _)] => b - a,
        [(Span::Arc { .. }, _), (Span::Line, end)] | [(Span::Line, end), (Span::Arc { .. }, _)] => (end - at).perp(),
        _ => return f64::INFINITY,
    };
    let center = sides.iter().find_map(|(s, _)| if let Span::Arc { center, .. } = s { Some(*center) } else { None });
    2.0 * (at - center.unwrap()).cross(axis).abs() / axis.length()
}

/// A ring as short straight pieces, each with the side it belongs to.
fn pieces(ring: &Round) -> Vec<(usize, [Point2; 2])> {
    let n = ring.len();
    let p = |i: usize| Point2::new(ring[i % n].0.0, ring[i % n].0.1);
    let mut all = vec![];
    for (i, corner) in ring.iter().enumerate() {
        let (a, b) = (p(i), p(i + 1));
        let place: Box<dyn Fn(f64) -> Point2> = match corner.1 {
            Span::Line => Box::new(move |t| a.lerp(b, t)),
            Span::Free { .. } => unreachable!("these outlines are lines and arcs"),
            Span::Arc { center: c, ccw } => {
                let from = (a.y - c.y).atan2(a.x - c.x);
                let turn = ((b.y - c.y).atan2(b.x - c.x) - from).rem_euclid(2.0 * PI);
                let (turn, r) = (if ccw { turn } else { turn - 2.0 * PI }, a.distance(c));
                Box::new(move |t| Point2::new(c.x + r * (from + t * turn).cos(), c.y + r * (from + t * turn).sin()))
            }
        };
        let cuts = 120;
        let at = |k: i32| place(f64::from(k) / f64::from(cuts));
        let pair = |k| (i, [if k == 0 { a } else { at(k) }, if k + 1 == cuts { b } else { at(k + 1) }]);
        all.extend((0..cuts).map(pair));
    }
    all
}

/// How two straight pieces meet: whether they plainly cross, and how far apart they are, `near` at the most.
fn meeting([a, b]: [Point2; 2], [c, d]: [Point2; 2], near: f64) -> (bool, f64) {
    // Nothing to gain from a pair that is farther apart than the nearest so far.
    if a.distance(c) - a.distance(b) - c.distance(d) > near {
        return (false, near);
    }
    let (u, v) = (b - a, d - c);
    let across = u.cross(v);
    let (s, t) = ((c - a).cross(v) / across, (c - a).cross(u) / across);
    let crosses = (0.0..=1.0).contains(&s) && (0.0..=1.0).contains(&t);
    let far = |p: Point2, q: Point2, r: Point2| {
        let e = r - q;
        p.distance(q + e * ((p - q).dot(e) / e.length_squared()).clamp(0.0, 1.0))
    };
    let ends = far(a, c, d).min(far(b, c, d)).min(far(c, a, b)).min(far(d, a, b));
    (crosses && across.abs() > 0.05 * u.length() * v.length(), if crosses { 0.0 } else { ends.min(near) })
}

proptest! {
    /// Any prism of lines and arcs with a round opening, turned anywhere in model space and listed in any order, is one
    /// solid, and measures as its flat profile says.
    #[test]
    fn a_turned_prism_of_lines_and_arcs_is_a_solid(
        radii in prop::collection::vec(2000.0..2600.0f64, 3..12), bends in bends(prop_oneof![1.5..40.0f64, -40.0..-3.0f64], Just(false)),
        r in 20.0..600.0f64, height in 10.0..9000.0f64, degrees in -180.0..180.0f64, seed in any::<u64>(),
    ) {
        let rings = [petals(&radii, &bends), circle(150.0, -90.0, r)];
        let place = away(degrees);
        let draft = shuffled(&moved(round_prism(&rings[0], &rings[1..], 0.0, height), &place), seed);
        let body = Body::new(draft).map_err(|f| TestCaseError::fail(format!("{f:?}")))?;
        prop_assert_eq!((body.counts().shells, body.genus()), (1, 1));
        let (m, flat) = (body.measures(), moments(&rings));
        prop_assert!((m.volume / (flat.area * height) - 1.0).abs() < 1e-8, "{} for {}", m.volume, flat.area * height);
        let c = flat.centroid().unwrap();
        prop_assert!(m.centroid.distance(place.apply_point(Point3::new(c.x, c.y, 0.5 * height))) < 1e-3);
    }

    /// A pin and a box anywhere: the check finds them apart, one in the other or running into each other, as going from
    /// one to the other and back says.
    #[test]
    fn a_pin_and_a_box_meet_exactly_when_nothing_parts_them(
        r in 0.2..6.0f64, h in 0.2..12.0f64, axis in (-1.0..1.0f64, -1.0..1.0f64, 0.1..1.0f64),
        degrees in prop_oneof![-180.0..180.0f64, Just(0.0), Just(90.0)], to in (-9.0..9.0f64, -9.0..9.0f64, -9.0..9.0f64),
        seed in any::<u64>(),
    ) {
        let turn = Transform::rotation(Point3::ORIGIN, Dir3::new(Vec3::new(axis.0, axis.1, axis.2)).unwrap(), degrees);
        let place = turn.then(&Transform::translation(Vec3::new(to.0, to.1, to.2)));
        let mut apart = gap(&place, r, h);
        if (1e-9..0.1).contains(&apart) {
            apart = deepest(&place, r, h);
            prop_assume!(apart.abs() > 1e-6);
        }
        let inside = nested(&place, r, h);
        let pin = moved(round_prism(&circle(0.0, 0.0, r), &[], 0.0, h), &place);
        match Body::new(shuffled(&with(block(), pin), seed)) {
            Ok(b) => prop_assert!(apart > 0.0 && b.counts().shells == 2, "{apart}"),
            Err(f) if inside => prop_assert!(matches!(f[..], [Fault::InsideOut { .. }]), "{f:?}"),
            Err(f) => prop_assert!(apart < 1e-9 && f.iter().all(|f| matches!(f, Fault::Meet { .. })), "{apart} {f:?}"),
        }
    }

    /// A profile whose arcs bulge so far that its sides may cross: refused when pieces of its sides cross, and only when
    /// some come close.
    #[test]
    fn a_profile_is_refused_exactly_when_its_sides_meet(
        radii in prop::collection::vec(700.0..2600.0f64, 3..7), bends in bends(prop_oneof![0.05..2.0f64, -2.0..-0.05f64], any::<bool>()), height in 10.0..900.0f64, seed in any::<u64>(),
    ) {
        let ring = petals(&radii, &bends);
        let all = pieces(&ring);
        let (mut crosses, mut near) = (false, f64::INFINITY);
        for (k, (i, s)) in all.iter().enumerate() {
            for (_, t) in all[k + 1..].iter().filter(|o| o.0 != *i) {
                // Two sides touch at the corner they share.
                if s[1] != t[0] && t[1] != s[0] {
                    let (cross, nearer) = meeting(*s, *t, near);
                    // Beside a corner a curve may pass on one side and its pieces on the other.
                    let clear = ring.iter().all(|c| s[0].distance(Point2::new(c.0.0, c.0.1)) > 60.0);
                    (crosses, near) = (crosses || cross && clear, nearer);
                }
            }
        }
        if (0..ring.len()).any(|i| again(&ring, i) < 100.0) {
            near = 0.0;
        }
        match Body::new(shuffled(&round_prism(&ring, &[], 0.0, height), seed)) {
            Ok(_) => prop_assert!(!crosses),
            Err(f) => prop_assert!(near < 5.0 && f.iter().all(|f| matches!(f, Fault::Meet { .. })), "{near} {f:?}"),
        }
    }

    /// Two upright bodies of lines and arcs beside, in or over one another.
    #[test]
    fn two_upright_bodies_meet_exactly_when_their_profiles_and_heights_do(
        radii in prop::collection::vec(200.0..260.0f64, 4..9), bends in bends(prop_oneof![1.5..9.0f64, -9.0..-3.0f64], Just(false)),
        size in 0.05..2.0f64, to in (-600.0..600.0f64, -600.0..600.0f64), z in prop_oneof![Just(0.0), Just(100.0), -150.0..150.0f64], seed in any::<u64>(),
    ) {
        let one = petals(&radii, &bends);
        let place = |p: (f64, f64)| (p.0 * size + to.0, p.1 * size + to.1);
        let two: Round = petals(&radii, &bends).into_iter().map(|(p, s)| (place(p), match s {
            Span::Line => Span::Line,
            Span::Free { .. } => unreachable!("these outlines are lines and arcs"),
            Span::Arc { center, ccw } => { let c = place((center.x, center.y)); arc(c.0, c.1, ccw) }
        })).collect();
        let (a, b) = (pieces(&one), pieces(&two));
        let pairs = a.iter().flat_map(|s| b.iter().map(move |t| (s.1, t.1)));
        let near = pairs.fold(f64::INFINITY, |near, (s, t)| meeting(s, t, near).1);
        prop_assume!(near == 0.0 || near > 0.02);
        // Both rings go round their own middle, and no other ring that meets neither.
        let holds = |ring: &[(usize, [Point2; 2])], p: Point2| {
            let rises = |s: &&(usize, [Point2; 2])| {
                let [a, b] = s.1;
                (a.y > p.y) != (b.y > p.y) && a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) > p.x
            };
            ring.iter().filter(rises).count() % 2 == 1
        };
        let (within, round) = (holds(&a, b[0].1[0]), holds(&b, a[0].1[0]));
        let level = z.abs() <= 100.0;
        let pair = with(round_prism(&one, &[], 0.0, 100.0), round_prism(&two, &[], z, 100.0));
        match Body::new(shuffled(&pair, seed)) {
            Ok(b) => prop_assert!(b.counts().shells == 2 && !(level && (near == 0.0 || within || round)), "{near} {within} {round}"),
            Err(f) => prop_assert!(level && (near == 0.0 || within || round) && f.iter().all(|f| matches!(f, Fault::Meet { .. })), "{near} {within} {round} {f:?}"),
        }
    }
}

/// The flat side of a half-round bar goes through the round side's axis. Turned, it does so but for rounding, and then
/// the line the two would meet in is the other edge they share.
#[test]
fn a_half_round_bar_is_sound_however_it_lies() {
    let half = vec![((5.0, 0.0), arc(0.0, 0.0, true)), ((-5.0, 0.0), Span::Line)];
    let axis = Dir3::new(Vec3::new(1.0, 2.0, 3.0)).unwrap();
    for k in 0..200 {
        let turn = Transform::rotation(Point3::new(3.0, 1.0, 4.0), axis, 1.83 * f64::from(k));
        let b = Body::new(moved(round_prism(&half, &[], 0.0, 4.0), &turn)).unwrap_or_else(|e| panic!("{k}: {e:?}"));
        assert!((b.measures().volume - 50.0 * PI).abs() < 1e-6);
    }
}
