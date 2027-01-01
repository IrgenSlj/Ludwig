//! Layers of a sketch's own (2.7, V284): each says which sketch it is of, and goes with it.

use ludwig_book::Point2;
use ludwig_book::edit::{Edit, EditError, History, Stamp, commit, undo};
use ludwig_book::gone;
use ludwig_book::layer::{LayerDef, LayerId, Own};
use ludwig_book::model::{Anchor, Body, Book, ItemId, Path, Pen, SheetId, SheetKind};
use ludwig_book::pen::Colour;
use ludwig_math::tol::Tol;
use ludwig_plane::path::{self, Span};

fn st(nonce: u32) -> Stamp {
    Stamp { nonce, at_ms: 1_797_000_000_000 }
}

fn sid(id: &str) -> SheetId {
    SheetId(id.into())
}

fn lid(id: &str) -> LayerId {
    LayerId(id.into())
}

fn of(sheet: &str, name: &str) -> LayerDef {
    LayerDef { of: Some(sid(sheet)), ..LayerDef::new(name.into()) }
}

fn line(y: f64) -> Body {
    let to = Point2::new(100.0, y);
    Body::Path(Path::new(path::Path::new(Point2::new(0.0, y), &[Span::Line { to }], Tol::RESOLUTION).unwrap(), 1.0))
}

fn add(sheet: &str, id: &str, pen: Pen, layer: Option<&str>) -> Edit {
    Edit::Add { sheet: sid(sheet), id: ItemId(id.into()), pen, layer: layer.map(lid), body: line(1.0) }
}

fn ink() -> Pen {
    Pen { colour: Some(Colour(0x20_60c0)), ..Pen::default() }
}

/// A drawing with two sketches over it; each has a layer "Shadows", and the project has one too. A mark lies on the first.
fn scene() -> (Book, History) {
    let (mut book, mut h) = (Book::new("Sketches"), History::default());
    let sheet = |id: &str, kind| Edit::AddSheet { id: sid(id), name: id.into(), kind, anchor: Anchor::PAGE };
    let edits = vec![
        sheet("plan", SheetKind::Paper),
        sheet("one", SheetKind::Trace),
        sheet("two", SheetKind::Trace),
        Edit::AddLayer { id: lid("all"), def: LayerDef::new("Shadows".into()) },
        Edit::AddLayer { id: lid("l1"), def: of("one", "Shadows") },
        Edit::AddLayer { id: lid("l2"), def: of("two", "Shadows") },
        add("one", "a", ink(), Some("l1")),
    ];
    commit(&mut book, &mut h, edits, st(1)).unwrap();
    (book, h)
}

fn on(book: &Book, sheet: &str, id: &str) -> Option<String> {
    let item = book.sheet(&sid(sheet)).unwrap().item(&ItemId(id.into())).unwrap();
    book.layer_of(item).map(|l| l.meta.id.clone())
}

#[test]
fn a_sketch_has_layers_of_its_own_and_the_project_does_not_list_them() {
    let (book, _) = scene();
    let names = |all: Vec<&ludwig_book::layer::Layer>| all.iter().map(|l| l.meta.id.clone()).collect::<Vec<_>>();
    assert_eq!(names(book.live_layers().collect()), ["all"]);
    assert_eq!(names(book.layers_of(&sid("one")).collect()), ["l1"]);
    assert_eq!(names(book.layers_of(&sid("two")).collect()), ["l2"]);
    assert_eq!(book.layer_named("shadows", None).unwrap().meta.id, "all", "a name that a call says is the project's");
    let called = |on: &str| book.layer_called(Some(&sid(on)), " shadows", None).map(|l| l.meta.id.as_str());
    assert_eq!([called("one"), called("two"), called("none")], [Some("l1"), Some("l2"), None], "on a sketch, its own");
}

