//! Measures against closed forms.

use crate::rig::{cuboid, faces, facing, frame, inside_out, moved, prism, rect, with};
use ludwig_kernel::Body;
use ludwig_math::transform::Transform;
use ludwig_math::vec::{Dir3, Point3, Vec3};

fn close(a: f64, b: f64, within: f64) {
    assert!((a - b).abs() <= within, "{a} for {b}");
}

#[test]
fn the_flat_frame_measures_as_the_contract_says() {
    for (left, right, net, volume) in
        [(110.0, 1090.0, 583_600.0, 52_524_000.0), (100.0, 1100.0, 560_000.0, 50_400_000.0)]
    {
        let draft = frame(left, right);
        let (front, sides) = (facing(&draft, 0.0, 0.0, 1.0), 2.0 * (1200.0 + 1450.0 + (right - left) + 1180.0) * 90.0);
        let m = Body::new(draft.clone()).unwrap();
        assert_eq!(m.face_area(front), Some(net));
        assert_eq!(m.face_area(99), None);
        assert_eq!(m.measures().volume, volume);
        assert_eq!(m.measures().area, 2.0 * net + sides);
        // Symmetric about x = 600; in y the opening's centre, 790, pulls the frame's down from 725.
        let y = (1200.0 * 1450.0 * 725.0 - (right - left) * 1180.0 * 790.0) / net;
        let c = m.measures().centroid;
        assert!(c.distance(Point3::new(600.0, y, 45.0)) < 1e-9, "{c:?}");
        // Turned and carried 8.5 km off, it measures the same.
        let turn = Transform::rotation(Point3::ORIGIN, Dir3::new(Vec3::new(1.0, 2.0, 3.0)).unwrap(), 33.1);
        let place = turn.then(&Transform::translation(Vec3::new(8.5e6, -8.5e6, 100.0)));
        let far = Body::new(moved(draft, &place)).unwrap().measures();
        close(far.volume / volume, 1.0, 1e-11);
        assert!(far.centroid.distance(place.apply_point(c)) < 1e-6);
    }
}

#[test]
fn slopes_and_cavities_measure_by_their_formulas() {
    // A corner cut off a cube: a sixth of the box on its three edges.
    let corner = [(0.0, 0.0, 0.0), (6.0, 0.0, 0.0), (0.0, 5.0, 0.0), (0.0, 0.0, 4.0)];
    let m = Body::new(faces(&corner, &[&[0, 2, 1], &[0, 1, 3], &[0, 3, 2], &[1, 2, 3]])).unwrap().measures();
    close(m.volume, 20.0, 1e-13);
    assert!(m.centroid.distance(Point3::new(1.5, 1.25, 1.0)) < 1e-14);
    let slope = 0.5 * Vec3::new(20.0, 24.0, 30.0).length();
    close(m.area, 15.0 + 12.0 + 10.0 + slope, 1e-13);
    // A 4 × 3 × 2 box round a 2 × 1 × 1 room.
    let room =
        Body::new(with(cuboid(), inside_out(prism(&rect(1.0, 1.0, 3.0, 2.0), &[], 0.5, 1.0)))).unwrap().measures();
    assert_eq!((room.volume, room.area), (22.0, 52.0 + 10.0));
    assert!(room.centroid.distance(Point3::new(2.0, 1.5, 1.0)) < 1e-14);
}

/// The same bits on every target (`docs/KERNEL.md` "Determinism").
#[test]
fn a_turned_frame_measures_the_same_bits_everywhere() {
    let turn = Transform::rotation(Point3::new(3.0, 1.0, 4.0), Dir3::new(Vec3::new(1.0, 2.0, 3.0)).unwrap(), 17.3);
    let m = Body::new(moved(frame(110.0, 1090.0), &turn)).unwrap().measures();
    let bits = [m.volume, m.area, m.centroid.x, m.centroid.y, m.centroid.z].map(f64::to_bits);
    let pinned = [
        0x4189_0b9f_0000_0007,
        0x413f_0568_0000_0002,
        0x407b_bc4a_25a6_f090,
        0x4086_85a8_5828_391c,
        0x402c_261a_3703_1412,
    ];
    assert_eq!(bits, pinned, "{bits:#x?}");
}
