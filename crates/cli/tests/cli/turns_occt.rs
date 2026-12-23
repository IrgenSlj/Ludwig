//! Our kernel's turned solids against the independent one's: the same profile turned through the same seam gives the same
//! measures, the same box, the same cuts and the same rest when one is taken out of another.
#![cfg(feature = "occt")]

use ludwig_geometry::kernel::{CurveKind, KernelAdapter, SectionPlane, ShapeKey};
use ludwig_geometry::profile::{Curve2, Profile, Segment, SegmentId};
use ludwig_geometry::units::PositiveDepthMm;
use ludwig_geometry::{DVec2, DVec3};
use ludwig_kernel::SolidKernel;
use std::f64::consts::PI;

pub(crate) fn p(x: f64, y: f64) -> DVec2 {
    DVec2::new(x, y)
}

pub(crate) fn profile(curves: Vec<Curve2>) -> Profile {
    let segment = |(i, curve): (usize, Curve2)| Segment { id: SegmentId::new(i.to_string()), curve };
    Profile::new(curves.into_iter().enumerate().map(segment).collect(), 1e-6).unwrap()
}

pub(crate) fn polygon(at: &[DVec2]) -> Profile {
    let line = |i: usize| Curve2::Line { from: at[i], to: at[(i + 1) % at.len()] };
    profile((0..at.len()).map(line).collect())
}

pub(crate) fn arc(from: DVec2, to: DVec2, center: DVec2, ccw: bool) -> Curve2 {
    Curve2::Arc { from, to, center, radius: from.distance(center), ccw }
}

pub(crate) fn pin(x: f64, y: f64, r: f64) -> Profile {
    let (a, b) = (p(x + r, y), p(x - r, y));
    profile(vec![arc(a, b, p(x, y), true), arc(b, a, p(x, y), true)])
}

/// A baluster beside the y axis: a flat foot, a cove, a bulge, a cone and a round top that ends on the axis.
pub(crate) fn baluster() -> Profile {
    let line = |from, to| Curve2::Line { from, to };
    profile(vec![
        line(p(0.0, 0.0), p(60.0, 0.0)),
        line(p(60.0, 0.0), p(60.0, 20.0)),
        arc(p(60.0, 20.0), p(30.0, 50.0), p(60.0, 50.0), false),
        arc(p(30.0, 50.0), p(30.0, 130.0), p(30.0, 90.0), true),
        line(p(30.0, 130.0), p(18.0, 600.0)),
        line(p(18.0, 600.0), p(25.0, 600.0)),
        arc(p(25.0, 600.0), p(0.0, 625.0), p(0.0, 600.0), true),
        line(p(0.0, 625.0), p(0.0, 0.0)),
    ])
}

type Made = (Box<dyn KernelAdapter>, ShapeKey);

fn both(make: impl Fn(&mut dyn KernelAdapter) -> ShapeKey) -> [Made; 2] {
    let kernels: [Box<dyn KernelAdapter>; 2] =
        [Box::new(SolidKernel::default()), ludwig_geometry_occt::open().expect("the independent kernel")];
    kernels.map(|mut k| {
        let shape = make(&mut *k);
        (k, shape)
    })
}

fn same(what: &str, made: &mut [Made; 2]) {
    near(what, made, 1e-9, 1e-5);
}

/// The same within a share of the volume and the area, and this far off in place, mm.
fn near(what: &str, made: &mut [Made; 2], share: f64, far: f64) {
    let [(m, b, v), (n, c, w)] = made.each_mut().map(|(k, s)| {
        let valid = k.validate(*s).unwrap();
        (k.mass(*s).unwrap(), k.bounds(*s).unwrap(), (valid.valid, valid.solids, valid.shells))
    });
    let near = |x: f64, y: f64| (x - y).abs() <= share * y;
    assert!(near(m.volume_mm3, n.volume_mm3) && near(m.surface_area_mm2, n.surface_area_mm2), "{what}: {m:?} {n:?}");
    assert!(DVec3::from_array(m.centroid).distance(DVec3::from_array(n.centroid)) < far, "{what}: {m:?} {n:?}");
    for (x, y) in b.min.iter().chain(&b.max).zip(c.min.iter().chain(&c.max)) {
        assert!((x - y).abs() < far, "{what}: {b:?} {c:?}");
    }
    assert_eq!(v, w, "{what}");
}

