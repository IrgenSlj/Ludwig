//! The kernel through Ludwig's 3D seam only, as the engine sees it.

use ludwig_geometry::kernel::{
    CurveKind, Deflection, FaceSource, KernelAdapter, KernelErrorCode, SectionPlane, SeenLine, ShapeKey, Shown,
    Surface, Validity,
};
use ludwig_geometry::placement::Placement;
use ludwig_geometry::profile::{Profile, Segment};
use ludwig_geometry::units::PositiveDepthMm;
use ludwig_geometry::{DVec2, DVec3};
use ludwig_kernel::SolidKernel;
use ludwig_math::area::Span;
use ludwig_math::free::Way;

const DRAW: Deflection = Deflection { linear_mm: 0.1, angular_rad: 0.2 };

fn rect(min: (f64, f64), max: (f64, f64)) -> Profile {
    Profile::rectangle("r", DVec2::new(min.0, min.1), DVec2::new(max.0, max.1), 1e-3).unwrap()
}

fn depth(mm: f64) -> PositiveDepthMm {
    PositiveDepthMm::from_mm(mm).unwrap()
}

/// The flat frame of `docs/KERNEL.md`, 5 mm up.
fn frame() -> (SolidKernel, ShapeKey) {
    let mut k = SolidKernel::default();
    let (outer, hole) = (rect((0.0, 0.0), (1200.0, 1450.0)), rect((110.0, 200.0), (1090.0, 1380.0)));
    let shape = k.extrude(&outer, &[hole], 5.0, depth(90.0)).unwrap();
    (k, shape)
}

fn polygon(corners: &[[f64; 2]], gap: f64) -> Profile {
    let n = corners.len();
    let segment = |i: usize| {
        let to = corners[(i + 1) % n];
        Segment::line(i.to_string(), DVec2::from_array(corners[i]), DVec2::new(to[0], to[1] - gap), 1e-3).unwrap()
    };
    Profile::new((0..n).map(segment).collect(), 1e-3).unwrap()
}

#[test]
fn the_flat_frame_through_the_seam() {
    let (mut k, shape) = frame();
    let v = k.validate(shape).unwrap();
    let must = Validity { valid: true, solids: 1, shells: 1, closed_shells: 1, faces: 10, edges: 24, vertices: 16 };
    assert_eq!(v, must);
    let m = k.mass(shape).unwrap();
    let sides = 2.0 * (1200.0 + 1450.0 + 980.0 + 1180.0) * 90.0;
    assert_eq!((m.volume_mm3, m.surface_area_mm2), (52_524_000.0, 2.0 * 583_600.0 + sides));
    // The opening's centre is 65 mm above the outline's, so the solid's lies below by its share.
    let y = 725.0 - 65.0 * 980.0 * 1180.0 / 583_600.0;
    assert!(m.centroid.iter().zip([600.0, y, 50.0]).all(|(a, b)| (a - b).abs() < 1e-9), "{m:?}");
    let b = k.bounds(shape).unwrap();
    assert_eq!((b.min, b.max), ([0.0, 0.0, 5.0], [1200.0, 1450.0, 95.0]));
    let edges = k.edges(shape).unwrap();
    assert!(edges.len() == 24 && edges.iter().all(|e| e.kind == CurveKind::Line));
    assert_eq!(edges.iter().map(|e| e.length).sum::<f64>(), 4.0 * (1200.0 + 1450.0 + 980.0 + 1180.0) + 8.0 * 90.0);
}

