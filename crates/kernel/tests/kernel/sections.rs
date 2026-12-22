//! Bodies cut by planes: closed forms, planes through corners and faces, and areas that add up to the volume.

use crate::rig::{Ring, cuboid, faces, frame, inside_out, moved, prism, rect, shuffled, star, with};
use ludwig_kernel::{Body, Draft, Section, Unclear};
use ludwig_math::curve::Plane;
use ludwig_math::sorted::sort_by;
use ludwig_math::tol::Tol;
use ludwig_math::transform::Transform;
use ludwig_math::vec::{Dir3, Point3, Vec3};
use proptest::prelude::*;

fn level(z: f64) -> Plane {
    Plane::new(Point3::new(0.0, 0.0, z), Dir3::Z)
}

/// A section, each of whose pieces must have a length.
fn cut(d: &Draft, plane: &Plane) -> Section {
    let s = Body::new(d.clone()).unwrap().section(plane).unwrap();
    for l in &s.loops {
        assert!(l.points.len() > 2 && l.points.len() == l.faces.len() && l.arcs == vec![None; l.points.len()]);
        assert!((0..l.points.len()).all(|i| l.points[i] != l.points[(i + 1) % l.points.len()]), "{l:?}");
    }
    s
}

/// The number of loops and the area.
fn sum(s: &Section) -> (usize, f64) {
    (s.loops.len(), s.area)
}

#[test]
fn the_flat_frame_cuts_as_the_contract_says() {
    for (left, right, net) in [(110.0, 1090.0, 583_600.0), (100.0, 1100.0, 560_000.0)] {
        let s = cut(&frame(left, right), &level(45.0));
        assert_eq!(sum(&s), (2, net));
        assert_eq!(s.loops.iter().map(|l| l.points.len()).collect::<Vec<_>>(), [4, 4]);
        // The outline's pieces lie on the outer sides, the opening's on its own, and each point is on both its faces.
        let b = Body::new(frame(left, right)).unwrap();
        for l in &s.loops {
            assert!(l.faces.iter().all(|f| *f < 4) || l.faces.iter().all(|f| (4..8).contains(f)));
            for (i, f) in l.faces.iter().enumerate() {
                let plane = b.face_surface(*f).unwrap().plane().unwrap();
                assert_eq!(plane.signed_distance(l.points[i]), 0.0);
                assert_eq!(plane.signed_distance(l.points[(i + 1) % l.points.len()]), 0.0);
            }
        }
    }
}

#[test]
fn a_plane_on_a_face_cuts_just_above_it() {
    let f = frame(110.0, 1090.0);
    let up = |y: f64| Plane::new(Point3::new(0.0, y, 0.0), Dir3::Y);
    let down = |y: f64| up(y).reversed();
    let (wall, jambs) = (1200.0 * 90.0, 220.0 * 90.0);
    // At the base, the sill, the head and the top: what stands on the plane, and from the other side what hangs below.
    for (y, over, under) in [
        (0.0, (1, wall), (0, 0.0)),
        (200.0, (2, jambs), (1, wall)),
        (1380.0, (1, wall), (2, jambs)),
        (1450.0, (0, 0.0), (1, wall)),
    ] {
        assert_eq!(sum(&cut(&f, &up(y))), over, "above {y}");
        assert_eq!(sum(&cut(&f, &down(y))), under, "below {y}");
        // Within the tolerance is on the plane.
        assert_eq!(cut(&f, &up(y + 9e-7)).loops.len(), over.0);
        assert_eq!(cut(&f, &up(y - 9e-7)).loops.len(), over.0);
    }
    assert_eq!(sum(&cut(&f, &up(-5.0))), (0, 0.0));
}

#[test]
fn a_plane_through_a_corner_between_two_slopes_parts_or_joins_them() {
    // An M in x and y: its valley at (5, 4), its feet's notch at (5, 2).
    let m: Ring =
        vec![(0.0, 0.0), (3.0, 0.0), (5.0, 2.0), (7.0, 0.0), (10.0, 0.0), (10.0, 8.0), (5.0, 4.0), (0.0, 8.0)];
    let d = prism(&m, &[], 0.0, 3.0);
    let up = |y: f64| Plane::new(Point3::new(0.0, y, 0.0), Dir3::Y);
    assert_eq!(sum(&cut(&d, &up(4.0))), (2, 30.0), "above the valley, two parts that meet in it");
    assert_eq!(sum(&cut(&d, &up(4.0).reversed())), (1, 30.0), "below it, one");
    // A cut within its tolerance of the corner is the corner itself, a little under it or a little over.
    for y in [4.0 - 5e-7, 4.0 + 5e-7] {
        let s = cut(&d, &up(y));
        assert_eq!(s.loops.len(), 2);
        assert!(s.loops.iter().all(|l| l.points.contains(&Point3::new(5.0, 4.0, 3.0))), "{s:?}");
    }
    assert_eq!(sum(&cut(&d, &up(2.0))), (1, 30.0), "above the notch, one");
    assert_eq!(sum(&cut(&d, &up(2.0).reversed())), (2, 30.0), "below it, two");
}

