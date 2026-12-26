//! Outlines turned about a line while they rise: ramps, rails and springs. The rise moves each upright slice as a
//! whole, so what they measure is known from the turn without it.

use crate::rig::{Round, arc, circle, prism, rect, straight, vertex, with};
use crate::turns::{about_y, closed, ring};
use ludwig_kernel::{
    Bend, Body, Cylinder, Draft, DraftArc, DraftFace, Ease, Fault, Fineness, Join, Meridian, Part, Refusal, Rising,
    Source, Step, Surface, Sweep, Turned, Unclear, Uneased, Unmoved, Unseen, Unturned, join, seen, step, wind,
};
use ludwig_math::curve::{Line2, Plane};
use ludwig_math::tol::Tol;
use ludwig_math::transform::{Frame, Transform};
use ludwig_math::vec::{Dir2, Dir3, Point2, Point3, Vec3};
use proptest::prelude::*;
use std::f64::consts::{PI, TAU};

const T: Tol = Tol::RESOLUTION;

/// The rings wound about the upright through the origin: their x is the way out of it and their y the height.
fn about_z(rings: &[Round], angle: f64, climb: f64) -> Result<Sweep, Unturned> {
    let rings: Vec<_> = rings.iter().map(ring).collect();
    let frame = Frame::new(Point3::ORIGIN, -Dir3::Y, Some(Dir3::X));
    wind(&rings, &frame, [Point2::ORIGIN, Point2::new(0.0, 1.0)], angle, climb, T)
}

fn close(a: f64, b: f64, within: f64) {
    assert!((a - b).abs() <= within * b.abs().max(1.0), "{a} for {b}");
}

fn ramp() -> Round {
    straight(&rect(1000.0, 0.0, 2200.0, 200.0))
}

/// A quarter of a ramp from 1 m to 2.2 m out of the axis and 200 mm high, rising by `climb` a radian, written down by
/// hand.
fn quarter(climb: f64) -> Draft {
    let up = climb * PI / 2.0;
    let corners = [(1000.0, 0.0), (2200.0, 0.0), (2200.0, 200.0), (1000.0, 200.0)];
    let start = corners.map(|(out, z)| vertex(out, 0.0, z));
    let end = corners.map(|(out, z)| vertex(0.0, out, z + up));
    let arcs = (0..4).map(|i| DraftArc {
        center: Point3::ORIGIN,
        axis: Dir3::Z,
        ends: [i, i + 4],
        bend: Bend::Helix { climb },
    });
    let axis = Frame::new(Point3::ORIGIN, Dir3::Z, Some(Dir3::X));
    let level = |z: f64, dir: Dir2| {
        let of = Turned { axis, meridian: Meridian::Line(Line2 { origin: Point2::new(0.0, z), dir }) };
        Surface::Rising(Rising { of, climb })
    };
    let side = |radius: f64, hollow: bool| Surface::Cylinder(Cylinder { axis, radius, hollow });
    let step = |from: usize, arc: Option<usize>| Step { from, arc };
    // Up along the helix of one corner and back along that of the next, as seen from outside.
    let round =
        |a: usize, b: usize| vec![vec![step(a, Some(a)), step(a + 4, None), step(b + 4, Some(b)), step(b, None)]];
    let mut faces = vec![
        DraftFace { surface: level(0.0, Dir2::X), loops: round(0, 1) },
        DraftFace { surface: side(2200.0, false), loops: round(1, 2) },
        DraftFace { surface: level(200.0, -Dir2::X), loops: round(2, 3) },
        DraftFace { surface: side(1000.0, true), loops: round(3, 0) },
    ];
    faces.push(DraftFace::flat(Plane::new(Point3::ORIGIN, -Dir3::Y), vec![vec![0, 1, 2, 3]]));
    faces.push(DraftFace::flat(Plane::new(Point3::ORIGIN, -Dir3::X), vec![vec![7, 6, 5, 4]]));
    Draft { vertices: start.into_iter().chain(end).collect(), arcs: arcs.collect(), faces }
}

/// The box from one corner to the other.
fn block(low: (f64, f64, f64), high: (f64, f64, f64)) -> Draft {
    prism(&rect(low.0, low.1, high.0, high.1), &[], low.2, high.2 - low.2)
}

