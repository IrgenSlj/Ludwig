//! Faces as triangles: every corner used, every triangle the right way round, and their areas the face's.

use crate::rig::{Ring, cuboid, frame, moved, plane, prism, rect, shuffled, star};
use ludwig_kernel::{Body, Draft, Fineness};
use ludwig_math::transform::Transform;
use ludwig_math::vec::{Dir3, Point3, Vec3};
use proptest::prelude::*;

/// How the tests draw arcs.
const FINE: Fineness = Fineness { bow: 0.1, turn: 0.3 };

/// Checks every face of a draft's body and gives the number of triangles of each. `n` corners and `h` holes make
/// n + 2h − 2 triangles that cover the face once when all look outwards and their areas add up to its own.
fn check(d: &Draft) -> Result<Vec<usize>, TestCaseError> {
    let b = Body::new(d.clone()).map_err(|f| TestCaseError::fail(format!("{f:?}")))?;
    let drawn = b.draw(FINE).expect("a body that can be drawn");
    prop_assert_eq!(drawn.faces.len(), d.faces.len());
    let mut counts = vec![];
    for (face, f) in d.faces.iter().enumerate() {
        let (t, points) = (&drawn.faces[face].triangles, &drawn.faces[face].points);
        let corners: usize = f.loops.iter().map(Vec::len).sum();
        prop_assert_eq!(t.len(), corners + 2 * f.loops.len() - 4, "face {}", face);
        let normal = plane(f).normal().vec();
        let area = |t: &[usize; 3]| {
            let [p, q, r] = t.map(|i| points[i]);
            (q - p).cross(r - p).dot(normal) / 2.0
        };
        let must = b.face_area(face).unwrap();
        let sum: f64 = t.iter().map(area).sum();
        prop_assert!((sum / must - 1.0).abs() < 1e-9, "face {}: {} for {}", face, sum, must);
        prop_assert!(t.iter().all(|t| area(t) > -1e-9 * must), "face {}: one looks inwards", face);
        for (i, v) in f.loops.iter().flatten().enumerate() {
            prop_assert_eq!(points[i], d.vertices[v.from].at);
            prop_assert!(t.iter().flatten().any(|x| *x == i), "face {} leaves out corner {}", face, v.from);
        }
        counts.push(t.len());
    }
    Ok(counts)
}

/// A wall with `n` × `m` openings, all in line.
pub fn wall(n: usize, m: usize) -> Draft {
    let opening = |i: usize| {
        let (x, y) = (1000.0 * (i % n) as f64, 1000.0 * (i / n) as f64);
        rect(x + 200.0, y + 200.0, x + 800.0, y + 800.0)
    };
    let holes: Vec<Ring> = (0..n * m).map(opening).collect();
    prism(&rect(0.0, 0.0, 1000.0 * n as f64, 1000.0 * m as f64), &holes, 0.0, 90.0)
}

#[test]
fn plain_faces_and_one_with_an_opening() {
    assert_eq!(check(&cuboid()).unwrap(), [2; 6]);
    assert_eq!(check(&frame(110.0, 1090.0)).unwrap(), [2, 2, 2, 2, 2, 2, 2, 2, 8, 8]);
}

