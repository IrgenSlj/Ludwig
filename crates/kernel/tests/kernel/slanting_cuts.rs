//! Cylinders cut at a slant, in parts of ellipses.

use crate::rig::{Round, circle, moved, round_prism, shuffled};
use crate::round::{bends, petals, slot};
use crate::round_cuts::cut;
use ludwig_kernel::{Body, CutArc, CutLoop, Unclear};
use ludwig_math::area::loop_crossings;
use ludwig_math::curve::Plane;
use ludwig_math::oval::OvalArc;
use ludwig_math::sorted::sort_by;
use ludwig_math::transform::Transform;
use ludwig_math::vec::{Dir2, Dir3, Point2, Point3, Vec2, Vec3};
use proptest::prelude::*;
use std::f64::consts::PI;

fn near(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-9 * b.abs().max(1.0), "{a} for {b}");
}

/// Through a point, its normal leaning from the axis by an angle, towards x.
fn leaning(at: Point3, angle: f64) -> Plane {
    Plane::new(at, Dir3::new(Vec3::new(angle.sin(), 0.0, angle.cos())).unwrap())
}

fn ovals(l: &CutLoop) -> Vec<OvalArc> {
    let one = |a: &Option<CutArc>| match a {
        Some(CutArc::Oval(a)) => Some(*a),
        _ => None,
    };
    l.arcs.iter().filter_map(one).collect()
}

#[test]
fn a_pin_is_cut_in_an_ellipse() {
    let pin = Body::new(round_prism(&circle(0.0, 0.0, 5.0), &[], 0.0, 40.0)).unwrap();
    for angle in [0.001, 0.5, 1.0, 1.2] {
        let plane = leaning(Point3::new(0.0, 0.0, 20.0), angle);
        for plane in [plane, plane.reversed()] {
            let s = cut(&pin, &plane).unwrap();
            assert_eq!(s.loops.len(), 1);
            near(s.area, PI * 25.0 / angle.cos());
            let all = ovals(&s.loops[0]);
            assert_eq!(all.len(), s.loops[0].points.len());
            near(all.iter().map(|a| a.sweep).sum(), 2.0 * PI);
            for a in &all {
                near(a.long.length(), 5.0 / angle.cos());
                near(a.short.length(), 5.0);
                assert!(a.center.distance(Point3::new(0.0, 0.0, 20.0)) < 1e-9 && a.long.dot(a.short).abs() < 1e-9);
            }
        }
    }
}

/// Where the plane leaves through an end, the ellipse stops there and a straight line closes it.
#[test]
fn a_cut_through_an_end_is_a_part_of_an_ellipse_and_a_line() {
    let pin = Body::new(round_prism(&circle(0.0, 0.0, 5.0), &[], 0.0, 40.0)).unwrap();
    // It meets the top along x = 0: half of the pin's section.
    let angle = 1.0f64;
    let s = cut(&pin, &leaning(Point3::new(0.0, 0.0, 40.0), angle)).unwrap();
    near(s.area, 0.5 * PI * 25.0 / angle.cos());
    let l = &s.loops[0];
    assert_eq!((s.loops.len(), l.arcs.iter().filter(|a| a.is_none()).count()), (1, 1));
    near(ovals(l).iter().map(|a| a.sweep).sum(), PI);
    // A hole is cut the same, and its loop is taken off.
    let plate = crate::rig::straight(&crate::rig::rect(-9.0, -9.0, 9.0, 9.0));
    let plate = Body::new(round_prism(&plate, &[circle(0.0, 0.0, 5.0)], 0.0, 40.0)).unwrap();
    let s = cut(&plate, &leaning(Point3::new(0.0, 0.0, 20.0), angle)).unwrap();
    assert_eq!(s.loops.len(), 2);
    near(s.area, (324.0 - PI * 25.0) / angle.cos());
}