#[test]
fn a_ramp_written_by_hand_is_the_one_that_is_wound() {
    let body = Body::new(quarter(300.0)).unwrap();
    let wound = about_z(&[ramp()], PI / 2.0, 300.0).unwrap().body;
    let (one, two) = (body.measures(), wound.measures());
    close(one.volume, two.volume, 1e-12);
    close(one.area, two.area, 1e-12);
    assert!(one.centroid.distance(two.centroid) < 1e-9);
}

#[test]
fn an_edge_or_a_face_that_climbs_otherwise_is_found() {
    let refused = |damage: &dyn Fn(&mut Draft)| {
        let mut d = quarter(300.0);
        damage(&mut d);
        Body::new(d).unwrap_err()
    };
    // The helix of the outer lower corner goes higher than its end lies.
    let all = refused(&|d| d.arcs[1].bend = Bend::Helix { climb: 301.0 });
    assert!(all.iter().any(|f| matches!(f, Fault::Arc { arc: 1 } | Fault::Off { part: Part::Arc(1), .. })), "{all:?}");
    // The top climbs faster than its edges, by 1 mm a radian: at its far corners by half a turn's quarter.
    let all = refused(&|d| {
        let Surface::Rising(r) = &mut d.faces[2].surface else { panic!("the top") };
        r.climb += 1.0;
    });
    let by = |f: &Fault| matches!(f, Fault::Off { face: 2, by, .. } if (0.1..=PI / 2.0).contains(by));
    assert!(!all.is_empty() && all.iter().all(by), "{all:?}");
    // It looks the other way.
    let all = refused(&|d| {
        let Surface::Rising(r) = &mut d.faces[2].surface else { panic!("the top") };
        r.of.meridian = Meridian::Line(Line2 { origin: Point2::new(0.0, 200.0), dir: Dir2::X });
    });
    assert_eq!(all, vec![Fault::Turned { face: 2, ring: 0 }]);
}

#[test]
fn what_stands_in_a_ramp_meets_it_and_what_stands_clear_does_not() {
    let ramp = || quarter(300.0);
    // Through both its faces; from below into it; with one corner through its top.
    for (low, high) in [
        ((1100.0, 1100.0, -50.0), (1200.0, 1200.0, 900.0)),
        ((1100.0, 1100.0, -50.0), (1200.0, 1200.0, 300.0)),
        ((1100.0, 1100.0, 420.0), (1200.0, 1200.0, 900.0)),
    ] {
        let all = Body::new(with(ramp(), block(low, high))).unwrap_err();
        assert!(all.iter().all(|f| matches!(f, Fault::Meet { .. } | Fault::Unjudged { .. })), "{all:?}");
    }
    // Beside it, within its turn, and over all of it.
    for (low, high) in [
        ((1700.0, 1700.0, 0.0), (1800.0, 1800.0, 900.0)),
        ((400.0, 400.0, 0.0), (500.0, 500.0, 900.0)),
        ((1100.0, 1100.0, 700.0), (1200.0, 1200.0, 900.0)),
    ] {
        let both = Body::new(with(ramp(), block(low, high))).unwrap_or_else(|f| panic!("{low:?}: {f:?}"));
        assert_eq!(both.solids(), 2);
    }
}

#[test]
fn a_ramp_holds_what_its_turn_without_the_rise_does() {
    // A turn and a quarter, 3 m a turn.
    let (angle, climb) = (1.25 * TAU, 3000.0 / TAU);
    let made = about_z(&[ramp()], angle, climb).unwrap();
    let m = made.body.measures();
    close(m.volume, 0.5 * angle * (2200.0_f64.powi(2) - 1000.0_f64.powi(2)) * 200.0, 1e-12);
    // Its middle is half way up; round about, what is over a whole turn pulls it to its own middle.
    close(m.centroid.z, 100.0 + 0.5 * climb * angle, 1e-12);
    let b = made.body.bounds();
    assert!(b.min.distance(Point3::new(-2200.0, -2200.0, 0.0)) < 1e-9, "{b:?}");
    assert!(b.max.distance(Point3::new(2200.0, 2200.0, 3950.0)) < 1e-9, "{b:?}");
    // The round sides, each as high as the profile; the two ends; and top and bottom, in closed form.
    let slope = |r: f64| 0.5 * (r * r.hypot(climb) + climb * climb * (r / climb).asinh());
    let area = angle * (3200.0 * 200.0 + 2.0 * (slope(2200.0) - slope(1000.0))) + 2.0 * 1200.0 * 200.0;
    close(m.area, area, 1e-12);
    // Three pieces of four sides, and the ends.
    assert_eq!((made.body.counts().faces, made.body.genus(), made.body.counts().shells), (14, 0, 1));
    let round = |f: usize| matches!(made.body.face_surface(f), Some(Surface::Cylinder(_)));
    assert_eq!((0..14).filter(|f| round(*f)).count(), 6);
}

