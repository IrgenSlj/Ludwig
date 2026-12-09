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
