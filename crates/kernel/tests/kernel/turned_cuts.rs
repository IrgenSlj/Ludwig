//! Turned bodies cut by a plane: level, and through the axis.

use crate::rig::{circle, straight};
use crate::turns::{about_y, half, outline, ring};
use ludwig_kernel::{CutArc, Section, sweep};
use ludwig_math::curve::Plane;
use ludwig_math::tol::Tol;
use ludwig_math::transform::{Frame, Transform};
use ludwig_math::vec::{Dir3, Point3, Vec3};
use proptest::prelude::*;
use std::f64::consts::PI;

const UP: Dir3 = Dir3::Y;

pub fn close(a: f64, b: f64, within: f64) {
    assert!((a - b).abs() <= within * b.abs().max(1.0), "{a} for {b}");
}

/// How long the pieces of a section are, arcs along their curve.
pub fn length(s: &Section) -> f64 {
    let one = |l: &ludwig_kernel::CutLoop, i: usize| match &l.arcs[i] {
        Some(CutArc::Round(a)) => a.sweep * a.circle.radius,
        Some(CutArc::Oval(a)) => a.length(),
        Some(CutArc::Bent(_)) => unreachable!("not in these cuts"),
        None => l.points[i].distance(l.points[(i + 1) % l.points.len()]),
    };
    s.loops.iter().flat_map(|l| (0..l.points.len()).map(move |i| one(l, i))).sum()
}

/// The plane through the axis that looks this way round it, from the direction of angle 0.
fn along(angle: f64) -> Plane {
    Plane::new(Point3::new(0.0, 3.0, 0.0), Dir3::new(Vec3::new(angle.cos(), 0.0, -angle.sin())).unwrap())
}

#[test]
fn a_ball_is_cut_in_whole_circles() {
    let ball = about_y(&[half(5.0, 2.0)], None).unwrap().body;
    let level = |y: f64| ball.section(&Plane::new(Point3::new(1.0, y, 7.0), UP)).unwrap();
    let s = level(5.0);
    assert_eq!(s.loops.len(), 1);
    close(s.area, 16.0 * PI, 1e-14);
    close(length(&s), 8.0 * PI, 1e-14);
    close(level(2.0).area, 25.0 * PI, 1e-14);
    assert!(level(-3.0).loops.is_empty() && level(7.0).loops.is_empty() && level(8.0).loops.is_empty());
    // Through the axis every way round, at the border of its two halves too, where the plane meets no edge at all.
    for k in 0..16 {
        let s = ball.section(&along(f64::from(k) * PI / 8.0)).unwrap();
        assert_eq!(s.loops.len(), 1, "{k}");
        close(s.area, 25.0 * PI, 1e-13);
        close(length(&s), 10.0 * PI, 1e-13);
    }
    let beside = Plane::new(Point3::new(1.0, 0.0, 0.0), Dir3::X);
    close(ball.section(&beside).unwrap().area, 24.0 * PI, 1e-13);
    assert!(ball.section(&Plane::new(Point3::new(6.0, 0.0, 0.0), Dir3::X)).unwrap().loops.is_empty());
}

