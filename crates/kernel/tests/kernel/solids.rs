//! Bodies that are solids, and how their parts join.

use crate::rig::{Ring, cuboid, frame, inside_out, moved, prism, rect, shuffled, with};
use ludwig_kernel::{Body, Counts};
use ludwig_math::transform::Transform;
use ludwig_math::vec::{Dir3, Point3, Vec3};
use proptest::prelude::*;

#[test]
fn a_box_and_a_frame_round_an_opening_have_the_parts_they_should() {
    let b = Body::new(cuboid()).unwrap();
    assert_eq!(b.counts(), Counts { vertices: 8, edges: 12, faces: 6, holes: 0, shells: 1 });
    assert_eq!(b.genus(), 0);
    let f = Body::new(frame(110.0, 1090.0)).unwrap();
    assert_eq!(f.counts(), Counts { vertices: 16, edges: 24, faces: 10, holes: 2, shells: 1 });
    assert_eq!(f.genus(), 1);
    // Every edge joins two faces, and each side of the opening meets its two neighbours and both caps.
    let joints: Vec<_> = f.joints().collect();
    assert_eq!(joints.len(), 24);
    assert!(joints.iter().all(|j| j.ends[0] < j.ends[1] && j.faces[0] != j.faces[1]));
    for side in 4..8 {
        assert_eq!(joints.iter().filter(|j| j.faces.contains(&side)).count(), 4);
    }
}

#[test]
fn a_cavity_and_two_parts_side_by_side_are_solids_too() {
    let room = with(cuboid(), inside_out(prism(&rect(1.0, 1.0, 3.0, 2.0), &[], 0.5, 1.0)));
    let b = Body::new(room.clone()).unwrap();
    assert_eq!((b.counts().shells, b.genus()), (2, 0));
    // Something standing free in the cavity is solid again.
    let inner = with(room, prism(&rect(1.5, 1.2, 2.5, 1.8), &[], 0.7, 0.5));
    assert_eq!(Body::new(inner).unwrap().counts().shells, 3);
    let apart = with(cuboid(), prism(&rect(4.1, 0.0, 6.0, 3.0), &[], 0.0, 2.0));
    assert_eq!(Body::new(apart).unwrap().counts().shells, 2);
}

/// A ring round the origin: one radius a direction, so it never crosses itself.
fn star(radii: &[f64]) -> Ring {
    let turn = std::f64::consts::TAU / radii.len() as f64;
    radii.iter().enumerate().map(|(i, r)| (r * (i as f64 * turn).cos(), r * (i as f64 * turn).sin())).collect()
}

fn area(r: &Ring) -> f64 {
    let next = |i: usize| r[(i + 1) % r.len()];
    (0..r.len()).map(|i| r[i].0 * next(i).1 - next(i).0 * r[i].1).sum::<f64>() / 2.0
}

proptest! {
    /// Any prism with an opening, turned anywhere in model space and listed in any order, is one solid with one way
    /// through and the volume of its profile times its height.
    #[test]
    fn a_turned_prism_with_an_opening_is_a_solid(
        outer in prop::collection::vec(600.0..5000.0f64, 5..14), inner in prop::collection::vec(50.0..400.0f64, 3..9),
        height in 10.0..9000.0f64, axis in (-1.0..1.0f64, -1.0..1.0f64, 0.1..1.0f64), degrees in -180.0..180.0f64,
        far in -8.0e6..8.0e6f64, seed in any::<u64>(),
    ) {
        // A few directions leave a wide outline close to the centre, so the opening keeps to the middle.
        let near = 0.8 * (std::f64::consts::PI / outer.len() as f64).cos() * 600.0 / 400.0;
        let inner: Vec<f64> = inner.iter().map(|r| r * near.min(1.0)).collect();
        let (outline, opening) = (star(&outer), star(&inner));
        let turn = Transform::rotation(Point3::new(700.0, -300.0, 50.0), Dir3::new(Vec3::new(axis.0, axis.1, axis.2)).unwrap(), degrees);
        let place = turn.then(&Transform::translation(Vec3::new(far, -far, 0.5 * far)));
        let draft = shuffled(&moved(prism(&outline, std::slice::from_ref(&opening), 0.0, height), &place), seed);
        let body = Body::new(draft).map_err(|f| TestCaseError::fail(format!("{f:?}")))?;
        prop_assert_eq!((body.counts().shells, body.genus()), (1, 1));
        let want = (area(&outline) - area(&opening)) * height;
        prop_assert!((body.measures().volume / want - 1.0).abs() < 1e-9, "{} for {want}", body.measures().volume);
    }
}
