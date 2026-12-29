//! Outlines carried square to a way in space: what they measure, how they lie, and what is refused.

use crate::rig::{Round, circle, rect, straight};
use crate::turns::ring;
use ludwig_kernel::{Run, Source, Sweep, Uncarried, piped};
use ludwig_math::num::{acos, cos, sin};
use ludwig_math::tol::Tol;
use ludwig_math::vec::{Dir3, Point3, Vec2};
use std::f64::consts::{PI, TAU};

const T: Tol = Tol::RESOLUTION;

fn at([x, y, z]: [f64; 3]) -> Point3 {
    Point3::new(x, y, z)
}

pub fn carried(rings: &[Round], from: Point3, runs: &[Run], up: Dir3) -> Result<Sweep, Uncarried> {
    let rings: Vec<_> = rings.iter().map(ring).collect();
    piped(&rings, from, runs, up, T)
}

fn made(rings: &[Round], from: Point3, runs: &[Run], up: Dir3) -> Sweep {
    carried(rings, from, runs, up).unwrap_or_else(|e| panic!("{e}"))
}

pub fn close(a: f64, b: f64, within: f64) {
    assert!((a - b).abs() <= within * b.abs().max(1.0), "{a} for {b}");
}

/// The way through these points, every corner of it a bend of this radius, and how long it is.
fn bent(points: &[[f64; 3]], radius: f64) -> (Point3, Vec<Run>, f64) {
    let points: Vec<Point3> = points.iter().copied().map(at).collect();
    let (mut runs, mut long, mut from) = (vec![], 0.0, points[0]);
    for w in points.windows(3) {
        let [u, v] = [w[1] - w[0], w[2] - w[1]].map(|d| Dir3::new(d).unwrap());
        let axis = Dir3::new(u.vec().cross(v.vec())).unwrap();
        let turn = acos(u.dot(v));
        let short = radius * sin(0.5 * turn) / cos(0.5 * turn);
        let [a, b] = [w[1] - u * short, w[1] + v * short];
        runs.push(Run::Line(a));
        runs.push(Run::Arc { center: a + axis.vec().cross(u.vec()) * radius, axis, to: b });
        long += from.distance(a) + radius * turn;
        from = b;
    }
    let last = points[points.len() - 1];
    runs.push(Run::Line(last));
    (points[0], runs, long + from.distance(last))
}

/// A handrail down a stair: level, down with the flight, level, round the corner, down again and to the ground.
const RAIL: [[f64; 3]; 7] = [
    [0.0, 0.0, 2700.0],
    [400.0, 0.0, 2700.0],
    [3000.0, 0.0, 1000.0],
    [3600.0, 0.0, 1000.0],
    [3600.0, 1200.0, 1000.0],
    [2200.0, 2400.0, 300.0],
    [2200.0, 2400.0, -600.0],
];

#[test]
fn a_bent_handrail_holds_its_bar_times_its_length() {
    let (from, runs, long) = bent(&RAIL, 80.0);
    let rail = made(&[circle(0.0, 0.0, 21.0)], from, &runs, Dir3::Z);
    close(rail.body.measures().volume, PI * 21.0 * 21.0 * long, 1e-12);
    close(rail.body.measures().area, 2.0 * PI * 21.0 * long + 2.0 * PI * 21.0 * 21.0, 1e-12);
    // A tube, and a flat bar whose middle lies on the way.
    let tube = made(&[circle(0.0, 0.0, 21.0), circle(0.0, 0.0, 18.0)], from, &runs, Dir3::Z);
    close(tube.body.measures().volume, PI * (21.0 * 21.0 - 18.0 * 18.0) * long, 1e-12);
    let flat = made(&[straight(&rect(-20.0, -5.0, 20.0, 5.0))], from, &runs, Dir3::Z);
    close(flat.body.measures().volume, 400.0 * long, 1e-12);
}

