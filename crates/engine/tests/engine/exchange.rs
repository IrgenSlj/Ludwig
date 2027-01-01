//! The book's solids as a STEP file: each part once with its names, everywhere it stands, and what is left out told.

use crate::linked::{Rig, add, iid, pid, polyline, rectangle, sid};
use ludwig_book::edit::Edit;
use ludwig_book::frame::Frame;
use ludwig_book::model::{By, Definition, How, With};
use ludwig_math::vec::{Point2, Point3};

fn count(text: &str, what: &str) -> usize {
    text.matches(what).count()
}

#[test]
fn a_file_says_what_the_parts_and_their_faces_are_called() {
    let mut r = Rig::new();
    r.book.project = "House".into();
    let made = r.solids.step(&r.book, "2026-12-23T12:00:00").unwrap();
    assert!(made.left_out.is_empty(), "{:?}", made.left_out);
    assert_eq!(count(&made.text, "=PRODUCT('Frame',"), 1);
    assert_eq!(count(&made.text, "=PRODUCT('House',"), 1);
    assert_eq!(count(&made.text, "=NEXT_ASSEMBLY_USAGE_OCCURRENCE("), 6);
    for face in ["start", "end", "edge 1", "edge 4", "hole 1, edge 1", "hole 1, edge 4"] {
        assert_eq!(count(&made.text, &format!("=ADVANCED_FACE('{face}',")), 1, "{face}");
    }
}

#[test]
fn what_a_cut_left_goes_by_the_part_that_cut_and_what_has_no_solid_is_told() {
    let mut r = Rig::new();
    let block = |name: &str, line: &str, by: Option<&str>, places: usize| Definition {
        name: name.into(),
        of: sid("plan"),
        outline: iid(line),
        holes: vec![],
        how: How::Depth(100.0),
        places: vec![Frame::plan(Point3::new(0.0, 0.0, 0.0)); places].into(),
        with: by.map(|id| With { by: By::Cut, part: pid(id), kept: false }).into_iter().collect(),
        finish: Default::default(),
        halves: vec![],
        about: Default::default(),
    };
    r.edit(vec![
        Edit::DeletePart { id: pid("frame") },
        add("a", rectangle(Point2::new(0.0, 0.0), Point2::new(400.0, 200.0))),
        add("b", rectangle(Point2::new(300.0, 100.0), Point2::new(500.0, 300.0))),
        // It crosses itself, so nothing can stand on it.
        add(
            "bow",
            polyline(&[(0.0, 0.0), (90.0, 90.0), (90.0, 0.0), (0.0, 90.0), (0.0, 0.0)].map(|(x, y)| Point2::new(x, y))),
        ),
        Edit::AddPart { id: pid("door"), def: block("Door", "b", None, 1) },
        Edit::AddPart { id: pid("wall"), def: block("Wall", "a", Some("door"), 1) },
        Edit::AddPart { id: pid("spare"), def: block("Spare", "a", None, 0) },
        Edit::AddPart { id: pid("lost"), def: block("Lost", "bow", None, 1) },
    ]);
    let made = r.solids.step(&r.book, "").unwrap();
    assert_eq!(count(&made.text, "=PRODUCT('Door',"), 0, "it is used up");
    assert_eq!(count(&made.text, "=ADVANCED_FACE('Door: edge "), 2);
    assert_eq!(made.left_out.len(), 2, "{:?}", made.left_out);
    assert!(made.left_out[0].starts_with("Spare: ") && made.left_out[1].starts_with("Lost: "), "{:?}", made.left_out);
    r.edit(vec![Edit::DeletePart { id: pid("wall") }, Edit::DeletePart { id: pid("door") }]);
    assert_eq!(r.solids.step(&r.book, "").unwrap_err().code, "no_solid");
}