#[test]
fn every_face_has_a_source_of_its_own() {
    let made = about_z(&[ramp()], 3.5 * PI, 500.0).unwrap();
    let all: std::collections::BTreeSet<_> = made.sources.iter().copied().collect();
    assert_eq!((all.len(), made.sources.len()), (18, 18));
    assert!(all.contains(&Source::Start) && all.contains(&Source::End));
    assert!(all.contains(&Source::Along { ring: 0, span: 2, piece: 3 }));
}

#[test]
fn without_a_rise_it_is_the_turn_to_the_bit() {
    let rings = [ring(&ramp())];
    let frame = Frame::new(Point3::ORIGIN, -Dir3::Y, Some(Dir3::X));
    let axis = [Point2::ORIGIN, Point2::new(0.0, 1.0)];
    let turned = |angle| ludwig_kernel::turn(&rings, &frame, axis, angle, T).unwrap();
    assert_eq!(about_z(&[ramp()], 2.0, 0.0).unwrap(), turned(Some(2.0)));
    assert_eq!(about_z(&[ramp()], TAU, 0.0).unwrap(), turned(None));
    assert_eq!(about_z(&[ramp()], 7.0, 0.0), Err(Unturned::Angle));
}

#[test]
fn a_spring_goes_round_as_long_as_its_turns_clear_each_other() {
    // Ten turns of a rod of 6 mm on a circle of 40 mm: 6.5 mm a turn clears, 5.9 mm does not, up or down.
    let rod = [circle(20.0, 3.0, 3.0)];
    let spring = about_z(&rod, 10.0 * TAU, 6.5 / TAU).unwrap().body;
    close(spring.measures().volume, 10.0 * TAU * 20.0 * 9.0 * PI, 1e-12);
    let b = spring.bounds();
    assert!(
        b.max.distance(Point3::new(23.0, 23.0, 71.0)) < 1e-9 && b.min.distance(Point3::new(-23.0, -23.0, 0.0)) < 1e-9
    );
    for climb in [5.9 / TAU, -5.9 / TAU] {
        assert_eq!(about_z(&rod, 10.0 * TAU, climb), Err(Unturned::Crowded));
    }
    assert!(about_z(&rod, 0.9 * TAU, 5.9 / TAU).is_ok(), "less than a turn has no next one");
    let words = Unturned::Crowded.to_string();
    assert_eq!(words, "one turn runs into the next: more rise a turn, or a lower outline, clears it");
}

#[test]
fn a_hollow_rail_is_hollow_all_along_and_knows_its_inside() {
    let tube = about_z(&[circle(900.0, 0.0, 25.0), circle(900.0, 0.0, 20.0)], 1.5 * TAU, 400.0).unwrap().body;
    close(tube.measures().volume, 1.5 * TAU * 900.0 * PI * (625.0 - 400.0), 1e-12);
    // At a turn and a tenth: in the wall, in the hollow, beside the rail, and where only the turn below would be.
    let at = |out: f64, up: f64| {
        let w = 1.1 * TAU;
        Point3::new(out * w.cos(), out * w.sin(), 400.0 * w + up)
    };
    for (p, solid) in
        [(at(922.0, 0.0), true), (at(900.0, 0.0), false), (at(930.0, 0.0), false), (at(900.0, 500.0), false)]
    {
        assert_eq!(tube.contains(p), Some(solid), "{p:?}");
    }
    assert_eq!(tube.contains(at(925.0, 0.0)), None, "on its face");
}