#[test]
fn sharp_corners_in_space_meet_in_the_plane_that_halves_them() {
    let points: Vec<Point3> = RAIL.iter().copied().map(at).collect();
    let runs: Vec<Run> = points[1..].iter().map(|p| Run::Line(*p)).collect();
    let long: f64 = points.windows(2).map(|w| w[0].distance(w[1])).sum();
    for (rings, area) in [
        (vec![circle(0.0, 0.0, 21.0)], PI * 21.0 * 21.0),
        (vec![straight(&rect(-20.0, -30.0, 20.0, 30.0)), straight(&rect(-15.0, -25.0, 15.0, 25.0))], 900.0),
    ] {
        let rail = made(&rings, points[0], &runs, Dir3::Z);
        // What a corner takes from one side it gives the other, as the middle of the region lies on the way.
        close(rail.body.measures().volume, area * long, 1e-12);
    }
}

#[test]
fn it_lies_with_its_x_to_the_right_and_its_y_up_and_does_not_wind_about_the_way() {
    // Up along y, then a bend that climbs, and straight up.
    let start = at([0.0, 0.0, 0.0]);
    let one = made(&[straight(&rect(10.0, 5.0, 40.0, 25.0))], start, &[Run::Line(at([0.0, 100.0, 0.0]))], Dir3::Z);
    let b = one.body.bounds();
    assert!(b.min.distance(at([10.0, 0.0, 5.0])) < 1e-12 && b.max.distance(at([40.0, 100.0, 25.0])) < 1e-12);
    assert!(one.sources.contains(&Source::Start) && one.sources.contains(&Source::End));
    // What was up goes back as the way turns up; what was right stays right.
    let (from, runs, _) = bent(&[[0.0, 0.0, 0.0], [0.0, 1000.0, 0.0], [0.0, 1000.0, 1000.0]], 100.0);
    let two = made(&[straight(&rect(10.0, 5.0, 40.0, 25.0))], from, &runs, Dir3::Z);
    let b = two.body.bounds();
    assert!(b.min.distance(at([10.0, 0.0, 5.0])) < 1e-9, "{:?}", b.min);
    assert!(b.max.distance(at([40.0, 995.0, 1000.0])) < 1e-9, "{:?}", b.max);
    // A way that starts straight up takes the same side whatever way up is said to be along it.
    let post = made(&[circle(0.0, 0.0, 5.0)], start, &[Run::Line(at([0.0, 0.0, 50.0]))], Dir3::Z);
    close(post.body.measures().volume, PI * 25.0 * 50.0, 1e-14);
}

#[test]
fn each_run_names_its_faces_and_lines_that_go_on_straight_are_one() {
    let runs = [[0.0, 50.0, 0.0], [0.0, 90.0, 0.0], [0.0, 90.0, 80.0]].map(|p| Run::Line(at(p)));
    let bar = made(&[straight(&rect(-5.0, -5.0, 5.0, 5.0))], Point3::ORIGIN, &runs, Dir3::Z);
    let of = |span: usize| -> Vec<usize> {
        let piece = |s: &Source| match *s {
            Source::Along { ring: 0, span: own, piece } if own == span => Some(piece),
            _ => None,
        };
        bar.sources.iter().filter_map(piece).collect()
    };
    assert!((0..4).all(|span| of(span) == [0, 2]), "{:?}", bar.sources);
}