#[test]
fn faces_say_what_made_them() {
    let (mut k, shape) = frame();
    let faces = k.faces(shape).unwrap();
    let find = |source| {
        let hits: Vec<_> = faces.iter().filter(|f| f.source == Some(source)).collect();
        assert_eq!(hits.len(), 1, "{source:?}");
        let Surface::Plane { origin, normal } = hits[0].surface else { panic!("a flat face") };
        (origin, normal, hits[0].area_mm2)
    };
    let (o, n, a) = find(FaceSource::Start);
    assert_eq!((o[2], n, a), (5.0, [0.0, 0.0, -1.0], 583_600.0));
    let (o, n, a) = find(FaceSource::End);
    assert_eq!((o[2], n, a), (95.0, [0.0, 0.0, 1.0], 583_600.0));
    // The outline's right side looks out, the opening's right side looks into the opening.
    let (o, n, a) = find(FaceSource::Side { profile: 0, segment: 1 });
    assert_eq!((o[0], n, a), (1200.0, [1.0, 0.0, 0.0], 1450.0 * 90.0));
    let (o, n, a) = find(FaceSource::Side { profile: 1, segment: 1 });
    assert_eq!((o[0], n, a), (1090.0, [-1.0, 0.0, 0.0], 1180.0 * 90.0));
}

#[test]
fn a_section_comes_as_closed_loops_of_lines() {
    let (mut k, shape) = frame();
    let mut cut = |z: f64| k.section(shape, &SectionPlane { origin: [7.0, 3.0, z], normal: [0.0, 0.0, 2.0] });
    let loops = cut(50.0).unwrap();
    assert_eq!(loops.len(), 2);
    for l in &loops {
        assert!(l.closed && l.edges.len() == 4);
        for (e, next) in l.edges.iter().zip(l.edges.iter().cycle().skip(1)) {
            assert_eq!((e.end, e.start[2], e.mid[2]), (next.start, 50.0, 50.0));
            assert_eq!(e.mid[0], (e.start[0] + e.end[0]) / 2.0);
        }
    }
    assert!(cut(200.0).unwrap().is_empty());
    assert_eq!(cut(f64::NAN).unwrap_err().code, KernelErrorCode::InvalidInput);
    let none = SectionPlane { origin: [0.0; 3], normal: [0.0; 3] };
    assert_eq!(k.section(shape, &none).unwrap_err().code, KernelErrorCode::InvalidInput);
}

#[test]
fn the_display_mesh_covers_each_face_and_looks_out() {
    let (mut k, shape) = frame();
    let (mesh, faces) = (k.tessellate(shape, DRAW).unwrap(), k.faces(shape).unwrap());
    assert_eq!((mesh.face_starts.len(), mesh.edges.len(), mesh.edge_faces.len()), (10, 24, 24));
    let mut area = [0.0f32; 10];
    for (i, t) in mesh.triangles.iter().enumerate() {
        let face = mesh.face_starts.iter().rposition(|s| *s as usize <= i).unwrap();
        let [p, q, r] = t.map(|v| mesh.positions[v as usize]);
        let (a, b): ([f32; 3], [f32; 3]) = (std::array::from_fn(|k| q[k] - p[k]), std::array::from_fn(|k| r[k] - p[k]));
        let cross = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
        area[face] += (0..3).map(|k| cross[k] * mesh.normals[t[0] as usize][k]).sum::<f32>() / 2.0;
    }
    assert_eq!(area.map(f64::from).to_vec(), faces.iter().map(|f| f.area_mm2).collect::<Vec<_>>());
    // Each edge lies on both of its faces.
    for (e, on) in mesh.edges.iter().zip(&mesh.edge_faces) {
        for f in on {
            let Surface::Plane { origin, normal } = faces[*f as usize].surface else { panic!("a flat face") };
            let off = |p: &[f32; 3]| (0..3).map(|k| (f64::from(p[k]) - origin[k]) * normal[k]).sum::<f64>();
            assert!(e.len() == 2 && e.iter().all(|p| off(p) == 0.0));
        }
    }
}

#[test]
fn segments_that_join_loosely_make_corners_of_that_tolerance() {
    let mut k = SolidKernel::default();
    // A notch 1.5 µm wide: too narrow once each corner may be 0.9 µm off.
    let w = 1.5e-3;
    let notched =
        [[0.0, 0.0], [10.0, 0.0], [10.0, 8.0], [5.0 + w, 8.0], [5.0 + w, 4.0], [5.0, 4.0], [5.0, 8.0], [0.0, 8.0]];
    assert!(k.prism(&polygon(&notched, 0.0), 0.0, depth(3.0)).is_ok());
    let e = k.prism(&polygon(&notched, 9e-4), 0.0, depth(3.0)).unwrap_err();
    assert_eq!(e.code, KernelErrorCode::InvalidInput);
    assert!(e.detail.contains("nearer than their tolerances"), "{e}");
}

