//! The STEP files our kernel writes, read back by the independent one: the same volume, area, middle, box and faces, and the
//! names they were given.
#![cfg(feature = "occt")]

use crate::turns_occt::{arc, baluster, line, p, pin, polygon, profile};
use ludwig_geometry::DVec3;
use ludwig_geometry::kernel::{Combine, Ease, KernelAdapter, ShapeKey, StepPart, Surface};
use ludwig_geometry::placement::Placement;
use ludwig_geometry::profile::Profile;
use ludwig_geometry::units::PositiveDepthMm;
use ludwig_kernel::SolidKernel;

/// A shape that stands in one place, written and read back.
fn round_trip(what: &str, k: &mut SolidKernel, shape: ShapeKey) {
    round_trip_within(what, k, shape, 1e-9);
}

/// `share`: how far the volumes and the areas may differ, as a share of them.
fn round_trip_within(what: &str, k: &mut SolidKernel, shape: ShapeKey, share: f64) {
    let count = k.faces(shape).unwrap().len();
    let names: Vec<String> = (0..count).map(|i| format!("side {i} of it's own: é, ß, 木 \\ 🪵")).collect();
    let part = StepPart { name: what, shape, faces: &names, places: &[Placement::identity()] };
    let text = k.step("A \"house\"", "2026-12-23T12:00:00", &[part]).unwrap();
    let mut occt = ludwig_geometry_occt::open().expect("the independent kernel");
    let read = read(&mut *occt, what, &text);
    assert_eq!(read.file_length_units, ["millimetre"], "{what}");
    assert_eq!((read.products, read.faces), (vec![what.to_owned(), "A \"house\"".to_owned()], names), "{what}");
    let (m, n) = (k.mass(shape).unwrap(), occt.mass(read.shape).unwrap());
    let near = |x: f64, y: f64| (x - y).abs() <= share * y;
    assert!(
        near(n.volume_mm3, m.volume_mm3) && near(n.surface_area_mm2, m.surface_area_mm2),
        "{what}: {n:?} for {m:?}"
    );
    let apart = DVec3::from_array(m.centroid).distance(DVec3::from_array(n.centroid));
    assert!(apart < 1e-5, "{what}: {apart}");
    let (v, w) = (k.validate(shape).unwrap(), occt.validate(read.shape).unwrap());
    let counts = |v: &ludwig_geometry::kernel::Validity| (v.valid, v.solids, v.shells, v.closed_shells, v.faces);
    assert_eq!(counts(&w), counts(&v), "{what}");
}

fn read(occt: &mut dyn KernelAdapter, what: &str, text: &str) -> ludwig_geometry::kernel::StepRead {
    let path = std::env::temp_dir().join(format!("ludwig-step-{}-{}.step", std::process::id(), what.replace(' ', "-")));
    std::fs::write(&path, text).unwrap();
    let read = occt.read_step(&path);
    std::fs::remove_file(path).unwrap();
    read.unwrap_or_else(|e| panic!("{what}: {e}"))
}

fn up(k: &mut SolidKernel, outer: &Profile, holes: &[Profile], z: f64, height: f64) -> ShapeKey {
    k.extrude(outer, holes, z, PositiveDepthMm::from_mm(height).unwrap()).unwrap()
}

/// Turned about the y axis by this much, and leant over.
fn round(k: &mut SolidKernel, outline: &Profile, degrees: Option<f64>) -> ShapeKey {
    let made = k.revolve(outline, &[], [p(0.0, 0.0), p(0.0, 1.0)], degrees.map(f64::to_radians)).unwrap();
    k.place(made, &lean()).unwrap()
}

fn lean() -> Placement {
    let (s, c) = (0.6, 0.8);
    let (x, y, z) = (DVec3::new(c, s, 0.0), DVec3::new(-s * c, c * c, s), DVec3::new(s * s, -s * c, c));
    Placement::from_axes(x, y, z, DVec3::new(1200.0, -700.0, 450.0)).unwrap()
}