#[test]
fn what_cannot_be_carried_is_told_by_its_run() {
    let bar = [circle(0.0, 0.0, 20.0)];
    let told = |points: &[[f64; 3]], radius: f64| {
        let (from, runs, _) = bent(points, radius);
        carried(&bar, from, &runs, Dir3::Z).unwrap_err()
    };
    let straight = |points: &[[f64; 3]]| {
        let runs: Vec<Run> = points[1..].iter().map(|p| Run::Line(at(*p))).collect();
        carried(&bar, at(points[0]), &runs, Dir3::Z).unwrap_err()
    };
    let corner = [[0.0, 0.0, 0.0], [500.0, 0.0, 0.0], [500.0, 0.0, 500.0]];
    assert_eq!(told(&corner, 20.0), Uncarried::Wide { piece: 1, radius: 20.0 });
    assert_eq!(straight(&[[0.0; 3], [500.0, 0.0, 0.0], [100.0, 0.0, 0.0]]), Uncarried::Back { corner: 1 });
    assert_eq!(straight(&[[0.0; 3], [500.0, 0.0, 0.0], [500.0, 0.0, 0.0]]), Uncarried::Short { piece: 1 });
    // Between two corners the middle line is all used up.
    let tight = [[0.0, 0.0, 0.0], [500.0, 0.0, 0.0], [500.0, 30.0, 0.0], [0.0, 30.0, 0.0]];
    assert_eq!(straight(&tight), Uncarried::Cut { piece: 1 });
    // An arc that goes on another way than the line before it came.
    let quarter = Run::Arc { center: at([400.0, 0.0, 0.0]), axis: Dir3::Z, to: at([400.0, 100.0, 0.0]) };
    let runs = [Run::Line(at([500.0, 0.0, 0.0])), quarter];
    assert_eq!(carried(&bar, Point3::ORIGIN, &runs, Dir3::Z).unwrap_err(), Uncarried::Bent { corner: 1 });
    let aside = Run::Arc { center: at([0.0, 100.0, 0.0]), axis: Dir3::Z, to: at([120.0, 100.0, 0.0]) };
    assert_eq!(carried(&bar, Point3::ORIGIN, &[aside], Dir3::Z).unwrap_err(), Uncarried::Aside { piece: 0 });
    assert_eq!(carried(&bar, Point3::ORIGIN, &[], Dir3::Z).unwrap_err(), Uncarried::Short { piece: 0 });
}

#[test]
fn a_rail_may_curl_back_beside_itself() {
    // Three quarters round, so that its end looks at the line it came along.
    let curl = |radius: f64| {
        let round = Run::Arc { center: at([500.0, radius, 0.0]), axis: Dir3::Z, to: at([500.0 - radius, radius, 0.0]) };
        carried(&[circle(0.0, 0.0, 20.0)], Point3::ORIGIN, &[Run::Line(at([500.0, 0.0, 0.0])), round], Dir3::Z)
    };
    close(curl(100.0).unwrap().body.measures().volume, PI * 400.0 * (500.0 + 150.0 * PI), 1e-12);
    // Its end lies a millimetre off the line, and then in it.
    curl(21.0).map(|_| ()).unwrap();
    assert_eq!(curl(20.0).unwrap_err(), Uncarried::Wide { piece: 1, radius: 20.0 });
}

#[test]
fn a_way_that_crosses_itself_is_told_by_the_two_runs_that_meet() {
    // Out, up, back and down through where it went out.
    let loops = [[0.0, 0.0, 0.0], [900.0, 0.0, 0.0], [900.0, 0.0, 500.0], [400.0, 0.0, 500.0], [400.0, 0.0, -300.0]];
    let (from, runs, _) = bent(&loops, 60.0);
    let bar = [circle(0.0, 0.0, 20.0)];
    let crosses = carried(&bar, from, &runs, Dir3::Z).unwrap_err();
    assert_eq!(crosses, Uncarried::Crosses { pieces: [0, 6] });
    assert_eq!(crosses.to_string(), "pieces 1 and 7 of the path meet: it crosses itself, or comes too near");
    // Beside each other they are sound.
    let mut clear = loops;
    clear[3] = [400.0, 60.0, 500.0];
    clear[4] = [400.0, 60.0, -300.0];
    let (from, runs, long) = bent(&clear, 60.0);
    close(made(&bar, from, &runs, Dir3::Z).body.measures().volume, PI * 400.0 * long, 1e-12);
}

/// A coil about z from beside its foot on: how far its middle is out, how much it rises a turn, and how often it goes round.
fn coil(out: f64, pitch: f64, turns: f64) -> (Point3, [Run; 1], f64) {
    let run = Run::Helix { center: Point3::ORIGIN, axis: Dir3::Z, angle: turns * TAU, climb: pitch / TAU };
    (at([out, 0.0, 0.0]), [run], turns * Vec2::new(TAU * out, pitch).length())
}