#[test]
fn only_a_plane_all_but_along_the_axis_is_refused() {
    let b = Body::new(round_prism(&slot(2.0, 7.0), &[], 0.0, 9.0)).unwrap();
    let slant =
        |x: f64, z: f64| Plane::new(Point3::new(x, 0.0, 4.0), Dir3::new(Vec3::new(x.signum(), 0.0, z)).unwrap());
    assert_eq!(ovals(&cut(&b, &slant(7.0, 1.0)).unwrap().loops[0]).len(), 1);
    let e = cut(&b, &slant(8.0, 1e-6)).unwrap_err();
    assert!(matches!(e, Unclear::Steep { .. }) && e.to_string().contains("along the axis"), "{e}");
    // Along the axis itself it is cut in straight lines, and so it is past the round part.
    assert!(ovals(&cut(&b, &slant(8.0, 0.0)).unwrap().loops[0]).is_empty());
    let s = cut(&b, &slant(3.5, 0.2)).unwrap();
    assert!(s.loops.len() == 1 && (s.area - 4.0 * 9.0 * 1.04f64.sqrt()).abs() < 1e-9, "{s:?}");
}

/// The width of a region along a line square to `n`, `c` from the origin.
fn wide(rings: &[Round], n: Dir2, c: f64) -> f64 {
    let mut x = vec![];
    for ring in rings {
        let (p, spans): (Vec<_>, Vec<_>) = ring.iter().map(|(p, s)| (Point2::new(p.0, p.1), *s)).unzip();
        loop_crossings(&p, &spans, Dir2::new(n.vec().perp() * -1.0).unwrap(), c, &mut x);
    }
    sort_by(&mut x, f64::total_cmp);
    x.chunks_exact(2).map(|w| w[1] - w[0]).sum()
}

proptest! {
    /// A slanting cut of a prism covers what lies of its profile between the lines where the plane leaves through the two
    /// ends, stretched by the slant. Every third plane goes through a corner and every third touches an end's arc.
    #[test]
    fn slanting_cuts_of_a_prism_cover_its_profile_s_strip(
        radii in prop::collection::vec(2000.0..2600.0f64, 3..12),
        bends in bends(prop_oneof![1.5..40.0f64, -40.0..-3.0f64], Just(false)),
        r in 20.0..600.0f64, height in 10.0..6000.0f64, degrees in -180.0..180.0f64, way in 0.0..6.2f64,
        lean in prop_oneof![0.001..1.5f64, 1.64..3.1f64], at in 0.0..1.0f64, kind in 0..3usize, seed in any::<u64>(),
    ) {
        let rings = [petals(&radii, &bends), circle(150.0, -90.0, r)];
        let turn = Transform::rotation(Point3::ORIGIN, Dir3::new(Vec3::new(1.0, 2.0, 3.0)).unwrap(), degrees);
        let place = turn.then(&Transform::translation(Vec3::new(8.5e5, -8.5e5, 100.0)));
        let b = Body::new(shuffled(&moved(round_prism(&rings[0], &rings[1..], 0.0, height), &place), seed));
        let b = b.map_err(|f| TestCaseError::fail(format!("{f:?}")))?;
        let n = Dir2::new(Vec2::new(way.cos(), way.sin())).unwrap();
        let all: Vec<_> = rings.iter().flatten().collect();
        let pick = all[(at * all.len() as f64) as usize % all.len()];
        let along = |x: f64, y: f64| x * n.vec().x + y * n.vec().y;
        // Where it leaves through the lower end.
        let c = match (kind, pick.1) {
            (1, _) => along(pick.0.0, pick.0.1),
            (2, ludwig_math::area::Span::Arc { center, .. }) => {
                along(center.x, center.y) - center.distance(Point2::new(pick.0.0, pick.0.1))
            }
            _ => 5000.0 * at - 2500.0,
        };
        let up = Vec3::new(n.vec().x * lean.sin(), n.vec().y * lean.sin(), lean.cos());
        let foot = Point3::new(c * n.vec().x, c * n.vec().y, 0.0);
        let plane = Plane::new(place.apply_point(foot), place.apply_dir(Dir3::new(up).unwrap()));
        let s = cut(&b, &plane).map_err(|e| TestCaseError::fail(e.to_string()))?;
        // As it goes up by the height it goes back by this much.
        let other = c - height * lean.cos() / lean.sin();
        let (low, high) = (c.min(other).max(-4000.0), c.max(other).min(4000.0));
        let step = (high - low).max(0.0) / 2000.0;
        let strip: f64 = (0..2000).map(|i| wide(&rings, n, low + (f64::from(i) + 0.5) * step) * step).sum();
        let want = strip / lean.cos().abs();
        prop_assert!((s.area - want).abs() <= 2e-3 * want + 6000.0 * step / lean.cos().abs() + 1.0, "{} for {want}", s.area);
    }
}
