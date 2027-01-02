//! Our kernel's cuts against the independent one's: the same shapes through the same seam give the same measures.
#![cfg(feature = "occt")]

use ludwig_geometry::kernel::{EdgeInfo, KernelAdapter, SectionPlane, ShapeKey};
use ludwig_geometry::placement::Placement;
use ludwig_geometry::profile::{Curve, Profile, Segment, SegmentId};
use ludwig_geometry::units::PositiveDepthMm;
use ludwig_geometry::{DVec2, DVec3};
use ludwig_kernel::SolidKernel;

fn profile(curves: Vec<Curve>) -> Profile {
    let segment = |(i, curve): (usize, Curve)| Segment { id: SegmentId::new(i.to_string()), curve };
    Profile::new(curves.into_iter().enumerate().map(segment).collect(), 1e-6).unwrap()
}

fn arc(ends: [DVec2; 2], center: DVec2, ccw: bool) -> Curve {
    Segment::arc("", ends, center, ccw, 1e-6).unwrap().curve
}

fn block(a: (f64, f64), b: (f64, f64)) -> Profile {
    Profile::rectangle("p", DVec2::new(a.0, a.1), DVec2::new(b.0, b.1), 1e-6).unwrap()
}

/// A circle in two halves, the first from this angle.
fn pin(x: f64, y: f64, r: f64, from: f64) -> Profile {
    let center = DVec2::new(x, y);
    let at = |a: f64| center + DVec2::new(a.cos(), a.sin()) * r;
    let half = |a: f64| arc([at(a), at(a + std::f64::consts::PI)], center, true);
    profile(vec![half(from), half(from + std::f64::consts::PI)])
}

/// Part of a round wall about the origin.
fn wall(inner: f64, outer: f64, from: f64, to: f64) -> Profile {
    let at = |r: f64, a: f64| DVec2::new(a.cos(), a.sin()) * r;
    let round = |r, from, to, ccw| arc([at(r, from), at(r, to)], DVec2::ZERO, ccw);
    let line = |from, to| Segment::line("", from, to, 1e-6).unwrap().curve;
    profile(vec![
        round(outer, from, to, true),
        line(at(outer, to), at(inner, to)),
        round(inner, to, from, false),
        line(at(inner, from), at(outer, from)),
    ])
}

/// A shape: its outline, its foot and its height.
type Prism = (Profile, f64, f64);

fn made(k: &mut dyn KernelAdapter, (p, z, height): &Prism, at: &Placement) -> ShapeKey {
    let shape = k.prism(p, *z, PositiveDepthMm::from_mm(*height).unwrap()).unwrap();
    k.place(shape, at).unwrap()
}

/// Cuts the tools from the first shape in both kernels and compares what is left after each.
fn same(what: &str, first: &Prism, tools: &[Prism], at: &Placement) {
    let mut occt = ludwig_geometry_occt::open().expect("the independent kernel");
    let mut ours = SolidKernel::default();
    let (mut a, mut b) = (made(&mut ours, first, at), made(&mut *occt, first, at));
    for (n, tool) in tools.iter().enumerate() {
        let (t, u) = (made(&mut ours, tool, at), made(&mut *occt, tool, at));
        a = ours.cut(a, t).unwrap_or_else(|e| panic!("{what}, cut {n}: {e}"));
        b = occt.cut(b, u).unwrap();
        let (m, w) = (ours.mass(a).unwrap(), occt.mass(b).unwrap());
        let near = |x: f64, y: f64| (x - y).abs() <= 1e-9 * y;
        assert!(near(m.volume_mm3, w.volume_mm3), "{what}, cut {n}: {m:?} for {w:?}");
        assert!(near(m.surface_area_mm2, w.surface_area_mm2), "{what}, cut {n}: {m:?} for {w:?}");
        let apart = DVec3::from_array(m.centroid).distance(DVec3::from_array(w.centroid));
        assert!(apart < 1e-5, "{what}, cut {n}: {apart}");
        let (v, x) = (ours.validate(a).unwrap(), occt.validate(b).unwrap());
        assert_eq!((v.solids, v.shells, v.valid), (x.solids, x.shells, x.valid), "{what}, cut {n}");
    }
}

