//! Parts along a way in space (6.3): how they are written, what lines, arcs and helices a way is made of, how far such a part
//! reaches, and what a book refuses.

use crate::common::p;
use crate::parts::{add, frame, pid, scene, st};
use ludwig_book::edit::{Edit, commit};
use ludwig_book::extent::{along, heights};
use ludwig_book::frame::Frame;
use ludwig_book::model::{Body, Book, Definition, How, ItemId, Path, Pipe};
use ludwig_book::pipe::Leg;
use ludwig_book::{Point3, Vec3};
use ludwig_math::curve::Run;
use ludwig_math::tol::Tol;
use ludwig_math::vec::Dir3;
use ludwig_plane::curve::Circle;
use ludwig_plane::path;

fn at(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn through(points: &[[f64; 3]], bend: f64) -> Pipe {
    let points: Vec<Point3> = points.iter().map(|&[x, y, z]| at(x, y, z)).collect();
    Pipe::through(&points, bend).unwrap()
}

/// A bar of radius 20, drawn well away from the figure's zero, that stands 100 mm up.
fn bar(pipe: Pipe) -> Definition {
    let places = vec![Frame::plan(at(0.0, 0.0, 100.0))].into();
    Definition { outline: ItemId("bar".into()), holes: vec![], how: How::Pipe(pipe), places, ..frame() }
}

fn round() -> Edit {
    let circle = Circle::new(p(5000.0, 700.0), 20.0, Tol::RESOLUTION).unwrap();
    add("bar", Body::Path(Path::new(path::Path::from_circle(circle, Tol::RESOLUTION).unwrap(), 1.0)))
}

/// A book with a part along each of these.
fn made(pipes: &[Pipe]) -> Book {
    let (mut book, mut h) = scene();
    let part = |(i, pipe): (usize, &Pipe)| Edit::AddPart { id: pid(&format!("p{i}")), def: bar(pipe.clone()) };
    let edits = std::iter::once(round()).chain(pipes.iter().enumerate().map(part)).collect();
    commit(&mut book, &mut h, edits, st(2)).unwrap();
    book
}

#[test]
fn a_way_in_space_reads_back_and_takes_only_its_outline_along() {
    let arch = Leg::Round { center: at(0.0, 0.0, 0.0), axis: Vec3::new(0.0, 1.0, 0.0), degrees: 180.0, climb: 0.0 };
    let all = [
        through(&[[0.0, 0.0, 900.0], [2000.0, 0.0, 900.0], [2000.0, 500.0, 1200.0]], 60.0),
        Pipe::coil(40.0, -2880.0, 120.0),
        Pipe { from: at(-500.0, 0.0, 0.0), legs: vec![arch, Leg::To(at(500.0, 0.0, -300.0))], bend: 0.0 },
    ];
    let book = made(&all);
    let text = book.to_json();
    for written in [
        r#""pipe":{"from":[0.0,0.0,900.0],"legs":[{"to":[2000.0,0.0,900.0]},{"to":[2000.0,500.0,1200.0]}],"bend":60.0}"#,
        r#""pipe":{"from":[40.0,0.0,0.0],"legs":[{"center":[0.0,0.0,0.0],"degrees":-2880.0,"climb":120.0}]}"#,
        r#"{"center":[0.0,0.0,0.0],"axis":[0.0,1.0,0.0],"degrees":180.0}"#,
    ] {
        assert!(text.contains(written), "{written} in {text}");
    }
    let back = Book::from_json(&text).unwrap();
    assert_eq!(back.parts.iter().map(|p| p.def.clone()).collect::<Vec<_>>(), all.map(bar));
    let least = book.of_parts();
    assert_eq!(least.sheet(&frame().of).unwrap().items.len(), 1);
    // What no command would write is not read either.
    for (was, is) in [
        (r#""degrees":-2880.0"#, r#""degrees":0.0"#),
        (r#""bend":60.0"#, r#""bend":-60.0"#),
        (r#""axis":[0.0,1.0,0.0]"#, r#""axis":[0.0,2.0,0.0]"#),
    ] {
        assert!(Book::from_json(&text.replace(was, is)).is_err(), "{is}");
    }
}

#[test]
fn a_corner_is_bent_between_its_two_legs() {
    let turn = through(&[[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0], [1000.0, 0.0, 800.0]], 100.0);
    let [Run::Line(a), Run::Arc { center, axis, to }, Run::Line(b)] = turn.way().unwrap().runs[..] else { panic!() };
    assert_eq!(
        [a, center, to, b],
        [at(900.0, 0.0, 0.0), at(900.0, 0.0, 100.0), at(1000.0, 0.0, 100.0), at(1000.0, 0.0, 800.0)]
    );
    assert_eq!(axis, Dir3::new(Vec3::new(0.0, -1.0, 0.0)).unwrap());
    // Sharp corners, and a point on a straight leg, take nothing.
    let sharp = Pipe { bend: 0.0, ..turn.clone() };
    assert_eq!(sharp.way().unwrap().runs, [Run::Line(at(1000.0, 0.0, 0.0)), Run::Line(at(1000.0, 0.0, 800.0))]);
    let straight = through(&[[0.0; 3], [300.0, 0.0, 0.0], [900.0, 0.0, 0.0]], 100.0);
    assert_eq!(straight.way().unwrap().runs, [Run::Line(at(300.0, 0.0, 0.0)), Run::Line(at(900.0, 0.0, 0.0))]);
    // Two bends that take a leg between them to the last bit leave no line there.
    let hook = |wide| through(&[[0.0; 3], [500.0, 0.0, 0.0], [500.0, wide, 0.0], [0.0, wide, 0.0]], 100.0);
    assert_eq!(hook(200.0).way().unwrap().runs.len(), 4);
    assert_eq!(hook(200.1).way().unwrap().runs.len(), 5);
    let why = hook(199.0).way().unwrap_err();
    assert_eq!(why, "a bend of 100 mm does not fit at corner 3: a leg there is too short");
    let last = through(&[[0.0; 3], [500.0, 0.0, 0.0], [500.0, 80.0, 0.0]], 100.0).way().unwrap_err();
    assert!(last.contains("at corner 2"), "{last}");
    for bend in [0.0, 50.0] {
        let back = through(&[[0.0; 3], [500.0, 0.0, 0.0], [100.0, 0.0, 0.0]], bend).way().unwrap_err();
        assert_eq!(back, "the way goes straight back at corner 2");
    }
    let twice = through(&[[0.0; 3], [500.0, 0.0, 0.0], [500.0, 0.0, 0.0]], 0.0).way().unwrap_err();
    assert_eq!(twice, "corner 3 is where the one before it is");
}

#[test]
fn a_coil_is_known_by_its_sizes_and_goes_either_way_round() {
    let coil = Pipe::coil(40.0, -720.0, 120.0);
    assert_eq!(coil.coiled(), Some([40.0, -720.0, 120.0]));
    let [Run::Helix { axis, angle, climb, .. }] = coil.way().unwrap().runs[..] else { panic!() };
    // Clockwise seen from above is counter-clockwise seen from below, where it goes down as much.
    assert_eq!(axis, -Dir3::Z);
    assert!((angle - 4.0 * std::f64::consts::PI).abs() < 1e-12 && (angle * climb + 120.0).abs() < 1e-12);
    assert_eq!(through(&[[0.0; 3], [1.0, 0.0, 0.0]], 0.0).coiled(), None);
    let moved = Pipe { from: at(40.0, 1.0, 0.0), ..coil };
    assert_eq!(moved.coiled(), None);
    let thin = Pipe { from: Point3::ORIGIN, ..moved };
    assert!(thin.way().unwrap_err().contains("an axis that it starts on"));
}

#[test]
fn how_far_a_part_reaches_is_told_by_its_way_and_its_outline() {
    let gate = |bend| through(&[[0.0; 3], [0.0, 0.0, 1000.0], [600.0, 0.0, 1000.0], [600.0, 0.0, 0.0]], bend);
    let arch = |axis: f64| {
        let axis = Vec3::new(0.0, axis, 0.0);
        let legs = vec![Leg::Round { center: Point3::ORIGIN, axis, degrees: 180.0, climb: 0.0 }];
        Pipe { from: at(-500.0, 0.0, 0.0), legs, bend: 0.0 }
    };
    let coil = Pipe::coil(300.0, 1800.0, 900.0);
    // How steep it goes up, and how much of the bar's radius that leaves upright.
    let (round, up) = (300.0 * 1800.0_f64.to_radians(), 900.0_f64);
    let flat = 20.0 * round / round.hypot(up);
    let slope = through(&[[0.0; 3], [300.0, 0.0, 400.0]], 0.0);
    let all = [
        (gate(0.0), [0.0, 1020.0], Some([-20.0, 620.0])),
        (gate(100.0), [0.0, 1020.0], Some([-20.0, 620.0])),
        (arch(1.0), [0.0, 520.0], Some([-520.0, 520.0])),
        (arch(-1.0), [-520.0, 0.0], Some([-520.0, 520.0])),
        (coil, [-flat, 900.0 + flat], Some([-320.0, 320.0])),
        (slope, [-12.0, 412.0], Some([-16.0, 316.0])),
    ];
    let book = made(&all.each_ref().map(|a| a.0.clone()));
    for (part, (_, tall, wide)) in book.parts.iter().zip(all) {
        let pose = part.def.places.first().unwrap().pose;
        let near = |a: [f64; 2], b: [f64; 2]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-9);
        let said = heights(&book, part, pose).unwrap();
        assert!(near(said, tall.map(|n| n + 100.0)), "{said:?} for {tall:?}");
        let said = along(&book, part, pose, Vec3::new(1.0, 0.0, 0.0));
        assert!(said.zip(wide).map_or(said.is_none() && wide.is_none(), |(a, b)| near(a, b)), "{said:?} for {wide:?}");
    }
    let coil = &book.parts[4];
    let askew = along(&book, coil, coil.def.places.first().unwrap().pose, Vec3::new(0.6, 0.0, 0.8));
    assert_eq!(askew, None, "it climbs as it turns");
}

#[test]
fn a_way_that_cannot_be_is_refused() {
    let (mut book, mut h) = scene();
    commit(&mut book, &mut h, vec![round()], st(2)).unwrap();
    let round = |degrees, axis, center| Pipe {
        legs: vec![Leg::Round { center, axis, degrees, climb: 10.0 }],
        ..Pipe::coil(40.0, 360.0, 0.0)
    };
    for (pipe, why) in [
        (through(&[[0.0; 3]], 0.0), "1 to 1000 legs"),
        (through(&[[0.0; 3], [1.0, 0.0, 0.0]], -1.0), "zero or more"),
        (through(&[[0.0; 3], [1.0, 0.0, 0.0]], f64::NAN), "zero or more"),
        (through(&[[0.0; 3], [f64::INFINITY, 0.0, 0.0]], 0.0), "finite numbers"),
        (through(&[[0.0, 2.0e7, 0.0], [1.0, 0.0, 0.0]], 0.0), "finite numbers"),
        (round(0.0, Vec3::new(0.0, 0.0, 1.0), Point3::ORIGIN), "up to 100 times"),
        (round(36001.0, Vec3::new(0.0, 0.0, 1.0), Point3::ORIGIN), "up to 100 times"),
        (round(f64::NAN, Vec3::new(0.0, 0.0, 1.0), Point3::ORIGIN), "up to 100 times"),
        (round(90.0, Vec3::new(0.0, 0.0, 1.5), Point3::ORIGIN), "axis of length 1"),
        (round(90.0, Vec3::new(0.0, 0.0, 1.0), at(0.0, f64::NAN, 0.0)), "finite numbers"),
    ] {
        let edits = vec![Edit::AddPart { id: pid("a"), def: bar(pipe) }];
        let said = commit(&mut book, &mut h, edits, st(3)).unwrap_err().to_string();
        assert!(said.contains(why), "{said}");
    }
}
