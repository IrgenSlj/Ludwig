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