#[test]
fn what_lies_on_the_axis_or_crosses_it_is_refused() {
    let on = straight(&rect(0.0, 0.0, 100.0, 20.0));
    assert_eq!(about_z(&[on], PI, 50.0), Err(Unturned::Inmost { ring: 0, span: 3 }));
    let over = straight(&rect(-10.0, 0.0, 100.0, 20.0));
    assert!(matches!(about_z(&[over], PI, 50.0), Err(Unturned::Crosses { ring: 0, .. })));
    // An arc that touches it between its ends.
    let bow: Round = vec![((100.0, -100.0), arc(100.0, 0.0, false)), ((100.0, 100.0), ludwig_math::area::Span::Line)];
    assert!(matches!(about_z(&[bow], PI, 50.0), Err(Unturned::Touches { ring: 0, span: 0 })));
    for (angle, climb) in [(0.0, 5.0), (-1.0, 5.0), (f64::NAN, 5.0), (1.0, f64::NAN), (1.0, f64::INFINITY)] {
        assert_eq!(about_z(&[ramp()], angle, climb), Err(Unturned::Angle), "{angle} {climb}");
    }
    // Its outline crosses itself: that is said, and not that its turns do.
    let eight = straight(&vec![(100.0, 0.0), (200.0, 100.0), (200.0, 0.0), (100.0, 100.0)]);
    assert!(matches!(about_z(&[eight], 3.0 * TAU, 100.0), Err(Unturned::Unsound(_))));
}

#[test]
fn what_cannot_take_a_ramp_yet_says_so_by_its_face() {
    let made = about_z(&[ramp()], PI, 500.0).unwrap().body;
    let post = ludwig_kernel::sweep(&[ring(&straight(&rect(1500.0, -50.0, 1600.0, 50.0)))], &Frame::WORLD, 3000.0, T);
    let post = post.unwrap().body;
    let rising = |f: usize| matches!(made.face_surface(f), Some(Surface::Rising(_)));
    let Err(Refusal::Rising { face, .. }) = join(&post, &made, Join::Cut) else { panic!("cut") };
    assert!(rising(face));
    let level = Plane::new(Point3::new(0.0, 0.0, 700.0), Dir3::Z);
    assert_eq!(made.section(&level), Err(Unclear::Rising { face }));
    let view = seen(&[(&post, Transform::IDENTITY), (&made, Transform::IDENTITY)], &Frame::WORLD);
    assert_eq!(view, Err(Unseen::Rising { body: 1, face }));
    assert_eq!(made.with_faces_moved(&vec![1.0; made.counts().faces]), Err(Unmoved::Rising { face }));
    assert_eq!(made.with_edges_eased(&[0], Ease::Round(5.0)), Err(Uneased::Rising { face }));
    let part = ludwig_kernel::Exported { name: "ramp", body: &made, faces: &[], places: &[Transform::IDENTITY] };
    assert_eq!(step("house", "2026-12-26T12:00:00", &[part]), Err(vec![Fault::Rising { face }]));
    assert_eq!(Unclear::Rising { face: 3 }.to_string(), "face 3 rises as it turns, and cannot be cut yet");
}

#[test]
fn a_ramp_stands_anywhere_and_in_a_mirror_turns_the_other_way() {
    let made = about_z(&[ramp()], 1.7 * TAU, 480.0).unwrap().body;
    let own = made.measures();
    let axis = Dir3::new(Vec3::new(1.0, 2.0, -0.5)).unwrap();
    let away = Transform::rotation(Point3::new(300.0, -200.0, 90.0), axis, 63.0);
    for by in [away, Transform::mirror(Point3::new(500.0, 0.0, 0.0), Dir3::X)] {
        let there = made.placed(&by).unwrap();
        let m = there.measures();
        close(m.volume, own.volume, 1e-12);
        close(m.area, own.area, 1e-12);
        assert!(m.centroid.distance(by.apply_point(own.centroid)) < 1e-6);
    }
}

fn profile() -> impl Strategy<Value = Round> {
    let box_ = (50.0..3000.0_f64, -500.0..500.0_f64, 5.0..800.0_f64, 5.0..400.0_f64);
    (box_, 0u8..4).prop_map(|((x, y, w, h), kind)| match kind {
        0 => straight(&rect(x, y, x + w, y + h)),
        1 => straight(&vec![(x, y), (x + w, y + 0.3 * h), (x + 0.4 * w, y + h)]),
        2 => circle(x + w, y, 0.9 * w),
        // Flat below and round above.
        _ => vec![((x, y), ludwig_math::area::Span::Line), ((x + w, y), arc(x + 0.5 * w, y, true))],
    })
}

