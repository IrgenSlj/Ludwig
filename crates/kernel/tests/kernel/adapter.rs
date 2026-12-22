//! The kernel through Ludwig's 3D seam only, as the engine sees it.

use ludwig_geometry::DVec2;
use ludwig_geometry::kernel::{
    CurveKind, Deflection, FaceSource, KernelAdapter, KernelErrorCode, SectionPlane, ShapeKey, Surface, Validity,
};
use ludwig_geometry::placement::Placement;
use ludwig_geometry::profile::{Curve2, Profile, Segment, SegmentId};
use ludwig_geometry::units::PositiveDepthMm;
use ludwig_kernel::SolidKernel;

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
        let curve = Curve2::Line { from: DVec2::from_array(corners[i]), to: DVec2::new(to[0], to[1] - gap) };
        Segment { id: SegmentId::new(i.to_string()), curve }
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

#[test]
fn what_it_cannot_do_it_says() {
    let (mut k, shape) = frame();
    let (a, b) = (DVec2::new(0.0, 0.0), DVec2::new(10.0, 0.0));
    let arc = Curve2::Arc { from: b, to: a, center: DVec2::new(5.0, 0.0), radius: 5.0, ccw: true };
    let half = [("base", Curve2::Line { from: a, to: b }), ("bow", arc)];
    let half = half.map(|(id, curve)| Segment { id: SegmentId::new(id), curve });
    let half = Profile::new(half.to_vec(), 1e-3).unwrap();
    let codes = [
        k.prism(&half, 0.0, depth(1.0)).unwrap_err().code,
        k.extrude(&rect((-9.0, -9.0), (90.0, 90.0)), &[half], 0.0, depth(1.0)).unwrap_err().code,
        k.cut(shape, shape).unwrap_err().code,
        k.place(shape, &Placement::identity()).unwrap_err().code,
    ];
    assert_eq!(codes, [KernelErrorCode::Unsupported; 4]);
    k.release(shape);
    assert_eq!(k.mass(shape).unwrap_err().code, KernelErrorCode::InvalidInput);
}
