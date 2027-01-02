//! Folders of the lists (2.60, V545): a sheet and a kept view say in which they lie, and a book without one is written as before.

use crate::eyes::{add, eid};
use ludwig_book::edit::{Edit, EditError, History, Stamp, commit, merge, undo};
use ludwig_book::eye::EyeDef;
use ludwig_book::model::{Anchor, Book, SheetId, SheetKind};

fn st(nonce: u32) -> Stamp {
    Stamp { nonce, at_ms: 1_797_000_000_000 }
}

fn plan() -> SheetId {
    SheetId("plan".into())
}

fn file(folder: Option<&str>) -> Edit {
    Edit::FileSheet { sheet: plan(), folder: folder.map(Into::into) }
}

/// A sheet and a kept view, in no folder.
fn scene() -> (Book, History) {
    let (mut book, mut h) = (Book::new("Folders"), History::default());
    let sheet = Edit::AddSheet { id: plan(), name: "Plan".into(), kind: SheetKind::Paper, anchor: Anchor::PAGE };
    commit(&mut book, &mut h, vec![sheet, add("a", "From the street")], st(1)).unwrap();
    (book, h)
}

fn folder(book: &Book) -> Option<&str> {
    book.sheet(&plan()).unwrap().head.folder.as_deref()
}

#[test]
fn a_folder_lies_in_the_file_and_a_book_without_one_is_written_as_before() {
    let (mut book, mut h) = scene();
    let old = book.to_json();
    assert!(!old.contains("folder"), "{old}");
    assert_eq!(Book::from_json(&old).unwrap().to_json(), old);

    let eye = book.eye(&eid("a")).unwrap().def.clone();
    let filed = Edit::SetEye { id: eid("a"), def: EyeDef { folder: Some("For the client".into()), ..eye } };
    commit(&mut book, &mut h, vec![file(Some("  First ideas ")), filed], st(2)).unwrap();
    let text = book.to_json();
    assert!(text.contains(r#""folder":"First ideas""#) && text.contains(r#""folder":"For the client""#), "{text}");
    let again = Book::from_json(&text).unwrap();
    assert_eq!((again.to_json(), &again), (text, &book));

    let mut other = Book::from_json(&old).unwrap();
    merge(&mut other, &book);
    assert_eq!(folder(&other), Some("First ideas"), "the later change holds in another copy too");

    assert!(undo(&mut book, &mut h, st(3)));
    assert!(!book.to_json().contains("folder"), "both in one step");
}

#[test]
fn a_folder_needs_a_name_and_none_takes_it_out() {
    let (mut book, mut h) = scene();
    let unnamed = EditError::Invalid("a folder needs a name");
    assert_eq!(commit(&mut book, &mut h, vec![file(Some("  "))], st(2)), Err(unnamed));
    commit(&mut book, &mut h, vec![file(Some("First ideas"))], st(3)).unwrap();
    commit(&mut book, &mut h, vec![file(None)], st(4)).unwrap();
    assert_eq!(folder(&book), None);
}