#[test]
fn round_columns_and_curved_walls_are_cut_as_the_independent_kernel_cuts_them() {
    let (s, c) = (0.6, 0.8);
    let lean = Placement::from_axes(
        DVec3::new(c, s, 0.0),
        DVec3::new(-s * c, c * c, s),
        DVec3::new(s * s, -s * c, c),
        DVec3::new(12_000.0, -7_000.0, 450.0),
    );
    for at in [Placement::identity(), lean.unwrap()] {
        let column = (pin(0.0, 0.0, 200.0, 0.3), 0.0, 3000.0);
        let slot = (block((-300.0, -60.0), (300.0, 60.0)), 2700.0, 400.0);
        let groove = (pin(210.0, 40.0, 50.0, 1.1), 500.0, 1000.0);
        let core = (pin(0.0, 0.0, 120.0, 0.0), -10.0, 5000.0);
        same("a column", &column, &[slot, groove, core], &at);

        let curved = (wall(4850.0, 5150.0, 0.2, 1.9), 0.0, 3000.0);
        let door = (block((-450.0, 4000.0), (450.0, 6000.0)), 0.0, 2100.0);
        let window = (block((3000.0, 2500.0), (6000.0, 3700.0)), 900.0, 1200.0);
        // As wide as the wall is thick: it touches both faces of the wall and goes through neither.
        let duct = (pin(3000.0, 4000.0, 130.0, 0.0), -5.0, 4000.0);
        same("a curved wall", &curved, &[door, window, duct], &at);

        let plate = (block((0.0, 0.0), (600.0, 400.0)), 0.0, 20.0);
        let holes = [(100.0, 50.0), (300.0, 80.0), (560.0, 90.0)];
        let holes = holes.map(|(x, r)| (pin(x, 200.0, r, 0.7), -1.0, 30.0));
        same("a drilled plate", &plate, &holes, &at);
    }
}

/// Whether two edges have the same ends, whichever way they run, and the same middle.
fn alike(a: &EdgeInfo, b: &EdgeInfo) -> bool {
    let near = |p: [f64; 3], q: [f64; 3]| DVec3::from_array(p).distance(DVec3::from_array(q)) < 1e-5;
    near(a.mid, b.mid) && (near(a.start, b.start) && near(a.end, b.end) || near(a.start, b.end) && near(a.end, b.start))
}

#[test]
fn slanting_planes_cut_round_parts_as_the_independent_kernel_has_it() {
    let shapes = [
        (pin(0.0, 0.0, 200.0, 0.3), 0.0, 3000.0),
        (wall(4850.0, 5150.0, 0.2, 1.9), 0.0, 3000.0),
        (wall(20.0, 90.0, 0.4, 5.9), 0.0, 3000.0),
    ];
    let mut occt = ludwig_geometry_occt::open().expect("the independent kernel");
    let mut ours = SolidKernel::default();
    let mut ellipses = 0;
    for (n, shape) in shapes.iter().enumerate() {
        let level = Placement::identity();
        let (a, b) = (made(&mut ours, shape, &level), made(&mut *occt, shape, &level));
        for i in 0..40 {
            let t = f64::from(i);
            let (round, lean) = (0.37 * t + 0.11, 0.05 + 0.036 * t);
            let normal = [lean.sin() * round.cos(), lean.sin() * round.sin(), lean.cos()];
            // Off the middle, so some planes leave through an end.
            let plane = SectionPlane { origin: [31.0, 47.0, 40.0 + 73.0 * t], normal };
            let (x, y) = (ours.section(a, &plane).unwrap(), occt.section(b, &plane).unwrap());
            let [x, y] = [x, y].map(|s| (s.len(), s.into_iter().flat_map(|l| l.edges).collect::<Vec<_>>()));
            // Not their lengths: its own of a long ellipse are up to three thousandths off its integral.
            let same = x.0 == y.0 && x.1.len() == y.1.len();
            assert!(same && x.1.iter().all(|e| y.1.iter().any(|o| alike(e, o))), "shape {n}, plane {i}: {x:#?} {y:#?}");
            ellipses += x.1.iter().filter(|e| e.kind.as_str() == "ellipse").count();
        }
    }
    assert!(ellipses > 120, "{ellipses}");
}

