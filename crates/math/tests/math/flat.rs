//! The plane of corners in space, and what is told of corners that lie in none.

use ludwig_math::flat::{LAID, Unflat, flat};
use ludwig_math::tol::Tol;
use ludwig_math::vec::{Dir3, Point3, Vec3};
use proptest::prelude::*;

const T: Tol = Tol::RESOLUTION;

fn at(all: &[(f64, f64, f64)]) -> Vec<Point3> {
    all.iter().map(|(x, y, z)| Point3::new(*x, *y, *z)).collect()
}

#[test]
fn corners_in_no_plane_are_told_with_how_far_off_they_are() {
    let lifted = |by: f64| at(&[(0.0, 0.0, 0.0), (1000.0, 0.0, 0.0), (1000.0, 1000.0, by), (0.0, 1000.0, 0.0)]);
    // One corner of a square lifted: the plane between leaves each a quarter of that off.
    let Unflat::Bent { off, .. } = flat(&lifted(4.0), T).unwrap_err() else { panic!("bent") };
    assert!((off - 1.0).abs() < 1e-4, "{off}");
    assert!(flat(&lifted(0.03), T).is_ok(), "less than a hundredth of a mm");
    assert!(flat(&lifted(0.05), T).is_err());
    for few in
        [vec![], at(&[(0.0, 0.0, 0.0), (1.0, 0.0, 0.0)]), at(&[(0.0, 0.0, 0.0), (1.0, 1.0, 1.0), (2.0, 2.0, 2.0)])]
    {
        assert_eq!(flat(&few, T).unwrap_err(), Unflat::Line);
    }
}

proptest! {
    /// Anywhere and any way round, started at any corner, the corners lie on their plane, which looks to where they go left.
    #[test]
    fn any_flat_corners_lie_on_their_plane(
        n in (-1.0..1.0_f64, -1.0..1.0_f64, -1.0..1.0_f64), o in (-1e6..1e6_f64, -1e6..1e6_f64, -1e6..1e6_f64),
        sides in (200.0..5000.0_f64, 200.0..5000.0_f64, 0.3..1.5_f64), first in 0usize..4, back: bool,
    ) {
        prop_assume!(n.0.hypot(n.1).hypot(n.2) > 0.1);
        let z = Dir3::new(Vec3::new(n.0, n.1, n.2)).unwrap();
        let aside = if z.vec().x.abs() < 0.5 { Vec3::new(1.0, 0.0, 0.0) } else { Vec3::new(0.0, 1.0, 0.0) };
        let x = Dir3::new(z.vec().cross(aside)).unwrap();
        let y = z.vec().cross(x.vec());
        let (wide, deep, share) = sides;
        let place = |(u, v): (f64, f64)| Point3::new(o.0, o.1, o.2) + x.vec() * u + y * v;
        let mut corners: Vec<_> = [(0.0, 0.0), (wide, 0.0), (wide * share, deep), (0.0, deep)].map(place).to_vec();
        corners.rotate_left(first);
        if back {
            corners.reverse();
        }
        let frame = flat(&corners, T).unwrap();
        let way = if back { -1.0 } else { 1.0 };
        prop_assert!(frame.z().dot(z) * way > 1.0 - 1e-9);
        for p in &corners {
            prop_assert!(frame.to_local(*p).z.abs() < LAID * 1e-4);
            prop_assert!(frame.at_uv(frame.to_uv(*p)).distance(*p) < LAID * 1e-4);
        }
    }
}