#[test]
fn a_cone_and_a_ring_are_cut_by_their_formulas() {
    let cone = about_y(&[straight(&vec![(0.0, 0.0), (3.0, 0.0), (0.0, 4.0)])], None).unwrap().body;
    let level = |y: f64| cone.section(&Plane::new(Point3::new(0.0, y, 0.0), UP)).unwrap();
    close(level(0.0).area, 9.0 * PI, 1e-14);
    close(level(2.0).area, 2.25 * PI, 1e-14);
    assert!(level(4.0).loops.is_empty());
    let torus = about_y(&[circle(10.0, 1.0, 3.0)], None).unwrap().body;
    let level = |y: f64| torus.section(&Plane::new(Point3::new(0.0, y, 0.0), UP)).unwrap();
    let s = level(1.0);
    assert_eq!(s.loops.len(), 2);
    close(s.area, (169.0 - 49.0) * PI, 1e-14);
    // On the floor it only touches, all along a circle.
    assert!(level(-2.0).loops.is_empty() && level(4.0).loops.is_empty());
    for k in 0..16 {
        let angle = f64::from(k) * PI / 8.0;
        let s = cone.section(&along(angle)).unwrap();
        assert_eq!(
            (s.loops.len(), s.loops[0].points.len()),
            (1, 3),
            "{k}: down the side, across the foot, up to the tip"
        );
        close(s.area, 12.0, 1e-13);
        close(length(&s), 16.0, 1e-13);
        let s = torus.section(&along(angle)).unwrap();
        assert_eq!(s.loops.len(), 2);
        close(s.area, 18.0 * PI, 1e-13);
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1000))]

    /// Where the prism on the outline is cut from `a` to `b`, the turned body has a ring of area `π (b² − a²)`.
    #[test]
    fn a_level_cut_is_the_rings_of_the_outline(r in outline(), y in -5.0..200.0f64, corner in 0usize..12, angle in 0.1..6.2f64, whole in any::<bool>(), down in any::<bool>()) {
        // At a corner's own height too.
        let y = r.get(corner).map_or(y, |((_, y), _)| *y);
        let n = if down { -UP } else { UP };
        let flat = sweep(&[ring(&r)], &Frame::new(Point3::ORIGIN, Dir3::Z, Some(Dir3::X)), 10.0, Tol::RESOLUTION).unwrap().body;
        let plane = Plane::new(Point3::new(0.0, y, 0.0), n);
        let mut want = 0.0;
        for l in flat.section(&plane).unwrap().loops {
            let (a, b) = l.points.iter().fold((f64::MAX, 0.0f64), |(a, b), p| (a.min(p.x), b.max(p.x)));
            want += 0.5 * (b * b - a * a) * if whole { 2.0 * PI } else { angle };
        }
        let body = about_y(&[r], (!whole).then_some(angle)).unwrap().body;
        let got = body.section(&plane).unwrap().area;
        prop_assert!((got - want).abs() <= 1e-9 * want.max(1.0), "{got} for {want}");
    }

    /// A plane through the axis shows the outline on each side where there is solid.
    #[test]
    fn a_cut_through_the_axis_is_the_outline_on_each_side(r in outline(), angle in 0.1..6.2f64, whole in any::<bool>(), at in 0.0..6.25f64, own in 0u8..4) {
        // At the borders of the faces too, just above which there may be solid or none.
        let at = match own { 0 => 0.0, 1 if !whole => angle, _ => at };
        let area = crate::turns::moments(&r).area.abs();
        let body = about_y(&[r], (!whole).then_some(angle)).unwrap().body;
        // It looks along the angle `at`, so it cuts at a quarter turn from there, either way.
        let normal = Plane::new(Point3::new(0.0, 3.0, 0.0), Dir3::new(Vec3::new(-at.sin(), 0.0, -at.cos())).unwrap());
        for t in [Transform::IDENTITY, Transform::rotation(Point3::new(1.0, 2.0, 3.0), Dir3::new(Vec3::new(1.0, 2.0, 3.0)).unwrap(), 40.0)] {
            let plane = Plane::new(t.apply_point(normal.origin()), t.apply_dir(normal.normal()));
            let got = body.placed(&t).unwrap().section(&plane).unwrap().area;
            // Just above the plane at `at` the angle is a hair more, and opposite a hair less.
            let turn = if whole { 2.0 * PI } else { angle };
            let other = if at < PI { at + PI } else { at - PI };
            let sides = f64::from(at < turn - 1e-7) + f64::from(other > 1e-7 && other < turn + 1e-7);
            prop_assert!((got - sides * area).abs() <= 1e-7 * area, "{got} for {sides} of {area}");
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig { max_global_rejects: 200_000, ..ProptestConfig::with_cases(1000) })]

    /// A plane a hair off the axis, or a hair turned from a border, is cut right or refused by name, never wrong.
    #[test]
    fn a_plane_a_hair_off_is_cut_right_or_refused(r in outline(), angle in 0.1..6.2f64, whole in any::<bool>(), aside in -9i32..0, turned in -10i32..0, end in any::<bool>(), swap in any::<(bool, bool, bool)>()) {
        // Else it crosses the border within the outline, and a part of the outline is right.
        prop_assume!(!(-2..3).contains(&(aside - turned)));
        // At the tolerance itself some corners count as on the plane and some do not, and the cut goes between them.
        prop_assume!(aside != -6);
        // Nor may the other border lie so near to straight across that the plane leaves through that.
        prop_assume!(whole || (angle - PI).abs() > 0.2);
        // A plane beside the axis enters a part turn through its other border, this far out: nothing is cut before that.
        let lost = if whole { 0.0 } else { 10f64.powi(aside) / angle.sin().abs() };
        prop_assume!(lost < 0.2);
        let area = crate::turns::moments(&r).area.abs();
        let body = about_y(&[r], (!whole).then_some(angle)).unwrap().body;
        let sign = |b: bool| if b { 1.0 } else { -1.0 };
        let border = if whole { PI * f64::from(end) } else if end { angle } else { 0.0 };
        let at = border + sign(swap.0) * 10f64.powi(turned);
        let n = Dir3::new(Vec3::new(-at.sin(), 0.0, -at.cos()) * sign(swap.2)).unwrap();
        let plane = Plane::new(Point3::ORIGIN + n * (sign(swap.1) * 10f64.powi(aside)), n);
        if let Ok(s) = body.section(&plane) {
            let sides = s.area / area;
            // A plane beside the axis cuts a little less than the outline on each side.
            let near = 1e-3 + 0.1 * 10f64.powi(aside) + lost;
            prop_assert!((sides - sides.round()).abs() < near && sides < 2.1, "{sides}");
        }
    }
}
