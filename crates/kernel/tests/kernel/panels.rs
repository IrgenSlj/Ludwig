//! Panels from their corners in space: flat panes of a glazed roof, and what is told of corners that lie in no plane.

use crate::winds::close;
use ludwig_kernel::{Source, Surface, Unpanelled, panel};
use ludwig_math::tol::Tol;
use ludwig_math::vec::{Dir3, Point3, Vec3};
use proptest::prelude::*;

const T: Tol = Tol::RESOLUTION;

fn at(all: &[(f64, f64, f64)]) -> Vec<Point3> {
    all.iter().map(|(x, y, z)| Point3::new(*x, *y, *z)).collect()
}

#[test]
fn a_glazed_roof_has_a_pane_for_each_slope() {
    // Over 6 m by 4 m, its ridge 2 m long and 1.5 m up: two sides of four corners, and two of three.
    let (a, b, c, d) = ((0.0, 0.0, 0.0), (6000.0, 0.0, 0.0), (6000.0, 4000.0, 0.0), (0.0, 4000.0, 0.0));
    let (e, f) = ((2000.0, 2000.0, 1500.0), (4000.0, 2000.0, 1500.0));
    for (corners, area) in [
        (vec![a, b, f, e], 0.5 * (6000.0 + 2000.0) * 2500.0),
        (vec![b, c, f], 0.5 * 4000.0 * 2500.0),
        (vec![c, d, e, f], 0.5 * (6000.0 + 2000.0) * 2500.0),
        (vec![d, a, e], 0.5 * 4000.0 * 2500.0),
    ] {
        let n = corners.len();
        let pane = panel(&at(&corners), 24.0, T).unwrap();
        close(pane.body.measures().volume, 24.0 * area, 1e-12);
        assert_eq!(pane.body.counts().faces, n + 2);
        // It is as thick towards where its corners go round to the left: here outward, and up.
        let top = pane.sources.iter().position(|s| *s == Source::End).unwrap();
        let Some(Surface::Plane(p)) = pane.body.face_surface(top) else { panic!("a flat pane") };
        assert!(p.normal().dot(Dir3::Z) > 0.5);
        // Its first corners are the ones given, to the bit or nearly so.
        for (v, own) in at(&corners).iter().enumerate() {
            assert!(pane.body.vertex(v).unwrap().at.distance(*own) < 1e-9);
        }
        // The other way it goes in.
        let inward = panel(&at(&corners), -24.0, T).unwrap();
        close(inward.body.measures().volume, 24.0 * area, 1e-12);
        assert!(inward.body.measures().centroid.z < pane.body.measures().centroid.z);
    }
}

#[test]
fn corners_in_no_plane_are_told_with_how_far_off_they_are() {
    let lifted = |by: f64| at(&[(0.0, 0.0, 0.0), (1000.0, 0.0, 0.0), (1000.0, 1000.0, by), (0.0, 1000.0, 0.0)]);
    // One corner of a square lifted: the plane between leaves each a quarter of that off.
    let Unpanelled::Bent { off, .. } = panel(&lifted(4.0), 10.0, T).unwrap_err() else { panic!("bent") };
    close(off, 1.0, 1e-4);
    assert!(panel(&lifted(4.0), 10.0, T).unwrap_err().to_string().contains("1.00 mm"));
    assert!(panel(&lifted(0.03), 10.0, T).is_ok(), "less than a hundredth of a mm");
    assert!(panel(&lifted(0.05), 10.0, T).is_err());
    for few in
        [vec![], at(&[(0.0, 0.0, 0.0), (1.0, 0.0, 0.0)]), at(&[(0.0, 0.0, 0.0), (1.0, 1.0, 1.0), (2.0, 2.0, 2.0)])]
    {
        assert_eq!(panel(&few, 10.0, T).unwrap_err(), Unpanelled::Line);
    }
    // Its outline crosses itself, and no thickness at all.
    let bow = at(&[(0.0, 0.0, 0.0), (1000.0, 0.0, 0.0), (100.0, 1000.0, 0.0), (900.0, 1200.0, 0.0)]);
    assert!(matches!(panel(&bow, 10.0, T).unwrap_err(), Unpanelled::Unsound(_)));
    assert!(matches!(panel(&lifted(0.0), 0.0, T).unwrap_err(), Unpanelled::Unsound(_)));
}

proptest! {
    /// Anywhere and any way round, started at any corner, a pane holds its area times its thickness.
    #[test]
    fn any_pane_holds_its_area_times_its_thickness(
        n in (-1.0..1.0_f64, -1.0..1.0_f64, -1.0..1.0_f64), o in (-1e6..1e6_f64, -1e6..1e6_f64, -1e6..1e6_f64),
        sides in (200.0..5000.0_f64, 200.0..5000.0_f64, 0.3..1.5_f64), thick in 4.0..60.0_f64, first in 0usize..4, back: bool,
    ) {
        prop_assume!(n.0.hypot(n.1).hypot(n.2) > 0.1);
        let z = Dir3::new(Vec3::new(n.0, n.1, n.2)).unwrap();
        let x = Dir3::new(z.vec().cross(if z.vec().x.abs() < 0.5 { Vec3::new(1.0, 0.0, 0.0) } else { Vec3::new(0.0, 1.0, 0.0) })).unwrap();
        let y = z.vec().cross(x.vec());
        let (wide, deep, share) = sides;
        let place = |(u, v): (f64, f64)| Point3::new(o.0, o.1, o.2) + x.vec() * u + y * v;
        // Two sides beside each other, one of them longer.
        let mut corners: Vec<_> = [(0.0, 0.0), (wide, 0.0), (wide * share, deep), (0.0, deep)].map(place).to_vec();
        corners.rotate_left(first);
        if back {
            corners.reverse();
        }
        let pane = panel(&corners, thick, T).unwrap();
        close(pane.body.measures().volume, thick * deep * 0.5 * wide * (1.0 + share), 1e-8);
        let out = pane.body.measures().centroid - corners[0];
        let middle = if back { -0.5 * thick } else { 0.5 * thick };
        prop_assert!((out.dot(z.vec()) - middle).abs() < 1e-6, "{} for {}", out.dot(z.vec()), middle);
    }
}