fn volume((k, s): &mut Made) -> f64 {
    k.mass(*s).unwrap().volume_mm3
}

/// The length of the lines and arcs of a cut.
fn cut(made: &mut [Made; 2], plane: &SectionPlane) -> [f64; 2] {
    made.each_mut().map(|(k, s)| {
        let loops = k.section(*s, plane).unwrap();
        assert!(!loops.is_empty() && loops.iter().all(|l| l.closed));
        loops.iter().flat_map(|l| &l.edges).map(|e| e.length).sum()
    })
}

#[test]
fn turned_solids_measure_as_the_independent_kernel_measures_them() {
    let up = [p(0.0, 0.0), p(0.0, 1.0)];
    let slanting = [p(-50.0, 0.0), p(-46.0, 3.0)];
    let cone = polygon(&[p(0.0, 0.0), p(40.0, 0.0), p(0.0, 90.0)]);
    let ring = [pin(200.0, 30.0, 50.0), pin(210.0, 40.0, 20.0)];
    let bar = polygon(&[p(20.0, -30.0), p(70.0, -40.0), p(90.0, 10.0), p(30.0, 5.0)]);
    let shapes: [(&str, Profile, Vec<Profile>, [DVec2; 2]); 4] = [
        ("a cone", cone, vec![], up),
        ("a pipe bent round", ring[0].clone(), vec![ring[1].clone()], up),
        ("a baluster", baluster(), vec![], up),
        ("a bar about a slanting line", bar, vec![], slanting),
    ];
    for (what, outer, holes, axis) in &shapes {
        for angle in [None, Some(0.4), Some(PI), Some(5.0)] {
            let mut made = both(|k| k.revolve(outer, holes, *axis, angle).unwrap_or_else(|e| panic!("{what}: {e}")));
            same(&format!("{what} {angle:?}"), &mut made);
        }
    }
}

#[test]
fn turned_solids_are_cut_as_the_independent_kernel_cuts_them() {
    let up = [p(0.0, 0.0), p(0.0, 1.0)];
    let mut made = both(|k| k.revolve(&baluster(), &[], up, None).unwrap());
    for (origin, normal) in [
        ([0.0, 35.0, 0.0], [0.0, 1.0, 0.0]),
        ([0.0, 90.0, 0.0], [0.0, 1.0, 0.0]),
        ([0.0, 0.0, 0.0], [1.0, 0.0, 0.0]),
        ([0.0, 0.0, 0.0], [0.6, 0.0, 0.8]),
    ] {
        let [ours, theirs] = cut(&mut made, &SectionPlane { origin, normal });
        // The other kernel follows a ring's circle by a fitted curve, some 7e-4 mm short here.
        assert!((ours - theirs).abs() < 1e-5 * theirs, "{origin:?} {normal:?}: {ours} for {theirs}");
    }
}

