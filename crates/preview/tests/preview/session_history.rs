//! Preview 0 session history through the normal writer and persisted document.

use ludwig_engine::command::Command;
use ludwig_engine::model::Document;
use ludwig_engine::persist;
use ludwig_engine::session::Session;

fn open(doc: Document) -> Session {
    Session::open(doc, ludwig_geometry_truck::open().unwrap()).unwrap()
}

#[test]
fn mesh_generation_tracks_geometry_independently_of_dry_runs_and_instance_placement() {
    let mut s = open(persist::frame_detail());
    let part = s.document().parts[0].id;
    let adjust = Command::SetDepth { part, depth_mm: 100.0 };
    assert_eq!(s.mesh_generation(part), Some(1));
    s.apply(1, &adjust, true).unwrap();
    assert_eq!(s.mesh_generation(part), Some(1));
    s.apply(1, &Command::SetArray { part, columns: 3, rows: 2, pitch_mm: [-1350.0, 1750.0] }, false).unwrap();
    assert_eq!(s.mesh_generation(part), Some(1));
    s.apply(2, &adjust, false).unwrap();
    assert_eq!(s.mesh_generation(part), Some(3));
    s.undo(3).unwrap();
    assert_eq!(s.mesh_generation(part), Some(4));
}

#[test]
fn undo_and_redo_preserve_the_full_200_edit_window() {
    for edits in [200, 201] {
        let mut s = open(persist::frame_detail());
        let part = s.document().parts[0].id;
        let initial_name = s.document().parts[0].name.clone();
        for n in 1..=edits {
            let out = s.apply(s.revision(), &Command::RenamePart { part, name: format!("Part {n}") }, false).unwrap();
            assert!(out.rebuilt.is_empty());
        }
        for _ in 0..200 {
            s.undo(s.revision()).unwrap();
        }
        assert_eq!(s.undo(s.revision()).unwrap_err().code, "nothing_to_undo");
        assert_eq!(s.document().parts[0].name, if edits == 200 { initial_name } else { "Part 1".into() });
        for _ in 0..200 {
            s.redo(s.revision()).unwrap();
        }
        assert_eq!(s.redo(s.revision()).unwrap_err().code, "nothing_to_redo");
        assert_eq!(s.document().parts[0].name, format!("Part {edits}"));
        assert_eq!(s.revision(), 1 + edits + 400);
    }
}

#[test]
fn a_discarded_branch_never_lends_its_ids_to_a_new_branch_even_after_reopen() {
    let start = persist::frame_detail();
    let part = start.parts[0].id;
    let resize = |columns, rows| Command::SetArray { part, columns, rows, pitch_mm: [1350.0, 1750.0] };
    let mut s = open(start.clone());
    s.apply(1, &resize(4, 2), true).unwrap();
    assert_eq!((s.revision(), s.document()), (1, &start));
    s.apply(1, &resize(4, 2), false).unwrap();
    let expanded = s.document().clone();
    assert_eq!(expanded.next_id, start.next_id + 2);
    s.undo(2).unwrap();
    assert_eq!(s.document().instances, start.instances);
    assert_eq!(s.document().next_id, expanded.next_id);
    s.redo(3).unwrap();
    assert_eq!(s.document(), &expanded);
    s.undo(4).unwrap();
    let undone = s.document().clone();
    let bad = Command::AddOpening { part, min: [-10.0, 100.0], max: [10.0, 200.0] };
    assert!(s.apply(5, &bad, false).is_err());
    assert_eq!((s.revision(), s.document()), (5, &undone));
    assert!(s.can_redo());
    let reopened = persist::from_json(&persist::to_json(s.document())).unwrap();
    assert_eq!(reopened, undone);
    let mut reopened = open(reopened);
    for session in [&mut s, &mut reopened] {
        session.apply(session.revision(), &resize(3, 3), false).unwrap();
        let result = session.document();
        assert_eq!(&result.instances[..start.instances.len()], start.instances);
        assert_eq!(result.instances[6..].iter().map(|i| i.id.0).collect::<Vec<_>>(), [11, 12, 13]);
        assert_eq!(result.next_id, 14);
        assert!(!session.can_redo());
    }
}

#[test]
fn allocator_exhaustion_refuses_an_entire_command() {
    let mut doc = persist::frame_detail();
    doc.next_id = u64::MAX - 1;
    let part = doc.parts[0].id;
    let mut session = open(doc.clone());
    let resize = Command::SetArray { part, columns: 4, rows: 2, pitch_mm: [1350.0, 1750.0] };
    assert_eq!(session.apply(1, &resize, false).unwrap_err().code, "entity_ids_exhausted");
    assert_eq!((session.revision(), session.document()), (1, &doc));
    assert!(!session.can_undo());
}