/// Half a disc of radius 5 over a base from 0 to 10; the arc starts so far above its centre's level.
fn half_disc(off: f64) -> Profile {
    let (a, b) = (DVec2::new(0.0, 0.0), DVec2::new(10.0, off));
    let half = [Segment::line("base", a, b, 1e-3), Segment::arc("bow", [b, a], DVec2::new(5.0, 0.0), true, 1e-3)];
    Profile::new(half.map(Result::unwrap).to_vec(), 1e-3).unwrap()
}

#[test]
fn a_round_side_through_the_seam() {
    use std::f64::consts::PI;
    let mut k = SolidKernel::default();
    let shape = k.prism(&half_disc(0.0), 2.0, depth(4.0)).unwrap();
    let near = |a: f64, b: f64| assert!((a - b).abs() < 1e-9, "{a} for {b}");
    let m = k.mass(shape).unwrap();
    near(m.volume_mm3, 50.0 * PI);
    near(m.centroid[1], 20.0 / (3.0 * PI));
    near(k.bounds(shape).unwrap().max[1], 5.0);
    let faces = k.faces(shape).unwrap();
    let bow = faces.iter().find(|f| f.source == Some(FaceSource::Side { profile: 0, segment: 1 })).unwrap();
    assert_eq!(bow.surface, Surface::Cylinder { origin: [5.0, 0.0, 2.0], axis: [0.0, 0.0, 1.0], radius: 5.0 });
    near(bow.area_mm2, 20.0 * PI);
    // Its two arcs, and the one a section makes.
    let edges = k.edges(shape).unwrap();
    let cut = k.section(shape, &SectionPlane { origin: [0.0, 0.0, 3.0], normal: [0.0, 0.0, 1.0] }).unwrap();
    assert_eq!((edges.len(), cut.len(), cut[0].edges.len()), (6, 1, 2));
    let arcs: Vec<_> = edges.iter().chain(&cut[0].edges).filter(|e| e.kind.radius().is_some()).collect();
    assert_eq!(arcs.len(), 3);
    for e in arcs {
        near(e.length, 5.0 * PI);
        near(e.mid[1], 5.0);
        near((e.start[0] - e.end[0]).abs(), 10.0);
        assert!(matches!(e.kind, CurveKind::Circle { center: [5.0, 0.0, _], radius: 5.0 }), "{e:?}");
    }
    // Drawn with normals that turn round the side.
    let (coarse, fine) = (k.tessellate(shape, DRAW).unwrap(), Deflection { linear_mm: 1e-3, angular_rad: 0.2 });
    let fine = k.tessellate(shape, fine).unwrap();
    assert!(fine.triangles.len() > 2 * coarse.triangles.len());
    let (from, to) = (fine.face_starts[1] as usize, fine.face_starts[2] as usize);
    for v in fine.triangles[from..to].iter().flatten() {
        let (p, n) = (fine.positions[*v as usize], fine.normals[*v as usize]);
        assert!((n[0] * 5.0 - (p[0] - 5.0)).abs() < 1e-5 && (n[1] * 5.0 - p[1]).abs() < 1e-5 && n[2] == 0.0);
    }
    // An arc that starts a little off its circle, within the profile's tolerance, is a corner of that tolerance.
    assert!(k.prism(&half_disc(9e-2), 2.0, depth(4.0)).is_ok());
}