/// The baluster less parts that touch it, lie in it and cross it, and each of them less the baluster.
#[test]
fn turned_solids_are_cut_by_others_as_the_independent_kernel_cuts_them() {
    let up = [p(0.0, 0.0), p(0.0, 1.0)];
    let block = |low: DVec2, high: DVec2| polygon(&[low, p(high.x, low.y), high, p(low.x, high.y)]);
    let deep = |d: f64| PositiveDepthMm::from_mm(d).unwrap();
    let turned = |of: Profile| move |k: &mut dyn KernelAdapter| k.revolve(&of, &[], up, None).unwrap();
    // The page's third axis is the prisms' height, so these are blocks and pins beside or through the axis.
    let prism = |of: Profile, z: f64, d: f64| move |k: &mut dyn KernelAdapter| k.prism(&of, z, deep(d)).unwrap();
    type Make = Box<dyn Fn(&mut dyn KernelAdapter) -> ShapeKey>;
    let tools: [(&str, Make); 6] = [
        ("a board under its foot", Box::new(prism(block(p(-80.0, -30.0), p(80.0, 0.0)), -80.0, 160.0))),
        ("half the room", Box::new(prism(block(p(-100.0, -10.0), p(100.0, 700.0)), 0.0, 100.0))),
        ("a ring in its cove", Box::new(turned(pin(45.0, 50.0, 25.0)))),
        (
            "a ball in its bulge",
            Box::new(turned(profile(vec![
                arc(p(0.0, 30.0), p(0.0, 150.0), p(0.0, 90.0), true),
                Curve2::Line { from: p(0.0, 150.0), to: p(0.0, 30.0) },
            ]))),
        ),
        ("a hole from below", Box::new(turned(block(p(0.0, -10.0), p(15.0, 300.0))))),
        ("a shelf round its cone", Box::new(turned(block(p(0.0, 200.0), p(150.0, 220.0))))),
    ];
    for (what, tool) in &tools {
        for back in [false, true] {
            let mut made = both(|k| {
                let (a, b) = (k.revolve(&baluster(), &[], up, None).unwrap(), tool(k));
                let made = if back { k.cut(b, a) } else { k.cut(a, b) };
                made.unwrap_or_else(|e| panic!("{what}, {back}: {e}"))
            });
            // The other kernel follows a cut through a ring by a fitted curve: half the baluster is a millionth short there.
            near(&format!("{what}, {back}"), &mut made, 2e-6, 1e-4);
            if (*what, back) == ("half the room", false) {
                let whole = volume(&mut both(turned(baluster()))[0]);
                assert!((2.0 * volume(&mut made[0]) / whole - 1.0).abs() < 1e-14);
            }
        }
    }
}

/// Planes at every lean through a cone with half a ball on it: ellipses, parabolas and hyperbolas, and circles. Ours follows
/// the open ones by more pieces than the other kernel, so the whole length and the number of loops are what is compared. Its
/// length of an ellipse is a coarse sum: at the 18th plane the perimeter by hand agrees with ours to 13 digits and with it
/// to 5. So this finds a piece too many or too few; the kernel's own tests hold each piece to its face.
#[test]
fn slanting_planes_cut_cones_and_balls_as_the_independent_kernel_has_it() {
    let line = |from, to| Curve2::Line { from, to };
    let shape = profile(vec![
        line(p(0.0, 0.0), p(60.0, 0.0)),
        line(p(60.0, 0.0), p(20.0, 120.0)),
        arc(p(20.0, 120.0), p(0.0, 140.0), p(0.0, 120.0), true),
        line(p(0.0, 140.0), p(0.0, 0.0)),
    ]);
    let mut made = both(|k| k.revolve(&shape, &[], [p(0.0, 0.0), p(0.0, 1.0)], None).unwrap());
    let mut open = 0;
    for i in 0..60 {
        let t = f64::from(i);
        let (round, lean) = (0.37 * t + 0.11, 0.03 + 0.026 * t);
        let normal = [lean.sin() * round.cos(), lean.cos(), lean.sin() * round.sin()];
        let plane = SectionPlane { origin: [7.0, 4.0 + 2.2 * t, 5.0], normal };
        let [ours, theirs] = made.each_mut().map(|(k, s)| k.section(*s, &plane).unwrap());
        assert_eq!(ours.len(), theirs.len(), "{i}");
        assert!(ours.iter().all(|l| l.closed), "{i}");
        open += ours.iter().flat_map(|l| &l.edges).filter(|e| matches!(e.kind, CurveKind::Cubic { .. })).count();
        let [x, y] = [ours, theirs].map(|s| s.iter().flat_map(|l| &l.edges).map(|e| e.length).sum::<f64>());
        assert!((x - y).abs() < 1e-3 * y, "{i}: {x} for {y}");
    }
    assert!(open > 20, "{open}");
}