#[test]
fn a_touch_is_no_section() {
    // A roof of four slopes over a square, standing up and hanging down.
    let tip = |z: f64| {
        let v = [(0.0, 0.0, 0.0), (6.0, 0.0, 0.0), (6.0, 6.0, 0.0), (0.0, 6.0, 0.0), (3.0, 3.0, z)];
        let up: [&[usize]; 5] = [&[0, 3, 2, 1], &[0, 1, 4], &[1, 2, 4], &[2, 3, 4], &[3, 0, 4]];
        let down: [&[usize]; 5] = [&[0, 1, 2, 3], &[1, 0, 4], &[2, 1, 4], &[3, 2, 4], &[0, 3, 4]];
        faces(&v, if z > 0.0 { &up } else { &down })
    };
    assert_eq!(sum(&cut(&tip(4.0), &level(4.0))), (0, 0.0));
    assert_eq!(sum(&cut(&tip(-4.0), &level(-4.0))), (0, 0.0), "standing on its tip");
    assert_eq!(sum(&cut(&tip(4.0), &level(2.0))), (1, 9.0));
    assert_eq!(sum(&cut(&tip(4.0), &level(0.0))), (1, 36.0));
    // A keel: a prism on its long edge.
    let keel = prism(&vec![(0.0, 0.0), (2.0, 2.0), (-2.0, 2.0)], &[], 0.0, 9.0);
    let along = Plane::new(Point3::ORIGIN, Dir3::Y);
    assert_eq!(sum(&cut(&keel, &along)), (0, 0.0));
    // The same with one slope in two bays, turned: the corner between them leaves the straight line by rounding.
    let v = [
        (0.0, 0.0, 0.0),
        (2.0, 2.0, 0.0),
        (-2.0, 2.0, 0.0),
        (0.0, 0.0, 4.0),
        (2.0, 2.0, 4.0),
        (0.0, 0.0, 9.0),
        (2.0, 2.0, 9.0),
        (-2.0, 2.0, 9.0),
    ];
    let bays: [&[usize]; 6] =
        [&[0, 2, 1], &[5, 6, 7], &[0, 1, 4, 3], &[3, 4, 6, 5], &[2, 0, 3, 5, 7], &[1, 2, 7, 6, 4]];
    let bays = faces(&v, &bays);
    for degrees in 1..60 {
        let turn = Transform::rotation(
            Point3::new(9e3, -2e4, 7e3),
            Dir3::new(Vec3::new(1.0, 2.0, 3.0)).unwrap(),
            degrees.into(),
        );
        let plane = Plane::new(turn.apply_point(along.origin()), turn.apply_dir(along.normal()));
        assert_eq!(sum(&cut(&moved(bays.clone(), &turn), &plane)), (0, 0.0), "{degrees}");
    }
}

#[test]
fn a_plane_through_a_corner_with_two_edges_above_it_leaves_no_empty_piece() {
    let v = [(0.0, 0.0, 0.0), (6.0, 0.0, 2.0), (0.0, 6.0, 5.0), (2.0, 1.0, 6.0)];
    let d = faces(&v, &[&[0, 2, 1], &[0, 1, 3], &[1, 2, 3], &[2, 0, 3]]);
    for seed in 0..30 {
        let s = cut(&shuffled(&d, seed), &level(2.0));
        assert!(s.loops.len() == 1 && s.loops[0].points.len() == 3, "{s:?}");
    }
}

/// Two walls that part by 3e-6 mm over 4 mm. Near where they meet, 8.5 km out, they are nearer than two numbers can be.
#[test]
fn a_notch_narrower_than_rounding_is_cut_right() {
    let m: Ring =
        vec![(0.0, 0.0), (10.0, 0.0), (10.0, 8.0), (5.0 + 1.5e-6, 8.0), (5.0, 4.0), (5.0 - 1.5e-6, 8.0), (0.0, 8.0)];
    let turn = Transform::rotation(Point3::ORIGIN, Dir3::Z, 30.0);
    let place = turn.then(&Transform::translation(Vec3::new(8.5e6, -8.5e6, 0.0)));
    let b = Body::new(moved(prism(&m, &[], 0.0, 3.0), &place)).unwrap();
    for i in 1..200 {
        let y = 4.0 + 1e-5 * f64::from(i);
        let plane = Plane::new(place.apply_point(Point3::new(0.0, y, 0.0)), place.apply_dir(Dir3::Y));
        let s = b.section(&plane).unwrap();
        assert!(s.loops.len() == 2 && (s.area - 30.0).abs() < 1e-4, "{s:?}");
    }
}