/// A cut keeps what made each face of the target while it is in one piece; the tool's faces have no name of their own.
#[test]
fn a_cut_keeps_the_target_s_names() {
    let mut k = SolidKernel::default();
    let plate = k.prism(&rect((0.0, 0.0), (100.0, 60.0)), 0.0, depth(20.0)).unwrap();
    let sources = |k: &mut SolidKernel, s| k.faces(s).unwrap().iter().map(|f| f.source).collect::<Vec<_>>();
    let before = sources(&mut k, plate);
    let notch = k.prism(&rect((40.0, -10.0), (60.0, 20.0)), -1.0, depth(30.0)).unwrap();
    let cut = k.cut(plate, notch).unwrap();
    let after = sources(&mut k, cut);
    // The front is in two, so neither half is it.
    let front = Some(FaceSource::Side { profile: 0, segment: 0 });
    let kept: Vec<_> = before.iter().copied().filter(|s| *s != front).collect();
    assert_eq!(after.iter().copied().flatten().collect::<Vec<_>>(), kept.into_iter().flatten().collect::<Vec<_>>());
    assert_eq!(after.iter().filter(|s| s.is_none()).count(), 2 + 3);
    let slot = k.prism(&rect((40.0, -10.0), (60.0, 70.0)), -1.0, depth(30.0)).unwrap();
    let two = k.cut(plate, slot).unwrap();
    let v = k.validate(two).unwrap();
    assert_eq!((v.solids, v.shells, v.is_single_closed_solid()), (2, 2, false));
    assert_eq!(k.cut(plate, plate).unwrap_err().code, KernelErrorCode::InvalidInput);
    // A half disc has fewer faces than the block that cuts it.
    let disc = k.prism(&half_disc(0.0), 0.0, depth(4.0)).unwrap();
    let block = k.prism(&rect((4.0, -1.0), (6.0, 9.0)), 1.0, depth(9.0)).unwrap();
    let slotted = k.cut(disc, block).unwrap();
    // Its round side, flat side and foot are in one piece each, its top in two.
    assert_eq!(sources(&mut k, slotted).iter().flatten().count(), 3);
}

/// An occurrence lies where its placement says, mirrored or not, and keeps its names and its measure.
#[test]
fn an_occurrence_is_the_same_body_elsewhere() {
    let mut k = SolidKernel::default();
    let shape = k.prism(&half_disc(0.0), 2.0, depth(4.0)).unwrap();
    let (m, faces) = (k.mass(shape).unwrap(), k.faces(shape).unwrap());
    let (c, s) = (0.6, 0.8);
    let (x, y, to) = (DVec3::new(c, s, 0.0), DVec3::new(0.0, 0.0, 1.0), DVec3::new(5e6, -3e6, 700.0));
    for z in [x.cross(y), -x.cross(y)] {
        let at = Placement::from_axes(x, y, z, to).unwrap();
        let there = k.place(shape, &at).unwrap();
        let got = k.mass(there).unwrap();
        assert!(
            (got.volume_mm3 - m.volume_mm3).abs() < 1e-6 && (got.surface_area_mm2 - m.surface_area_mm2).abs() < 1e-6
        );
        assert!(DVec3::from_array(got.centroid).distance(at.transform_point(DVec3::from_array(m.centroid))) < 1e-6);
        let moved = k.faces(there).unwrap();
        assert!(moved.iter().zip(&faces).all(|(a, b)| a.source == b.source && (a.area_mm2 - b.area_mm2).abs() < 1e-6));
        assert_eq!(k.validate(there).unwrap(), k.validate(shape).unwrap());
    }
}