fn rect(a: (f64, f64), b: (f64, f64)) -> Profile {
    polygon(&[p(a.0, a.1), p(b.0, a.1), p(b.0, b.1), p(a.0, b.1)])
}

#[test]
fn flat_and_round_parts_come_back_as_they_went() {
    let k = &mut SolidKernel::default();
    let plate = rect((0.0, 0.0), (600.0, 400.0));
    let slab = up(k, &plate, &[pin(100.0, 200.0, 50.0), rect((300.0, 100.0), (400.0, 300.0))], 0.0, 20.0);
    round_trip("a plate", k, slab);
    let leant = k.place(slab, &lean()).unwrap();
    round_trip("a leaning plate", k, leant);
    // Two solids of one part, and a cavity in one of them with a solid in it.
    let long = up(k, &rect((0.0, 0.0), (4000.0, 200.0)), &[], 0.0, 2700.0);
    let gap = up(k, &rect((1000.0, -10.0), (2000.0, 210.0)), &[], -10.0, 2800.0);
    let split = k.cut(long, gap).unwrap();
    let room = up(k, &rect((2500.0, 50.0), (3500.0, 150.0)), &[], 500.0, 1000.0);
    let hollow = k.cut(split, room).unwrap();
    let core = up(k, &pin(3000.0, 100.0, 30.0), &[], 700.0, 300.0);
    let filled = k.combine(hollow, core, Combine::Join).unwrap().shape;
    round_trip("a hollow wall in two", k, filled);
}

/// A rail cut off at a slant at both ends, and one through a wall at an angle: their edges are ellipses.
#[test]
fn slanting_ends_come_back_as_they_went() {
    let k = &mut SolidKernel::default();
    let (s, c) = (0.6, 0.8);
    let across = |z: f64| {
        let (x, y) = (DVec3::new(c, 0.0, -s), DVec3::Y);
        Placement::from_axes(x, y, x.cross(y), DVec3::new(0.0, 0.0, z)).unwrap()
    };
    let wall = |k: &mut SolidKernel, z: f64, thick: f64| {
        let made = up(k, &rect((-400.0, -300.0), (400.0, 300.0)), &[], 0.0, thick);
        k.place(made, &across(z)).unwrap()
    };
    let rail = up(k, &pin(0.0, 0.0, 25.0), &[], -500.0, 1500.0);
    let (low, high) = (wall(k, 0.0, 100.0), wall(k, 700.0, 900.0));
    let through = k.combine(rail, low, Combine::Join).unwrap().shape;
    round_trip("a rail through a wall", k, through);
    let end = k.cut(rail, high).unwrap();
    let end = k.cut(end, low).unwrap();
    let end = k.place(end, &lean()).unwrap();
    round_trip("a rail in two with slanting ends", k, end);
}

#[test]
fn turned_parts_come_back_as_they_went() {
    let k = &mut SolidKernel::default();
    let whole = |x: f64, r: f64| {
        profile(vec![
            arc(p(x + r, 0.0), p(x - r, 0.0), p(x, 0.0), true),
            arc(p(x - r, 0.0), p(x + r, 0.0), p(x, 0.0), true),
        ])
    };
    // Part of a circle that bulges from the axis: its middle on the far side of it, or on this one.
    let bulge = |x: f64, r: f64| {
        let y = (r * r - x * x).sqrt();
        profile(vec![arc(p(0.0, -y), p(0.0, y), p(x, 0.0), true), line(p(0.0, y), p(0.0, -y))])
    };
    let cone = polygon(&[p(0.0, 0.0), p(80.0, 0.0), p(30.0, 100.0), p(0.0, 100.0)]);
    let tip = polygon(&[p(0.0, 0.0), p(80.0, 100.0), p(0.0, 100.0)]);
    let bowl = polygon(&[p(20.0, 0.0), p(90.0, 0.0), p(90.0, 100.0), p(70.0, 100.0)]);
    let outlines = [
        ("a baluster", baluster()),
        ("a cone", cone),
        ("a point down", tip),
        ("a bowl", bowl),
        ("a ball", bulge(0.0, 50.0)),
        ("a ring", whole(120.0, 40.0)),
        ("a lemon", bulge(-30.0, 50.0)),
        ("an apple", bulge(30.0, 50.0)),
    ];
    for (what, outline) in &outlines {
        for degrees in [None, Some(250.0), Some(70.0)] {
            let made = round(k, outline, degrees);
            round_trip(&format!("{what} turned {degrees:?}"), k, made);
        }
    }
    let post = k.revolve(&baluster(), &[], [p(0.0, 0.0), p(0.0, 1.0)], None).unwrap();
    let half = up(k, &rect((0.0, -10.0), (200.0, 700.0)), &[], -200.0, 400.0);
    let cut = k.cut(post, half).unwrap();
    round_trip("a baluster halved", k, cut);
}

