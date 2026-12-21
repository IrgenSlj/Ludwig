//! The engine path on OCCT reproduces the fixture's exact values: the
//! document, commands and session add no error to the kernel's.
#![cfg(feature = "occt")]

use ludwig_engine::command::Command;
use ludwig_engine::persist;
use ludwig_engine::session::Session;
use ludwig_geometry::units::LengthUnit;

/// From `fixtures/modeling/frame-detail.json`.
const VOLUME_MM3: f64 = 63_457_819.064_21;
const EDITED_VOLUME_MM3: f64 = 61_333_819.064_21;

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-6 * b
}

#[test]
fn frame_detail_is_exact_through_the_engine() {
    let mut s = Session::open(persist::frame_detail(), ludwig_geometry_occt::open().unwrap()).unwrap();
    let r = &s.reports()[0];
    assert!(close(r.volume_mm3, VOLUME_MM3) && r.verified, "{r:?}");
    let corners = r.bounds_min.iter().chain(&r.bounds_max).zip([0.0, 0.0, 0.0, 1200.0, 1600.0, 90.0]);
    assert!(corners.into_iter().all(|(m, e)| (m - e).abs() < 0.01), "bbox within 0.01 mm: {r:?}");
    let mesh = s.mesh(r.part).unwrap();
    mesh.check().unwrap();
    assert!(mesh.edges.len() >= 18, "outline, opening and side edges: {}", mesh.edges.len());

    let (part, opening) = (r.part, s.document().parts[0].openings[0].id);
    let widen = Command::SetOpening { part, opening, min: [100.0, 200.0], max: [1100.0, 1380.0] };
    let out = s.apply(1, &widen, false).unwrap();
    assert_eq!((out.revision, out.rebuilt.as_slice()), (2, &[part][..]));
    assert!(close(out.parts[0].volume_mm3, EDITED_VOLUME_MM3), "{:?}", out.parts[0]);

    // Within the reject band of the outline: refused, revision 2 intact.
    let near = Command::SetOpening { part, opening, min: [0.05, 200.0], max: [1100.0, 1380.0] };
    assert_eq!(s.apply(2, &near, false).unwrap_err().code, "near_coincident_cut");
    assert!(close(s.reports()[0].volume_mm3, EDITED_VOLUME_MM3));

    s.undo(2).unwrap();
    assert!(close(s.reports()[0].volume_mm3, VOLUME_MM3));

    let path = std::env::temp_dir().join(format!("ludwig-engine-occt-{}.step", std::process::id()));
    assert!(s.export_step(part, &path, LengthUnit::Millimetre).unwrap().bytes > 1000);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn sections_are_exact_and_dimensioned_once_per_distinct_cut() {
    use ludwig_engine::section::{Axis, DimensionKind};
    let mut s = Session::open(persist::frame_detail(), ludwig_geometry_occt::open().unwrap()).unwrap();
    let sorted = |mut v: Vec<f64>| {
        v.sort_by(f64::total_cmp);
        v
    };

    // Mid-depth: every instance shows the arched outline and the opening.
    let z = s.section(Axis::Z, 45.0).unwrap();
    assert!(z.exact);
    assert_eq!(z.loops.len(), 12, "outline and opening for each of 6 instances");
    assert!(z.loops.iter().all(|l| l.closed));
    let radius: Vec<f64> =
        z.dimensions.iter().filter(|d| d.kind == DimensionKind::Radius).map(|d| d.value_mm).collect();
    assert_eq!(radius.len(), 1, "one instance is dimensioned: {:?}", z.dimensions);
    assert!((radius[0] - 1275.0).abs() < 1e-9, "{radius:?}");
    let lengths = z.dimensions.iter().filter(|d| d.kind == DimensionKind::Length).map(|d| d.value_mm).collect();
    let expected = [980.0, 1180.0, 1200.0, 1450.0];
    let got = sorted(lengths);
    assert!(got.len() == 4 && got.iter().zip(expected).all(|(a, b)| (a - b).abs() < 1e-9), "{got:?}");
    // Every point lies on the cut plane, carried to its instance.
    assert!(z.loops.iter().flat_map(|l| &l.edges).flat_map(|e| &e.points).all(|p| (p[2] - 45.0).abs() < 1e-9));

    // Through the crown of the first column: bottom rail 200 and head 220 deep 90, two rows.
    let x = s.section(Axis::X, 600.0).unwrap();
    assert_eq!(x.loops.len(), 4);
    let got = sorted(x.dimensions.iter().map(|d| d.value_mm).collect());
    assert!(got.iter().zip([90.0, 90.0, 200.0, 220.0]).all(|(a, b)| (a - b).abs() < 1e-9), "{got:?}");
    let ys: Vec<f64> = x.loops.iter().flat_map(|l| &l.edges).flat_map(|e| &e.points).map(|p| p[1]).collect();
    assert!(ys.iter().any(|&y| (y - (1750.0 + 1600.0)).abs() < 1e-9), "second row's crown at 3350");

    assert!(s.section(Axis::X, 5000.0).unwrap().loops.is_empty());
    assert_eq!(s.section(Axis::Y, f64::NAN).unwrap_err().code, "non_finite");
}

/// research/picking-and-naming: every face gets exactly one generative name,
/// edges resolve to unique face pairs, and names follow the geometry through
/// edits and undo.
#[test]
fn generative_names_survive_edits() {
    use ludwig_engine::naming::{edge_name, resolve};
    use ludwig_geometry::DVec3;
    let mut s = Session::open(persist::frame_detail(), ludwig_geometry_occt::open().unwrap()).unwrap();
    let part = s.document().parts[0].id;
    let opening = s.document().parts[0].openings[0].id;
    let side = |s: &Session, name: &str| {
        let names = s.face_names(part).unwrap();
        let mesh = s.mesh(part).unwrap();
        let i = resolve(&names, name).unwrap_or_else(|| panic!("{name} does not resolve: {names:?}"));
        // The face's triangles, as a check on the mesh ranges too.
        let end = mesh.face_starts.get(i + 1).copied().unwrap_or(mesh.triangles.len() as u32);
        let tris = &mesh.triangles[mesh.face_starts[i] as usize..end as usize];
        assert!(!tris.is_empty(), "{name} has no triangles");
        let p = tris.iter().flatten().map(|&v| mesh.positions[v as usize]);
        p.map(|q| DVec3::new(q[0].into(), q[1].into(), q[2].into())).collect::<Vec<_>>()
    };
    let all_x = |pts: &[DVec3], x: f64| pts.iter().all(|p| (p.x - x).abs() < 1e-3);

    let check_unique = |s: &Session| {
        let names = s.face_names(part).unwrap();
        assert_eq!(names.len(), 10, "{names:?}");
        assert!(names.iter().all(|n| n.len() == 1), "{names:?}");
        let mut flat: Vec<&str> = names.iter().map(|n| n[0].as_str()).collect();
        flat.sort_unstable();
        flat.dedup();
        assert_eq!(flat.len(), 10, "names are unique: {flat:?}");
        let mesh = s.mesh(part).unwrap();
        let mut edges: Vec<String> =
            mesh.edge_faces.iter().map(|&f| edge_name(&names, f).expect("every edge has two named faces")).collect();
        let n = edges.len();
        edges.sort();
        edges.dedup();
        assert_eq!((n, edges.len()), (24, 24), "edge names are unique: {edges:?}");
        assert!(s.reports()[0].diagnostics.is_empty(), "{:?}", s.reports()[0].diagnostics);
    };
    check_unique(&s);
    let o = format!("opening{}", opening.0);
    assert!(all_x(&side(&s, "outer.right"), 1200.0));
    assert!(all_x(&side(&s, &format!("{o}.left")), 110.0));

    let wider = Command::SetOuter {
        part,
        outer: ludwig_engine::model::Outer::Arched { width_mm: 1300.0, spring_mm: 1450.0, rise_mm: 150.0 },
    };
    s.apply(1, &wider, false).unwrap();
    let moved = Command::SetOpening { part, opening, min: [150.0, 200.0], max: [1090.0, 1380.0] };
    s.apply(2, &moved, false).unwrap();
    check_unique(&s);
    assert!(all_x(&side(&s, "outer.right"), 1300.0), "the same name follows the moved face");
    assert!(all_x(&side(&s, &format!("{o}.left")), 150.0));

    s.undo(3).unwrap();
    s.undo(4).unwrap();
    check_unique(&s);
    assert!(all_x(&side(&s, "outer.right"), 1200.0));
}

/// A copy's cut is its own, whatever was cut before it. Each copy here is close to another: moved off the plane by half
/// a thousandth, tilted by 0.00004 rad (0.048 mm across its width), mirrored, or moved along the plane. Cut together, in
/// either order, each must equal its cut alone and lie on the plane.
#[test]
fn a_copy_near_another_is_cut_on_the_plane_and_not_borrowed() {
    use ludwig_engine::model::Instance;
    use ludwig_engine::section::{Axis, CutLoop, SectionView};
    let doc = persist::frame_detail();
    let (part, id) = (doc.instances[0].part, doc.instances[0].id);
    let flat = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    let (sin, cos) = 0.000_04_f64.sin_cos();
    let placed = [
        (flat, [0.0, 0.0, 0.0]),
        (flat, [0.0, 0.0, 0.0005]),
        ([[cos, 0.0, sin], [0.0, 1.0, 0.0], [-sin, 0.0, cos]], [0.0, 0.0, 0.0]),
        ([[-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], [-50.0, 0.0, 0.0]),
        (flat, [1350.0, 1750.0, 0.0]),
    ];
    let cut = |which: &[usize]| -> SectionView {
        let mut d = doc.clone();
        d.parts[0].array = None;
        d.instances = which.iter().map(|&i| Instance { id, part, axes: placed[i].0, origin: placed[i].1 }).collect();
        for (n, inst) in d.instances.iter_mut().enumerate() {
            inst.id = doc.instances[n].id;
        }
        Session::open(d, ludwig_geometry_occt::open().unwrap()).unwrap().section(Axis::Z, 45.0).unwrap()
    };
    let points = |l: &CutLoop| -> Vec<[f64; 3]> { l.edges.iter().flat_map(|e| e.points.clone()).collect() };
    for order in [[0, 1, 2, 3, 4], [4, 3, 2, 1, 0], [2, 0, 1, 4, 3]] {
        let all = cut(&order);
        // The tilted plane cuts the arch in an ellipse, which has no radius to report: that view is not exact.
        assert!(!all.exact, "{order:?}");
        assert_eq!(all.loops.len(), 2 * order.len());
        for (n, &i) in order.iter().enumerate() {
            let alone = cut(&[i]);
            let own: Vec<&CutLoop> = all.loops.iter().filter(|l| l.instance == doc.instances[n].id).collect();
            assert_eq!(own.len(), alone.loops.len());
            for (a, b) in own.iter().zip(&alone.loops) {
                assert!(a.closed && b.closed);
                let (a, b) = (points(a), points(b));
                assert_eq!(a.len(), b.len());
                for (p, q) in a.iter().zip(&b) {
                    assert!((p[2] - 45.0).abs() <= 1e-6, "copy {i} in {order:?} is off the plane: {p:?}");
                    assert!((0..3).all(|k| (p[k] - q[k]).abs() <= 1e-6), "copy {i} in {order:?}: {p:?}, alone {q:?}");
                }
            }
        }
        // The copy moved along the plane and the one mirrored sideways meet the part on the very same plane as the
        // first: they share its cut and go without dimensions of their own.
        let own_dimensions: usize = (0..3).map(|i| cut(&[i]).dimensions.len()).sum();
        assert_eq!(all.dimensions.len(), own_dimensions, "{order:?}");
    }
    assert!(cut(&[0, 1, 3, 4]).exact, "without the tilted copy every edge is a line or an arc");
}