/// Blocks that lean cut and join a column and a curved wall, in parts of ellipses.
#[test]
fn leaning_blocks_cut_round_parts_as_the_independent_kernel_does() {
    let shapes = [(pin(0.0, 0.0, 200.0, 0.3), 0.0, 3000.0), (wall(150.0, 300.0, 0.4, 5.9), 0.0, 3000.0)];
    let tool = (block((-250.0, -140.0), (310.0, 170.0)), -400.0, 800.0);
    let mut occt = ludwig_geometry_occt::open().expect("the independent kernel");
    let mut ours = SolidKernel::default();
    for (n, shape) in shapes.iter().enumerate() {
        let level = Placement::identity();
        let (a, b) = (made(&mut ours, shape, &level), made(&mut *occt, shape, &level));
        for i in 0..20 {
            let t = f64::from(i);
            let (round, lean) = (0.37 * t + 0.11, 0.05 + 0.07 * t);
            let z = DVec3::new(lean.sin() * round.cos(), lean.sin() * round.sin(), lean.cos());
            let x = DVec3::new(-round.sin(), round.cos(), 0.0);
            let at = Placement::from_axes(x, z.cross(x), z, DVec3::new(31.0, 47.0, 1500.0 + 80.0 * t)).unwrap();
            let (t, u) = (made(&mut ours, &tool, &at), made(&mut *occt, &tool, &at));
            let cut = [ours.cut(a, t).unwrap_or_else(|e| panic!("{n}, {i}: {e}")), occt.cut(b, u).unwrap()];
            let (m, w) = (ours.mass(cut[0]).unwrap(), occt.mass(cut[1]).unwrap());
            let near = |x: f64, y: f64| (x - y).abs() <= 1e-7 * y;
            assert!(near(m.volume_mm3, w.volume_mm3), "shape {n}, block {i}: {m:?} for {w:?}");
            assert!(near(m.surface_area_mm2, w.surface_area_mm2), "shape {n}, block {i}: {m:?} for {w:?}");
            let apart = DVec3::from_array(m.centroid).distance(DVec3::from_array(w.centroid));
            assert!(apart < 1e-3, "shape {n}, block {i}: {apart}");
            let (v, x) = (ours.validate(cut[0]).unwrap(), occt.validate(cut[1]).unwrap());
            assert_eq!((v.solids, v.shells, v.valid), (x.solids, x.shells, x.valid), "shape {n}, block {i}");
        }
    }
}

/// A leaning rail through a column: the edges are curves that no closed form holds. What the rail takes is asked by hand, slice by slice;
/// the independent kernel sums over such faces roughly, and agrees as far as that goes.
#[test]
fn a_rail_is_cut_out_of_a_wider_column() {
    let (ours, occt) =
        (&mut SolidKernel::default(), &mut *ludwig_geometry_occt::open().expect("the independent kernel"));
    let (s, c) = (0.6, 0.8);
    let origin = DVec3::new(0.0, 0.0, 1500.0);
    let lean = Placement::from_axes(DVec3::X, DVec3::new(0.0, c, s), DVec3::new(0.0, -s, c), origin).unwrap();
    let (high, r, wide) = (3000.0, 200.0, 50.0);
    let cut = |k: &mut dyn KernelAdapter| {
        let column = made(k, &(pin(0.0, 0.0, r, 0.3), 0.0, high), &Placement::identity());
        let rail = made(k, &(pin(0.0, 0.0, wide, 0.3), -900.0, 1800.0), &lean);
        let left = k.cut(column, rail).unwrap();
        (k.mass(left).unwrap(), k.validate(left).unwrap())
    };
    let ((m, v), (w, x)) = (cut(ours), cut(occt));
    // A slice beside both axes is a parallelogram, as long as the two chords there.
    let n = 20_000;
    let slice = |i: i32| {
        let a = (f64::from(i) + 0.5) * std::f64::consts::PI / f64::from(n);
        let (x, chord) = (wide * a.cos(), wide * a.sin());
        4.0 * chord * (r * r - x * x).sqrt() / s * chord
    };
    let taken = (0..n).map(slice).sum::<f64>() * std::f64::consts::PI / f64::from(n);
    let all = std::f64::consts::PI * r * r * high;
    assert!((all - m.volume_mm3 - taken).abs() < 1e-6 * taken, "{} for {taken}", all - m.volume_mm3);
    let near = |x: f64, y: f64| (x - y).abs() <= 1e-3 * y;
    assert!(near(m.volume_mm3, w.volume_mm3) && near(m.surface_area_mm2, w.surface_area_mm2), "{m:?} for {w:?}");
    assert_eq!((v.solids, v.shells, v.valid), (x.solids, x.shells, x.valid));
}