#[test]
fn openings_in_line_and_corners_within_a_side() {
    // Rows and columns of openings: many corners on one line, and bridges that may not run through them.
    for (n, m) in [(2, 1), (1, 3), (3, 3), (7, 5)] {
        check(&wall(n, m)).unwrap();
        // Turned, corners in line are in line but for rounding.
        for degrees in [1.0, 33.1, 90.0, 200.7] {
            let turn = Transform::rotation(Point3::ORIGIN, Dir3::new(Vec3::new(3.0, 1.0, 2.0)).unwrap(), degrees);
            let place = turn.then(&Transform::translation(Vec3::new(8.0e6, 5.0e6, -7.0e6)));
            check(&moved(wall(n, m), &place)).unwrap();
        }
    }
    // A side in three spans, a comb, and a hole that a bridge has to reach past another.
    let spans = vec![(0.0, 0.0), (2.0, 0.0), (5.0, 0.0), (9.0, 0.0), (9.0, 6.0), (4.0, 6.0), (0.0, 6.0)];
    check(&prism(&spans, &[rect(1.0, 1.0, 2.0, 5.0), rect(3.0, 1.0, 8.0, 5.0)], 0.0, 1.0)).unwrap();
    let mut comb: Ring = vec![(0.0, 0.0), (80.0, 0.0)];
    for i in (0..8).rev() {
        let x = 10.0 * f64::from(i);
        comb.extend([(x + 10.0, 50.0), (x + 9.0, 50.0), (x + 9.0, 5.0), (x + 1.0, 5.0), (x + 1.0, 50.0), (x, 50.0)]);
    }
    comb.dedup();
    // Every corner this hole sees is a blunt one that has it on the inside of one of its two sides only.
    let star = vec![
        (25.0, 2.0),
        (55.0, 281.0),
        (6.0, 21.0),
        (-395.0, 81.0),
        (-18.0, 12.0),
        (-153.0, -451.0),
        (-24.0, -21.0),
        (6.0, -137.0),
        (8.0, -21.0),
        (250.0, 6.0),
    ];
    check(&prism(&star, &[vec![(-1.0, 7.0), (-4.0, 9.0), (-6.0, 6.0)]], 0.0, 1.0)).unwrap();
    check(&prism(&comb, &[rect(3.0, 1.0, 77.0, 2.0), rect(3.0, 3.0, 77.0, 4.0)], 0.0, 1.0)).unwrap();
}

proptest! {
    #[test]
    fn any_outline_with_any_holes(
        outer in prop::collection::vec(3000.0..9000.0f64, 5..16),
        holes in prop::collection::vec(prop::collection::vec(60.0..480.0f64, 3..9), 0..9),
        axis in (-1.0..1.0f64, -1.0..1.0f64, 0.1..1.0f64), degrees in -180.0..180.0f64, far in -8.0e6..8.0e6f64,
        seed in any::<u64>(),
    ) {
        // Holes on a grid of 1,000 mm that the narrowest outline still surrounds.
        let at = |(i, r): (usize, &Vec<f64>)| -> Ring {
            let (x, y) = (1000.0 * (i % 3) as f64 - 1000.0, 1000.0 * (i / 3) as f64 - 1000.0);
            star(r).into_iter().map(|p| (0.55 * p.0 + 0.6 * x, 0.55 * p.1 + 0.6 * y)).collect()
        };
        let near = (std::f64::consts::PI / outer.len() as f64).cos();
        let outer: Vec<f64> = outer.iter().map(|r| r.max(1300.0 / near)).collect();
        let holes: Vec<Ring> = holes.iter().enumerate().map(at).collect();
        let turn = Transform::rotation(Point3::ORIGIN, Dir3::new(Vec3::new(axis.0, axis.1, axis.2)).unwrap(), degrees);
        let place = turn.then(&Transform::translation(Vec3::new(far, -far, 0.5 * far)));
        check(&shuffled(&moved(prism(&star(&outer), &holes, 0.0, 300.0), &place), seed))?;
    }
}

/// Run by hand for the time it takes: `cargo test --release -p ludwig-kernel -- --ignored --nocapture wall`.
#[test]
#[ignore = "a measurement"]
fn a_wall_of_900_openings_takes() {
    let b = Body::new(wall(30, 30)).unwrap();
    let t = std::time::Instant::now();
    let n = b.draw(FINE).unwrap().faces.last().unwrap().triangles.len();
    println!("{n} triangles in {:?}", t.elapsed());
    let t = std::time::Instant::now();
    let plane = ludwig_math::curve::Plane::new(Point3::new(0.0, 0.0, 45.0), Dir3::Z);
    println!("{} loops cut in {:?}", b.section(&plane).unwrap().loops.len(), t.elapsed());
}