#[test]
fn a_mark_on_it_keeps_the_pen_it_was_drawn_with() {
    let (mut book, mut h) = scene();
    let pen = |book: &Book| book.pen(book.sheet(&sid("one")).unwrap().item(&ItemId("a".into())).unwrap());
    assert_eq!(pen(&book), ink());
    let heavy = LayerDef { weight: 100, colour: Some(Colour(0xff_0000)), ..of("one", "Shadows") };
    commit(&mut book, &mut h, vec![Edit::SetLayer { id: lid("l1"), def: heavy }], st(2)).unwrap();
    assert_eq!(pen(&book), ink(), "a sketch's layer has no look to give");
}

#[test]
fn nothing_of_another_sheet_lies_on_it() {
    let (mut book, mut h) = scene();
    commit(&mut book, &mut h, vec![add("two", "b", ink(), None)], st(2)).unwrap();
    let lay = Edit::Lay { sheet: sid("two"), id: ItemId("b".into()), layer: Some(lid("l1")), own: Own::default() };
    assert!(
        matches!(commit(&mut book, &mut h, vec![lay], st(3)), Err(EditError::Invalid(why)) if why.contains("another sketch"))
    );
    // A mark that is copied to another sheet leaves the layer behind.
    commit(&mut book, &mut h, vec![add("plan", "c", ink(), Some("l1"))], st(4)).unwrap();
    assert_eq!((on(&book, "one", "a"), on(&book, "plan", "c")), (Some("l1".into()), None));
}

#[test]
fn it_is_of_a_sketch_that_is_there_and_stays_with_it() {
    let (mut book, mut h) = scene();
    let mut no = |edit| commit(&mut book, &mut h, vec![edit], st(2)).is_err();
    assert!(no(Edit::AddLayer { id: lid("l3"), def: of("plan", "On a drawing") }));
    assert!(no(Edit::AddLayer { id: lid("l3"), def: of("nowhere", "On nothing") }));
    assert!(no(Edit::SetLayer { id: lid("l1"), def: of("two", "Shadows") }));
    assert!(no(Edit::SetLayer { id: lid("all"), def: of("one", "Shadows") }));
    assert!(no(Edit::SetLayer { id: lid("l1"), def: LayerDef::new("Shadows".into()) }));
}

#[test]
fn a_sketch_with_layers_stays_a_sketch_and_one_with_a_background_may_become_a_drawing() {
    let (mut book, mut h) = scene();
    let turn = |id: &str| vec![Edit::TurnSheet { sheet: sid(id), kind: SheetKind::Paper }];
    assert!(commit(&mut book, &mut h, turn("one"), st(2)).is_err());
    let behind = LayerDef { system: Some("Behind".into()), ..of("two", "two") };
    let edits = vec![Edit::DeleteLayer { id: lid("l2") }, Edit::AddLayer { id: lid("l3"), def: behind }];
    commit(&mut book, &mut h, edits, st(3)).unwrap();
    commit(&mut book, &mut h, turn("two"), st(4)).unwrap();
}

#[test]
fn a_sketch_goes_with_its_layers_and_one_undo_brings_all_back() {
    let (mut book, mut h) = scene();
    let was = book.to_json();
    let edits = gone::drawing(&book, &sid("one")).unwrap();
    commit(&mut book, &mut h, edits, st(2)).unwrap();
    assert!(book.layers_of(&sid("one")).next().is_none());
    assert!(book.layers_of(&sid("two")).next().is_some());
    assert!(undo(&mut book, &mut h, st(3)));
    assert_eq!((book.layers_of(&sid("one")).count(), on(&book, "one", "a")), (1, Some("l1".into())));
    assert_ne!(was, book.to_json(), "an undo is a newer version, not an older file");
}

#[test]
fn a_saved_book_says_whose_it_is_and_an_older_one_is_written_back_unchanged() {
    let (book, _) = scene();
    let text = book.to_json();
    assert_eq!(text.matches(r#""of":"one""#).count(), 1);
    assert_eq!(Book::from_json(&text).unwrap().to_json(), text);
    let (mut old, mut h) = (Book::new("Old"), History::default());
    commit(&mut old, &mut h, vec![Edit::AddLayer { id: lid("w"), def: LayerDef::new("Walls".into()) }], st(1)).unwrap();
    assert!(!old.to_json().contains(r#""of""#), "what is not said is not written");
}
