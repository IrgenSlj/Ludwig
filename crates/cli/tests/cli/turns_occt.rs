//! Our kernel's turned solids against the independent one's: the same profile turned through the same seam gives the same
//! measures, the same box and the same cuts.
#![cfg(feature = "occt")]

use ludwig_geometry::kernel::{KernelAdapter, SectionPlane, ShapeKey};
use ludwig_geometry::profile::{Curve2, Profile, Segment, SegmentId};
use ludwig_geometry::{DVec2, DVec3};
use ludwig_kernel::SolidKernel;
use std::f64::consts::PI;

fn p(x: f64, y: f64) -> DVec2 {
    DVec2::new(x, y)
}

fn profile(curves: Vec<Curve2>) -> Profile {
    let segment = |(i, curve): (usize, Curve2)| Segment { id: SegmentId::new(i.to_string()), curve };
    Profile::new(curves.into_iter().enumerate().map(segment).collect(), 1e-6).unwrap()
}

fn polygon(at: &[DVec2]) -> Profile {
    let line = |i: usize| Curve2::Line { from: at[i], to: at[(i + 1) % at.len()] };
    profile((0..at.len()).map(line).collect())
}

fn arc(from: DVec2, to: DVec2, center: DVec2, ccw: bool) -> Curve2 {
    Curve2::Arc { from, to, center, radius: from.distance(center), ccw }
}

fn pin(x: f64, y: f64, r: f64) -> Profile {
    let (a, b) = (p(x + r, y), p(x - r, y));
    profile(vec![arc(a, b, p(x, y), true), arc(b, a, p(x, y), true)])
}

/// A baluster beside the y axis: a flat foot, a cove, a bulge, a cone and a round top that ends on the axis.
fn baluster() -> Profile {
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
    let [(m, b, v), (n, c, w)] = made.each_mut().map(|(k, s)| {
        let valid = k.validate(*s).unwrap();
        (k.mass(*s).unwrap(), k.bounds(*s).unwrap(), (valid.valid, valid.solids, valid.shells))
    });
    let near = |x: f64, y: f64| (x - y).abs() <= 1e-9 * y;
    assert!(near(m.volume_mm3, n.volume_mm3) && near(m.surface_area_mm2, n.surface_area_mm2), "{what}: {m:?} {n:?}");
    assert!(DVec3::from_array(m.centroid).distance(DVec3::from_array(n.centroid)) < 1e-5, "{what}: {m:?} {n:?}");
    for (x, y) in b.min.iter().chain(&b.max).zip(c.min.iter().chain(&c.max)) {
        assert!((x - y).abs() < 1e-5, "{what}: {b:?} {c:?}");
    }
    assert_eq!(v, w, "{what}");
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