#[test]
fn what_it_cannot_do_it_says() {
    let (mut k, shape) = frame();
    let pin = k.prism(&half_disc(0.0), 0.0, depth(1.0)).unwrap();
    let (s, c) = (0.6, 0.8);
    // A rod that leans through another twice as wide and touches its side from within: the two meet in an eight.
    let lean = Placement::from_axes(DVec3::X, DVec3::new(0.0, c, s), DVec3::new(0.0, -s, c), DVec3::ZERO).unwrap();
    let disc = |x: f64, r: f64| {
        let (low, high, middle) = (DVec2::new(x, -r), DVec2::new(x, r), DVec2::new(x, 0.0));
        let sides = [
            Segment::arc("one", [low, high], middle, true, 1e-3),
            Segment::arc("two", [high, low], middle, true, 1e-3),
        ];
        Profile::new(sides.map(Result::unwrap).to_vec(), 1e-3).unwrap()
    };
    let wide = k.prism(&disc(5.0, 5.0), -20.0, depth(40.0)).unwrap();
    let rod = k.prism(&disc(2.5, 2.5), -30.0, depth(60.0)).and_then(|b| k.place(b, &lean)).unwrap();
    let slant = |z: f64| SectionPlane { origin: [5.0, 2.0, 0.5], normal: [1.0, 0.0, z] };
    let codes = [
        k.section(pin, &slant(1e-5)).unwrap_err().code,
        k.cut(wide, rod).unwrap_err().code,
        k.read_step(std::path::Path::new("none.step")).unwrap_err().code,
    ];
    assert_eq!(codes, [KernelErrorCode::Unsupported; 3]);
    // A slanting cut is an ellipse, by its half axes.
    let cut = k.section(pin, &slant(1.0)).unwrap();
    let round: Vec<_> = cut[0].edges.iter().filter(|e| e.kind.as_str() == "ellipse").collect();
    let CurveKind::Ellipse { long, short, .. } = &round[0].kind else { panic!("{round:?}") };
    let near = |a: [f64; 3], long: f64| (DVec3::from_array(a).length() - long).abs() < 1e-9;
    assert!(round.len() == 1 && near(*long, 50.0f64.sqrt()) && near(*short, 5.0), "{round:?}");
    k.release(shape);
    assert_eq!(k.mass(shape).unwrap_err().code, KernelErrorCode::InvalidInput);
}

fn solid(shape: ShapeKey, at: Placement) -> Shown {
    Shown { shape, at, clear: false }
}

#[test]
fn a_view_from_a_side_through_the_seam() {
    let (mut k, shape) = frame();
    // From the front, y = -10, at one frame and its mirror image a little to the right and behind.
    let view = Placement::from_axes(DVec3::X, DVec3::Z, -DVec3::Y, DVec3::new(0.0, -10.0, 0.0)).unwrap();
    let here = Placement::from_axes(DVec3::X, DVec3::Y, DVec3::Z, DVec3::ZERO).unwrap();
    let mirrored = Placement::from_axes(-DVec3::X, DVec3::Y, DVec3::Z, DVec3::new(1300.0, 2000.0, 45.0)).unwrap();
    let all = k.seen(&[solid(shape, here), solid(shape, mirrored)], &view).unwrap();
    let ends = |of: usize, hidden: bool| {
        let mut on: Vec<_> = all
            .iter()
            .filter(|l| l.of == of && l.hidden == hidden)
            .map(|l| {
                let mut e = l.ends.map(|p| [p.x, p.y].map(|v| v.round() as i64));
                ludwig_math::sorted::sort_by(&mut e, Ord::cmp);
                e
            })
            .collect();
        ludwig_math::sorted::sort_by(&mut on, Ord::cmp);
        on
    };
    assert_eq!(
        ends(0, false),
        [[[0, 5], [0, 95]], [[0, 5], [1200, 5]], [[0, 95], [1200, 95]], [[1200, 5], [1200, 95]]]
    );
    // The mirror image reaches from 100 to 1300 and from 50 to 140 mm: the nearer one hides its lower left part.
    assert!(ends(1, false).contains(&[[100, 95], [100, 140]]) && ends(1, true).contains(&[[100, 50], [100, 95]]));
    assert!(ends(1, false).contains(&[[1300, 50], [1300, 140]]) && ends(1, false).contains(&[[100, 140], [1300, 140]]));
    // Each says which faces it lies between: the outline's first side is the front.
    let faces = k.faces(shape).unwrap();
    let front =
        all.iter().find(|l| l.of == 0 && !l.hidden && l.ends.iter().all(|e| (e.y - 95.0).abs() < 1e-9)).unwrap();
    let mut of = front.faces.map(|f| faces[f].source.unwrap());
    ludwig_math::sorted::sort_by(&mut of, |a, b| {
        matches!(a, FaceSource::Side { .. }).cmp(&matches!(b, FaceSource::Side { .. }))
    });
    assert_eq!(of, [FaceSource::End, FaceSource::Side { profile: 0, segment: 0 }]);

    let e = k.seen(&[solid(shape, here), solid(ShapeKey(99), here)], &view).unwrap_err();
    assert_eq!((e.of, e.why.code), (Some(1), KernelErrorCode::InvalidInput));
    let round = k.prism(&disc(), 0.0, depth(50.0)).unwrap();
    let lean =
        Placement::from_axes(DVec3::X, DVec3::new(0.0, 0.8, 0.6), DVec3::new(0.0, -0.6, 0.8), DVec3::Y * 90.0).unwrap();
    let all = k.seen(&[solid(shape, here), solid(round, lean)], &view).unwrap();
    let ovals: Vec<_> = all.iter().filter(|l| matches!(l.course, Span::Free { .. })).collect();
    let right = |l: &&SeenLine| {
        matches!(l.course, Span::Free { way: Way::Ellipse { long, ratio, .. } }
            if (long.length() - 20.0).abs() < 1e-9 && (ratio - 0.6).abs() < 1e-9)
    };
    assert!(ovals.len() >= 3 && ovals.iter().all(right), "{ovals:?}");
}