/// The top of a box and of a plate with an inner corner, rounded all along: at each sharp corner the edge is part of an ellipse.
#[test]
fn mitred_rims_come_back_as_they_went() {
    let k = &mut SolidKernel::default();
    let step = polygon(&[p(0.0, 0.0), p(90.0, 0.0), p(90.0, 40.0), p(50.0, 55.0), p(35.0, 80.0), p(0.0, 80.0)]);
    for (what, outline) in [("a rounded box", rect((0.0, 0.0), (90.0, 60.0))), ("a rounded step", step)] {
        let made = up(k, &outline, &[], 0.0, 30.0);
        let top = k
            .faces(made)
            .unwrap()
            .iter()
            .position(|f| matches!(f.surface, Surface::Plane { normal, .. } if normal[2] > 0.5))
            .unwrap();
        let eased = k.ease(made, top, Ease::Round(6.0)).unwrap().shape;
        round_trip(what, k, eased);
        let leant = k.place(eased, &lean()).unwrap();
        round_trip(&format!("{what} leaning"), k, leant);
    }
}

/// A ball cut by flat faces and by a ball: its faces have outlines of circles that lie any way, also round its own pole.
///
/// The independent kernel sums over such a face, so it is up to a part in ten million off. The dome's volume, integrated by hand,
/// is 176179.126760835, and two equal balls less each other keep one ball's area: ours to the last digits.
#[test]
fn cut_balls_come_back_as_they_went() {
    let k = &mut SolidKernel::default();
    let half = profile(vec![arc(p(0.0, -50.0), p(0.0, 50.0), p(0.0, 0.0), true), line(p(0.0, 50.0), p(0.0, -50.0))]);
    let ball = k.revolve(&half, &[], [p(0.0, 0.0), p(0.0, 1.0)], None).unwrap();
    let room = up(k, &rect((-30.0, -28.0), (30.0, 33.0)), &[], -5.0, 90.0);
    let corner = up(k, &rect((5.0, 7.0), (90.0, 90.0)), &[], 11.0, 90.0);
    let across = k.place(corner, &lean()).unwrap();
    let back = Placement::from_axes(DVec3::X, DVec3::Y, DVec3::Z, DVec3::new(-1200.0, 700.0, -450.0)).unwrap();
    let across = k.place(across, &back).unwrap();
    let aside = Placement::from_axes(DVec3::X, DVec3::Y, DVec3::Z, DVec3::new(31.0, 17.0, -23.0)).unwrap();
    let other = k.place(ball, &aside).unwrap();
    for (what, tool, how) in [
        ("a dome", room, Combine::Common),
        ("a notched ball", corner, Combine::Cut),
        ("a ball notched at a slant", across, Combine::Cut),
        ("two balls", other, Combine::Join),
        ("a ball less a ball", other, Combine::Cut),
    ] {
        let made = k.combine(ball, tool, how).unwrap().shape;
        let mass = k.mass(made).unwrap();
        match what {
            "a dome" => assert!((mass.volume_mm3 - 176_179.126_760_835).abs() < 1e-8),
            "a ball less a ball" => assert!((mass.surface_area_mm2 - 1e4 * std::f64::consts::PI).abs() < 1e-8),
            _ => {}
        }
        round_trip_within(what, k, made, 1e-6);
        let leant = k.place(made, &lean()).unwrap();
        round_trip_within(&format!("{what} leaning"), k, leant, 1e-6);
    }
}

