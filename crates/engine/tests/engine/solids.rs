//! Parts built, named, cut and refused through the session.

use ludwig_engine::command::Command;
use ludwig_engine::model::{CurveSpec, Document, EntityId, Outer, SegmentSpec};
use ludwig_engine::naming::{edge_name, resolve};
use ludwig_engine::persist::{from_json, to_json};
use ludwig_engine::section::Axis;
use ludwig_engine::session::Session;
use ludwig_geometry::units::LengthUnit;
use ludwig_kernel::SolidKernel;
use std::collections::BTreeSet;

fn open(doc: Document) -> Session {
    Session::open(doc, Box::new(SolidKernel::default())).unwrap()
}

/// A flat wall 90 deep with openings, and the ids of the part and of each.
fn wall(width_mm: f64, openings: &[([f64; 2], [f64; 2])]) -> (Session, EntityId, Vec<EntityId>) {
    let mut s = open(Document::empty());
    let outer = Outer::Arched { width_mm, spring_mm: 1450.0, rise_mm: 0.0 };
    s.apply(1, &Command::AddPart { name: "Wall".into(), outer, depth_mm: 90.0 }, false).unwrap();
    let part = s.document().parts[0].id;
    for &(min, max) in openings {
        s.apply(s.revision(), &Command::AddOpening { part, min, max }, false).unwrap();
    }
    let ids = s.document().parts[0].openings.iter().map(|o| o.id).collect();
    (s, part, ids)
}

/// Checks that every face and edge of the part has one name of its own, and gives for each opening's sill where the
/// face of that name lies: its least and greatest x, and its y.
fn sills(s: &Session, part: EntityId) -> Vec<(f64, f64, f64)> {
    let (names, mesh) = (s.face_names(part).unwrap(), s.mesh(part).unwrap());
    assert!(names.iter().all(|n| n.len() == 1), "{names:?}");
    assert_eq!(names.iter().collect::<BTreeSet<_>>().len(), names.len(), "{names:?}");
    let edges: BTreeSet<_> = mesh.edge_faces.iter().map(|f| edge_name(&names, *f).unwrap()).collect();
    assert_eq!(edges.len(), mesh.edges.len());
    assert!(s.reports()[0].diagnostics.is_empty());
    let sill = |id: EntityId| {
        let face = resolve(&names, &format!("opening{}.bottom", id.0)).unwrap();
        let to = mesh.face_starts.get(face + 1).map_or(mesh.triangles.len(), |t| *t as usize);
        let corners = mesh.triangles[mesh.face_starts[face] as usize..to].iter().flatten();
        let p: Vec<[f32; 3]> = corners.map(|i| mesh.positions[*i as usize]).collect();
        assert!(p.iter().all(|q| q[1] == p[0][1]), "a sill is level: {p:?}");
        let x = p.iter().map(|q| f64::from(q[0]));
        (x.clone().fold(f64::MAX, f64::min), x.fold(f64::MIN, f64::max), f64::from(p[0][1]))
    };
    s.document().parts[0].openings.iter().map(|o| sill(o.id)).collect()
}

/// V51.7: sills and heads of two openings lie on the same planes, so their surfaces cannot tell them apart.
#[test]
fn openings_in_line_keep_names_of_their_own() {
    let (mut s, part, ids) = wall(3000.0, &[([110.0, 200.0], [1090.0, 1380.0]), ([1910.0, 200.0], [2890.0, 1380.0])]);
    let before = [(110.0, 1090.0, 200.0), (1910.0, 2890.0, 200.0)];
    assert_eq!(s.reports()[0].faces, 14);
    let names: BTreeSet<String> = s.face_names(part).unwrap().iter().flatten().cloned().collect();
    let sides = ids.iter().flat_map(|i| ["bottom", "right", "top", "left"].map(|n| format!("opening{}.{n}", i.0)));
    let fixed = ["outer.base", "outer.right", "outer.crown", "outer.left", "cap.start", "cap.end"].map(String::from);
    assert_eq!(names, sides.chain(fixed).collect());
    assert_eq!(sills(&s, part), before);

    // An edit moves the face its name stands for, and no other.
    let widen = Command::SetOpening { part, opening: ids[0], min: [100.0, 200.0], max: [1100.0, 1380.0] };
    s.apply(s.revision(), &widen, false).unwrap();
    assert_eq!(sills(&s, part), [(100.0, 1100.0, 200.0), before[1]]);
    s.undo(s.revision()).unwrap();
    assert_eq!(sills(&s, part), before);
    s.redo(s.revision()).unwrap();

    // Without the first opening, the second keeps its name, and so after a save.
    s.apply(s.revision(), &Command::RemoveOpening { part, opening: ids[0] }, false).unwrap();
    assert_eq!(sills(&s, part), [before[1]]);
    s.undo(s.revision()).unwrap();
    let again = open(from_json(&to_json(s.document())).unwrap());
    assert_eq!(sills(&again, part), [(100.0, 1100.0, 200.0), before[1]]);
    assert_eq!(again.face_names(part), s.face_names(part));
}