/// A disc of 20 mm, in two halves.
fn disc() -> Profile {
    let (a, b) = (DVec2::new(20.0, 0.0), DVec2::new(-20.0, 0.0));
    let half = |(i, from, to)| Segment::arc(i, [from, to], DVec2::ZERO, true, 1e-3).unwrap();
    Profile::new([("0", a, b), ("1", b, a)].map(half).to_vec(), 1e-3).unwrap()
}

#[test]
fn a_turned_ring_says_what_made_each_face() {
    let mut k = SolidKernel::default();
    let (outer, hole) = (rect((20.0, 0.0), (50.0, 40.0)), rect((30.0, 10.0), (40.0, 30.0)));
    let up = [DVec2::ZERO, DVec2::Y];
    let shape = k.revolve(&outer, std::slice::from_ref(&hole), up, None).unwrap();
    let area = 30.0 * 40.0 - 10.0 * 20.0;
    let volume = k.mass(shape).unwrap().volume_mm3;
    assert!((volume - std::f64::consts::TAU * 35.0 * area).abs() < 1e-6, "{volume}");
    // The foot is one flat ring; the wall beside it goes round in two halves.
    let faces = k.faces(shape).unwrap();
    let count = |s| faces.iter().filter(|f| f.source == Some(s)).count();
    let side = |profile, segment| count(FaceSource::Side { profile, segment });
    let back = |profile, segment| count(FaceSource::Back { profile, segment });
    assert_eq!((count(FaceSource::Start), count(FaceSource::End)), (0, 0));
    assert_eq!([0, 1].map(|p| [side(p, 0), back(p, 0), side(p, 1), back(p, 1)]), [[1, 0, 1, 1]; 2]);
    let some: Vec<_> = faces.iter().map(|f| f.source.unwrap()).collect();
    assert!((0..some.len()).all(|i| !some[..i].contains(&some[i])), "{some:?}");

    // Part of the way it has two ends, the first where the region lies.
    let part = k.revolve(&outer, &[hole], up, Some(1.0)).unwrap();
    let faces = k.faces(part).unwrap();
    let start = faces.iter().find(|f| f.source == Some(FaceSource::Start)).unwrap();
    let Surface::Plane { origin, normal } = start.surface else { panic!("a flat face") };
    assert_eq!((origin[2], normal[2].abs(), start.area_mm2), (0.0, 1.0, area));
    // About y, right-handed: x turns towards -z.
    assert!(k.bounds(part).unwrap().max[2] <= 1e-9);

    let across = k.revolve(&outer, &[], [DVec2::new(25.0, 0.0), DVec2::new(25.0, 9.0)], None).unwrap_err();
    assert_eq!(across.code, KernelErrorCode::InvalidInput);
    assert!(across.detail.contains("over the axis"), "{across}");
}
