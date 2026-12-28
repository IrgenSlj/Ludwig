//! A placed view's name and scale, written under what it shows (V160).

use crate::common::p;
use crate::dxf::sid;
use ludwig_book::beside;
use ludwig_book::edit::{Edit, History, Stamp, commit};
use ludwig_book::frame::Frame;
use ludwig_book::model::{Anchor, Body, Book, ItemId, Path, Place, SheetKind, View};
use ludwig_book::pen::Pen;
use ludwig_book::{Vec2, json};
use ludwig_math::tol::Tol;
use ludwig_plane::path::{self, Span};

fn edit(book: &mut Book, edits: Vec<Edit>) {
    commit(book, &mut History::default(), edits, Stamp { nonce: 1, at_ms: 1 }).unwrap();
}

fn add(sheet: &str, id: &str, body: Body) -> Edit {
    Edit::Add { sheet: sid(sheet), id: ItemId(id.into()), pen: Pen::default(), layer: None, body }
}

fn view(scale: f64, titled: bool) -> View {
    View { titled, ..View::whole(sid("figure"), scale) }
}

/// A line of 5 m from 1000, 200 on a figure, and a page to show it on.
fn rig() -> Book {
    let mut book = Book::new("p");
    let on = Anchor::View { view: "plan".into(), frame: Frame::plan(Default::default()) };
    let line = path::Path::new(p(1000.0, 200.0), &[Span::Line { to: p(6000.0, 200.0) }], Tol::RESOLUTION).unwrap();
    let sheet = |id: &str, name: &str, anchor| Edit::AddSheet {
        id: sid(id),
        name: name.into(),
        kind: SheetKind::Paper,
        anchor,
    };
    edit(
        &mut book,
        vec![
            sheet("figure", "Section A", on),
            add("figure", "wall", Body::Path(Path::new(line, 1.0))),
            sheet("page", "Page", Anchor::PAGE),
        ],
    );
    book
}

/// What stands under the views of the page, and where its base line starts.
fn titles(book: &Book) -> Vec<(String, [f64; 2])> {
    let items = beside::items(book, book.sheet(&sid("page")).unwrap());
    let said = |body: &Body| match body {
        Body::Note(n) => (n.text.clone(), [n.at.x, n.at.y].map(f64::round)),
        other => panic!("{other:?}"),
    };
    items.iter().map(|i| said(&i.body)).collect()
}

#[test]
fn a_view_says_its_name_and_its_scale_under_what_it_shows() {
    let mut book = rig();
    edit(
        &mut book,
        vec![add("page", "v", Body::View(view(50.0, true))), add("page", "w", Body::View(view(50.0, false)))],
    );
    let at_first = titles(&book);
    let [(name, at), (scale, beside)] = &at_first[..] else { panic!("{at_first:?}") };
    assert_eq!((name.as_str(), scale.as_str()), ("Section A", "1:50"));
    // The line starts at 20, 4 on the page.
    assert!((at[0] - 20.0).abs() <= 1.0 && at[1] < 4.0 && at[1] > -8.0, "{at:?}");
    assert!(beside[0] > at[0] + 15.0, "the scale stands after the name: {beside:?}");

    // It is made anew from what the view is now, so it follows a new name, a new scale and a move.
    edit(
        &mut book,
        vec![
            Edit::RenameSheet { sheet: sid("figure"), name: "Section B".into() },
            Edit::Resize {
                sheet: sid("page"),
                id: ItemId("v".into()),
                scale: 2.5,
                mirrored: false,
                place: Place::translate(Vec2::new(100.0, 0.0)),
            },
        ],
    );
    let now = titles(&book);
    assert_eq!((now[0].0.as_str(), now[1].0.as_str()), ("Section B", "1:2.5"));
    assert!((now[0].1[0] - 500.0).abs() <= 1.0, "{now:?}");
}

#[test]
fn a_title_is_switched_in_its_view_and_kept_in_the_file() {
    let mut book = rig();
    edit(&mut book, vec![add("page", "v", Body::View(view(50.0, false)))]);
    assert_eq!(titles(&book), []);
    let titled = |id: &str, titled| Edit::TitleView { sheet: sid("page"), id: ItemId(id.into()), titled };
    edit(&mut book, vec![titled("v", true)]);
    assert_eq!(titles(&book).len(), 2);
    let again: Body = json::from_str(&json::to_string(&Body::View(view(50.0, true)))).unwrap();
    assert_eq!(again, Body::View(view(50.0, true)), "the file keeps it");
    let old = json::to_string(&Body::View(view(50.0, false)));
    assert!(!old.contains("titled"), "a view without one is written as before: {old}");

    let mut history = History::default();
    let stamp = Stamp { nonce: 2, at_ms: 2 };
    edit(&mut book, vec![add("page", "line", rig().sheet(&sid("figure")).unwrap().items[0].body.clone())]);
    assert!(commit(&mut book, &mut history, vec![titled("line", true)], stamp).is_err(), "only a view has one");
}

#[test]
fn a_view_of_nothing_yet_has_no_title() {
    let mut book = rig();
    edit(
        &mut book,
        vec![
            Edit::Delete { sheet: sid("figure"), id: ItemId("wall".into()) },
            add("page", "v", Body::View(view(50.0, true))),
        ],
    );
    assert_eq!(titles(&book), []);
}