/// The table of `docs/KERNEL.md` "Flat frame", through the document and its commands, for six occurrences.
#[test]
fn the_flat_frame_measures_and_cuts_exactly() {
    let (mut s, part, ids) = wall(1200.0, &[([110.0, 200.0], [1090.0, 1380.0])]);
    let area = |s: &mut Session| {
        let cut = s.section(Axis::Z, 45.0).unwrap();
        assert!(cut.exact && cut.loops.iter().all(|l| l.closed));
        let sizes: Vec<f64> = cut.dimensions.iter().map(|d| d.value_mm).collect();
        (cut.loops.len(), sizes)
    };
    s.apply(s.revision(), &Command::SetArray { part, columns: 3, rows: 2, pitch_mm: [1350.0, 1750.0] }, false).unwrap();
    assert_eq!(s.reports()[0].volume_mm3, 52_524_000.0);
    assert_eq!((s.reports()[0].bounds_min, s.reports()[0].bounds_max), ([0.0; 3], [1200.0, 1450.0, 90.0]));
    assert_eq!(area(&mut s), (12, vec![1450.0, 1200.0, 1180.0, 980.0]));
    let widen = Command::SetOpening { part, opening: ids[0], min: [100.0, 200.0], max: [1100.0, 1380.0] };
    s.apply(s.revision(), &widen, false).unwrap();
    assert_eq!(s.reports()[0].volume_mm3, 50_400_000.0);
    assert_eq!(area(&mut s), (12, vec![1450.0, 1200.0, 1180.0, 1000.0]));
    // One undo gives all six their volume back, as a new revision.
    let revision = s.undo(s.revision()).unwrap().revision;
    assert_eq!((s.revision(), s.document().instances.len()), (revision, 6));
    assert_eq!(s.reports()[0].volume_mm3, 52_524_000.0);
    assert_eq!(area(&mut s), (12, vec![1450.0, 1200.0, 1180.0, 980.0]));
}

#[test]
fn what_the_kernel_cannot_do_is_refused_and_changes_nothing() {
    let (mut s, part, _) = wall(1200.0, &[([110.0, 200.0], [1090.0, 1380.0])]);
    let (revision, before) = (s.revision(), s.document().clone());
    let arch = Outer::Arched { width_mm: 1200.0, spring_mm: 1450.0, rise_mm: 150.0 };
    let e = s.apply(revision, &Command::SetOuter { part, outer: arch }, false).unwrap_err();
    assert_eq!(e.code, "kernel_unsupported");
    assert_eq!((s.revision(), s.document()), (revision, &before));
    assert_eq!(sills(&s, part).len(), 1);
    let path = std::path::Path::new("never-written.step");
    assert_eq!(s.export_step(part, path, LengthUnit::Millimetre).unwrap_err().code, "kernel_unsupported");
}

#[test]
fn every_refusal_is_named_and_leaves_the_document() {
    let (mut s, part, ids) = wall(1200.0, &[([110.0, 200.0], [1090.0, 1380.0])]);
    let (revision, before, volume) = (s.revision(), s.document().clone(), s.reports()[0].volume_mm3);
    // An outline through these points; the last side stops short of the first point by `gap`.
    let outer = |points: &[[f64; 2]], gap: f64| {
        let side = |i: usize| {
            let to = points[(i + 1) % points.len()];
            let to = if i + 1 == points.len() { [to[0], to[1] + gap] } else { to };
            SegmentSpec { id: i.to_string(), curve: CurveSpec::Line { from: points[i], to } }
        };
        Command::SetOuter { part, outer: Outer::Segments { segments: (0..points.len()).map(side).collect() } }
    };
    let box_ = [[0.0, 0.0], [1200.0, 0.0], [1200.0, 1450.0], [0.0, 1450.0]];
    let near = Command::SetOpening { part, opening: ids[0], min: [0.05, 200.0], max: [1090.0, 1380.0] };
    let cases = [
        ("self_intersection", outer(&[box_[0], box_[2], box_[1], box_[3]], 0.0)),
        ("open_boundary", outer(&box_, 5.0)),
        ("self_intersection", outer(&[[0.0, 0.0], [1200.0, 0.0], [600.0, 0.0]], 0.0)),
        ("near_coincident_cut", near.clone()),
        ("non_positive_depth", Command::SetDepth { part, depth_mm: 0.0 }),
    ];
    for (code, command) in &cases {
        for dry in [true, false] {
            assert_eq!(s.apply(revision, command, dry).unwrap_err().code, *code, "{command:?}");
        }
    }
    let deeper = Command::SetDepth { part, depth_mm: 100.0 };
    assert_eq!(s.apply(revision - 1, &deeper, false).unwrap_err().code, "stale_revision");
    assert!(!s.apply(revision, &deeper, true).unwrap().committed);
    assert_eq!((s.revision(), s.document(), s.reports()[0].volume_mm3), (revision, &before, volume));
    // A file in another unit is refused before it is a document.
    let inches = to_json(&before).replace(r#""length_unit": "mm""#, r#""length_unit": "in""#);
    assert_eq!(from_json(&inches).unwrap_err().code, "unsupported_unit");
}