#[test]
fn a_spring_holds_its_bar_times_the_length_of_its_middle() {
    for (out, pitch, turns) in [(30.0, 12.0, 6.0), (30.0, 12.0, 0.4), (30.0, -40.0, 2.5), (8.0, 90.0, 1.25)] {
        let (from, runs, long) = coil(out, pitch, turns);
        let round = made(&[circle(0.0, 0.0, 4.0)], from, &runs, Dir3::Z);
        close(round.body.measures().volume, PI * 16.0 * long, 1e-10);
        // Its middle lies on the way, so its skin is its rim times that length too.
        close(round.body.measures().area, TAU * 4.0 * long + 2.0 * PI * 16.0, 1e-10);
        let tube = made(&[circle(0.0, 0.0, 4.0), circle(0.0, 0.0, 2.5)], from, &runs, Dir3::Z);
        close(tube.body.measures().volume, PI * (16.0 - 6.25) * long, 1e-10);
        let square = made(&[straight(&rect(-3.0, -4.0, 3.0, 4.0))], from, &runs, Dir3::Z);
        close(square.body.measures().volume, 48.0 * long, 1e-10);
    }
}

#[test]
fn a_rail_goes_on_from_its_flight_into_the_coil_of_a_winding_stair() {
    // Along y, then round and up, and on the way it came out of the coil.
    let (radius, climb) = (600.0, 250.0);
    let steep = Dir3::new(Point3::new(0.0, radius, climb).to_vec()).unwrap();
    let foot = at([radius, 0.0, 0.0]);
    let before = foot - steep * 900.0;
    let end = at([radius * cos(3.9), radius * sin(3.9), climb * 3.9]);
    let on = Dir3::new(Point3::new(-radius * sin(3.9), radius * cos(3.9), climb).to_vec()).unwrap();
    let round = Run::Helix { center: Point3::ORIGIN, axis: Dir3::Z, angle: 3.9, climb };
    let runs = [Run::Line(foot), round, Run::Line(end + on * 700.0)];
    let long = 900.0 + 3.9 * Vec2::new(radius, climb).length() + 700.0;
    for (rings, area) in
        [(vec![circle(0.0, 0.0, 21.0)], PI * 441.0), (vec![straight(&rect(-20.0, -30.0, 20.0, 30.0))], 2400.0)]
    {
        let rail = made(&rings, before, &runs, Dir3::Z);
        close(rail.body.measures().volume, area * long, 1e-10);
        let named = |piece: usize| rail.sources.contains(&Source::Along { ring: 0, span: 0, piece });
        assert!((0..3).all(named) && !named(3));
    }
}

#[test]
fn a_coil_that_meets_itself_or_its_axis_is_told() {
    let bar = [circle(0.0, 0.0, 4.0)];
    let (from, runs, _) = coil(30.0, 7.5, 3.0);
    let crowded = carried(&bar, from, &runs, Dir3::Z).unwrap_err();
    assert_eq!(crowded, Uncarried::Crowded { piece: 0 });
    assert_eq!(crowded.to_string(), "piece 1 of the path winds so close that one turn meets the next");
    let (from, runs, _) = coil(30.0, 8.2, 3.0);
    made(&bar, from, &runs, Dir3::Z);
    let (from, runs, _) = coil(3.0, 40.0, 1.0);
    assert_eq!(carried(&bar, from, &runs, Dir3::Z).unwrap_err(), Uncarried::Wide { piece: 0, radius: 3.0 });
    // A coil that goes on through its own turns.
    let (from, runs, _) = coil(30.0, 12.0, 2.0);
    let on = Dir3::new(Point3::new(0.0, 30.0, 12.0 / TAU).to_vec()).unwrap();
    let down = [runs[0], Run::Line(from + Dir3::Z * 24.0 + on * 60.0)];
    made(&bar, from, &down, Dir3::Z);
}
