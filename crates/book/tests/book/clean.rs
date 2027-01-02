//! A clean copy of a book (V539): without what was deleted, unless something that stays names it.

use crate::common::p;
use crate::parts::{add, frame, iid, line, pid, scene, st};
use ludwig_book::edit::{Edit, commit};
use ludwig_book::format::clean;
use ludwig_book::layer::{LayerDef, LayerId};
use ludwig_book::model::{Book, SheetId, Strokes};

fn sid(id: &str) -> SheetId {
    SheetId(id.into())
}

/// The live things of a book, as they are saved.
fn live(book: &Book) -> String {
    let mut book = book.clone();
    book.sheets.retain(|s| !s.head.meta.deleted);
    book.sheets.iter_mut().for_each(|s| s.items.retain(|i| !i.meta.deleted));
    book.parts.retain(|part| !part.meta.deleted);
    book.strokes = Strokes::Steps;
    book.to_json()
}

#[test]
fn what_was_deleted_is_not_in_a_clean_copy_and_the_rest_is_as_it_was() {
    let (mut book, mut h) = scene();
    let all = vec![
        Edit::AddPart { id: pid("stays"), def: frame() },
        Edit::AddPart { id: pid("goes"), def: frame() },
        add("note", line(&[p(0.0, 0.0), p(9.0, 9.0)])),
    ];
    commit(&mut book, &mut h, all, st(2)).unwrap();
    let whole = clean(&book.to_json()).unwrap();
    assert_eq!((whole.text, whole.left_out), (book.to_json(), 0), "nothing deleted, nothing changed");

    let gone = vec![
        Edit::DeletePart { id: pid("goes") },
        Edit::Delete { sheet: sid("plan"), id: iid("note") },
        Edit::DeleteSheet { sheet: sid("page") },
    ];
    commit(&mut book, &mut h, gone, st(3)).unwrap();
    let copy = clean(&book.to_json()).unwrap();
    assert_eq!((copy.text.as_str(), copy.left_out), (live(&book).as_str(), 3));
    let read = Book::from_json(&copy.text).unwrap();
    assert_eq!((read.parts.len(), read.sheets.len()), (1, 1));
}

/// Its items keep the look of a deleted layer, so it stays; the other one goes.
#[test]
fn what_is_deleted_stays_where_something_names_it() {
    let (mut book, mut h) = scene();
    let layer = |id: &str| Edit::AddLayer { id: LayerId(id.into()), def: LayerDef::new(id.into()) };
    let Edit::Add { sheet, id, pen, body, .. } = add("note", line(&[p(0.0, 0.0), p(9.0, 9.0)])) else { panic!() };
    let on = Edit::Add { sheet, id, pen, body, layer: Some(LayerId("worn".into())) };
    commit(&mut book, &mut h, vec![layer("worn"), layer("idle"), on], st(2)).unwrap();
    let gone = ["worn", "idle"].map(|id| Edit::DeleteLayer { id: LayerId(id.into()) });
    commit(&mut book, &mut h, gone.into(), st(3)).unwrap();
    let copy = clean(&book.to_json()).unwrap();
    let read = Book::from_json(&copy.text).unwrap();
    let left: Vec<_> = read.layers.iter().map(|l| (l.meta.id.as_str(), l.meta.deleted)).collect();
    assert_eq!((left, copy.left_out), (vec![("worn", true)], 1));
}

/// A line that two views make of one edge has the same id in both: where one of them is deleted, the other is not why it stays.
#[test]
fn a_thing_does_not_name_its_like_in_another_drawing() {
    let (mut book, mut h) = scene();
    let on = |sheet: &str| {
        let Edit::Add { pen, body, layer, .. } = add("", line(&[p(0.0, 0.0), p(9.0, 9.0)])) else { panic!() };
        Edit::Add { sheet: sid(sheet), id: iid("seen/edge"), pen, body, layer }
    };
    commit(&mut book, &mut h, vec![on("plan"), on("page")], st(2)).unwrap();
    commit(&mut book, &mut h, vec![Edit::Delete { sheet: sid("plan"), id: iid("seen/edge") }], st(3)).unwrap();
    let copy = clean(&book.to_json()).unwrap();
    assert_eq!((copy.text.as_str(), copy.left_out), (live(&book).as_str(), 1));
}

#[test]
fn what_is_no_book_is_refused() {
    assert!(clean("{").is_err());
}