/// How high an outline is.
fn tall(r: &Round) -> f64 {
    let y = |r: &Round, f: fn(f64, f64) -> f64, o: f64| r.iter().map(|p| p.0.1).fold(o, f);
    let wide = r.iter().map(|p| p.0.0).fold(f64::NEG_INFINITY, f64::max)
        - r.iter().map(|p| p.0.0).fold(f64::INFINITY, f64::min);
    y(r, f64::max, f64::NEG_INFINITY) - y(r, f64::min, f64::INFINITY) + if r.len() == 2 { wide } else { 0.0 }
}

#[test]
fn the_triangles_of_a_ramps_top_lie_as_near_as_asked() {
    let (climb, bow) = (3000.0 / TAU, 1.0);
    let made = about_z(&[ramp()], 0.9 * PI, climb).unwrap();
    let d = made.body.draw(Fineness { bow, turn: 0.3 }).unwrap();
    assert!(closed(&d) > 0.0);
    let top = made.sources.iter().position(|s| *s == Source::Along { ring: 0, span: 2, piece: 0 }).unwrap();
    let f = &d.faces[top];
    let off = |[a, b, c]: &[usize; 3]| {
        let [a, b, c] = [*a, *b, *c].map(|i| f.points[i]);
        let on = |p: Point3| (p.z - 200.0 - climb * p.y.atan2(p.x)).abs();
        [a.lerp(b, 0.5), b.lerp(c, 0.5), c.lerp(a, 0.5)].map(on).into_iter().fold(0.0, f64::max)
    };
    let worst = f.triangles.iter().map(off).fold(0.0, f64::max);
    assert!(worst > 0.2 * bow && worst <= 1.05 * bow, "{worst}");
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    #[test]
    fn any_outline_wound_holds_what_it_does_turned(r in profile(), angle in 0.2..15.0_f64, more in 1.05..4.0_f64, down: bool) {
        let climb = tall(&r) * more / TAU * if down { -1.0 } else { 1.0 };
        let made = about_z(std::slice::from_ref(&r), angle, climb).map_err(|e| TestCaseError::fail(e.to_string()))?.body;
        // A twelfth of a circle, many times over: the turn may not go past its start.
        let flat = about_y(&[r], Some(PI / 6.0)).unwrap().body.measures().volume * angle / (PI / 6.0);
        let volume = made.measures().volume;
        prop_assert!((volume - flat).abs() <= 1e-11 * flat, "{volume} for {flat}");
        // Its triangles lie as near as asked.
        let d = [2.0, 0.3].map(|bow| (bow, made.draw(Fineness { bow, turn: 0.3 }).unwrap()));
        for (bow, d) in &d {
            let (drawn, area) = (closed(d), made.measures().area);
            prop_assert!((drawn - volume).abs() <= 2.0 * bow * area, "{bow}: {drawn} for {volume}");
        }
        let d = &d[1].1;
        // Every point drawn lies in the box, and the box is no larger than it need be.
        let b = made.bounds();
        let mut own = ludwig_math::interval::Box3::around([d.faces[0].points[0]]).unwrap();
        for p in d.faces.iter().flat_map(|f| &f.points) {
            own = own.union(ludwig_math::interval::Box3::around([*p]).unwrap());
        }
        prop_assert!(own.min.distance(b.min) < 0.9 && own.max.distance(b.max) < 0.9, "{own:?} {b:?}");
    }

    #[test]
    fn a_point_is_inside_as_it_is_in_the_outline_below_it(
        r in profile(), angle in 0.2..15.0_f64, more in 1.05..4.0_f64, turn in 0.0..1.0_f64, x in -0.2..1.2_f64, y in -0.2..1.2_f64,
    ) {
        let climb = tall(&r) * more / TAU;
        let flat = ludwig_kernel::sweep(&[ring(&r)], &Frame::new(Point3::ORIGIN, Dir3::Z, Some(Dir3::X)), 10.0, T).unwrap().body;
        let (b, w) = (flat.bounds(), angle * turn);
        let q = Point3::new(b.min.x + x * (b.max.x - b.min.x), b.min.y + y * (b.max.y - b.min.y), 5.0);
        // Between two turns, or in a turn below or above, the outline is not asked.
        prop_assume!(q.x > 0.0 && (0.0..1.0).contains(&y) && w > 1e-3 && angle - w > 1e-3);
        let made = about_z(&[r], angle, climb).unwrap().body;
        let p = Point3::new(q.x * w.cos(), q.x * w.sin(), q.y + climb * w);
        prop_assert_eq!(made.contains(p), flat.contains(q));
    }
}