#[test]
fn rooms_and_what_stands_in_them_are_cut_too() {
    let room = with(cuboid(), inside_out(prism(&rect(1.0, 1.0, 3.0, 2.0), &[], 0.5, 1.0)));
    let d = with(room, prism(&rect(1.5, 1.2, 2.5, 1.8), &[], 0.7, 0.5));
    let is = sum(&cut(&d, &level(1.0)));
    assert!(is.0 == 3 && (is.1 - (12.0 - 2.0 + 0.6)).abs() < 1e-12, "{is:?}");
}

#[test]
fn corners_of_unlike_tolerance_the_wrong_way_round_are_refused() {
    // The first corner may be 0.5 mm off, so at 0.4 above the plane it counts as below; its neighbour at 0.3 is above.
    let v = [(0.0, 0.0, 0.4), (6.0, 0.0, 0.3), (0.0, 6.0, 0.2), (2.0, 2.0, 9.0)];
    let mut d = faces(&v, &[&[0, 2, 1], &[0, 1, 3], &[1, 2, 3], &[2, 0, 3]]);
    d.vertices[0].tol = Tol::new(0.5).unwrap();
    let e = Body::new(d).unwrap().section(&level(0.0)).unwrap_err();
    assert_eq!(e, Unclear::Corners { face: 0 });
    assert!(e.to_string().contains("face 0"));
}

#[test]
fn a_turned_section_has_the_same_bits_everywhere() {
    let turn = Transform::rotation(Point3::new(3.0, 1.0, 4.0), Dir3::new(Vec3::new(1.0, 2.0, 3.0)).unwrap(), 17.3);
    let s = cut(&moved(frame(110.0, 1090.0), &turn), &level(45.0));
    let last = s.loops.last().unwrap().points.last().unwrap();
    let bits = [s.area, last.x, last.y, last.z].map(f64::to_bits);
    let pinned = [0x4103_b293_617b_128e, 0x408a_7ac1_949d_a671, 0x4099_2b73_420a_220d, 0x4046_8000_0000_0000];
    assert_eq!(bits, pinned, "{bits:#x?}");
}

proptest! {
    /// Between the heights of two corners a section's area is a quadratic in the height, so Simpson's rule on it is
    /// exact and the slices together are the volume. The areas at the ends come from just above one height and just
    /// below the next, so every corner is cut through from both sides.
    #[test]
    fn slices_add_up_to_the_volume(
        outer in prop::collection::vec(600.0..5000.0f64, 5..12), inner in prop::collection::vec(50.0..300.0f64, 3..7),
        height in 10.0..9000.0f64, axis in (-1.0..1.0f64, -1.0..1.0f64, 0.1..1.0f64), degrees in 1.0..179.0f64,
        far in -8.0e6..8.0e6f64,
    ) {
        let near = (std::f64::consts::PI / outer.len() as f64).cos();
        let inner: Vec<f64> = inner.iter().map(|r| r * near).collect();
        let turn = Transform::rotation(Point3::ORIGIN, Dir3::new(Vec3::new(axis.0, axis.1, axis.2)).unwrap(), degrees);
        let place = turn.then(&Transform::translation(Vec3::new(far, -far, 0.5 * far)));
        let d = moved(prism(&star(&outer), &[star(&inner)], 0.0, height), &place);
        let mut z: Vec<f64> = d.vertices.iter().map(|v| v.at.z).collect();
        sort_by(&mut z, f64::total_cmp);
        let b = Body::new(d).map_err(|f| TestCaseError::fail(format!("{f:?}")))?;
        let area = |p: Plane| b.section(&p).map(|s| s.area).map_err(|e| TestCaseError::fail(e.to_string()));
        let mut volume = 0.0;
        for w in z.windows(2).filter(|w| w[1] - w[0] > 1e-5) {
            let ends = area(level(w[0]))? + area(level(w[1]).reversed())?;
            volume += (w[1] - w[0]) / 6.0 * (ends + 4.0 * area(level(w[0].midpoint(w[1])))?);
        }
        let must = b.measures().volume;
        prop_assert!((volume / must - 1.0).abs() < 1e-7, "{volume} for {must}");
    }
}