/// A cone and a stump cut by faces that lean less than their side: an edge between a flat face and a cone is part of an ellipse.
#[test]
fn cut_cones_come_back_as_they_went() {
    let k = &mut SolidKernel::default();
    // Its axis lies along y.
    let turned = |k: &mut SolidKernel, side: Profile| k.revolve(&side, &[], [p(0.0, 0.0), p(0.0, 1.0)], None).unwrap();
    let whole = turned(k, polygon(&[p(0.0, 0.0), p(30.0, 0.0), p(0.0, 40.0)]));
    let stump = turned(k, polygon(&[p(0.0, 0.0), p(30.0, 0.0), p(18.0, 40.0), p(0.0, 40.0)]));
    let top = up(k, &polygon(&[p(-90.0, 45.0), p(90.0, 9.0), p(90.0, 90.0), p(-90.0, 90.0)]), &[], -90.0, 180.0);
    let roof = up(k, &polygon(&[p(-90.0, -10.0), p(90.0, -10.0), p(0.0, 32.0)]), &[], -90.0, 180.0);
    for (what, body, tool, how) in [
        ("a tip", whole, top, Combine::Common),
        ("a cone cut", whole, top, Combine::Cut),
        ("a stump over a roof", stump, roof, Combine::Cut),
        ("a stump under a roof", stump, roof, Combine::Common),
        ("a stump through a roof", stump, roof, Combine::Join),
        ("a tapered hole in a roof", roof, stump, Combine::Cut),
    ] {
        let made = k.combine(body, tool, how).unwrap().shape;
        round_trip_within(what, k, made, 1e-6);
        let leant = k.place(made, &lean()).unwrap();
        round_trip_within(&format!("{what} leaning"), k, leant, 1e-6);
    }
}

#[test]
fn a_part_stands_in_all_its_places_and_mirrored() {
    let k = &mut SolidKernel::default();
    let wall = up(k, &rect((0.0, 0.0), (4000.0, 200.0)), &[], 0.0, 2700.0);
    let hook = up(k, &polygon(&[p(0.0, 0.0), p(90.0, 0.0), p(40.0, 60.0)]), &[pin(40.0, 20.0, 9.0)], 0.0, 50.0);
    let at = |x: f64| Placement::from_axes(DVec3::X, DVec3::Y, DVec3::Z, DVec3::new(x, 900.0, 0.0)).unwrap();
    let mirrored = Placement::from_axes(-DVec3::X, DVec3::Y, DVec3::Z, DVec3::new(-70.0, 0.0, 30.0)).unwrap();
    let (here, places) = ([Placement::identity()], [at(0.0), at(300.0), lean(), mirrored]);
    let parts = [
        StepPart { name: "Wall", shape: wall, faces: &[], places: &here },
        StepPart { name: "Hook", shape: hook, faces: &[], places: &places },
    ];
    let text = k.step("House", "2026-12-23T12:00:00", &parts).unwrap();
    let mut occt = ludwig_geometry_occt::open().expect("the independent kernel");
    let read = read(&mut *occt, "places", &text);
    // The mirrored one is a shape of its own.
    assert_eq!(read.products, ["Wall", "Hook", "Hook", "House"]);
    let (mut volume, mut moment) = (0.0, DVec3::ZERO);
    for part in &parts {
        for place in part.places {
            let stands = k.place(part.shape, place).unwrap();
            let m = k.mass(stands).unwrap();
            volume += m.volume_mm3;
            moment += DVec3::from_array(m.centroid) * m.volume_mm3;
        }
    }
    let m = occt.mass(read.shape).unwrap();
    assert!((m.volume_mm3 - volume).abs() <= 1e-9 * volume, "{m:?} for {volume}");
    assert!((moment / volume).distance(DVec3::from_array(m.centroid)) < 1e-5, "{m:?}");
    let v = occt.validate(read.shape).unwrap();
    assert_eq!((v.valid, v.solids), (true, 5));
}
