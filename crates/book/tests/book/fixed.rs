//! The views that every project has are the same in every one (2.35, V434): none is renamed, moved, turned or deleted, and what each
//! looks like is the person's own.

use crate::common::p;
use crate::views::{add, sid, st};
use ludwig_book::edit::{Edit, EditError, History, commit, redo, undo};
use ludwig_book::frame::Frame;
use ludwig_book::gone;
use ludwig_book::model::{Body, Book, Edge, ItemId, Note, Path, SheetKind};
use ludwig_book::placed::Seen;
use ludwig_book::section::{self, Shows, Side};
use ludwig_book::view::Home;
use ludwig_book::views::{VIEWS, View};
use ludwig_book::{Point3, Vec2};
use ludwig_math::tol::Tol;
use ludwig_plane::path::{self, Span};

/// A project with the drawing of each view that has one, called as the view is, and one drawing of the person's own on the plane of the front.
fn project() -> (Book, History) {
    let (mut book, mut h) = (Book::new("Fixed"), History::default());
    for view in VIEWS {
        commit(&mut book, &mut h, stand(view), st(1)).unwrap();
    }
    let frame = Side::Front.plane(Seen::Elevation, [Point3::ORIGIN; 2]);
    let own = Edit::AddView { id: sid("own"), name: "Own".into(), frame, shows: Shows::new(Seen::Elevation) };
    commit(&mut book, &mut h, vec![own], st(2)).unwrap();
    (book, h)
}

/// What makes the drawing of a view, its id that of the view; nothing for one without a drawing.
fn stand(view: &View) -> Vec<Edit> {
    let Some((side, seen)) = view.stands() else { return Vec::new() };
    let frame = side.first(seen);
    let made = Edit::AddView { id: sid(view.id), name: view.name.into(), frame, shows: Shows::new(seen) };
    vec![made, Edit::StandView { sheet: sid(view.id), side }]
}

/// All that would make another view of it.
fn changes(id: &str) -> Vec<Edit> {
    let sheet = sid(id);
    vec![
        Edit::RenameSheet { sheet: sheet.clone(), name: "Street".into() },
        Edit::PlaceSheet { sheet: sheet.clone(), frame: Frame::plan(Point3::new(0.0, 0.0, 2800.0)) },
        Edit::TurnSheet { sheet: sheet.clone(), kind: SheetKind::Trace },
        Edit::KeepOutlines { sheet: sheet.clone() },
        Edit::DeleteSheet { sheet },
    ]
}

#[test]
fn a_view_of_every_project_is_not_renamed_moved_turned_or_deleted() {
    let (mut book, mut h) = project();
    let was = book.to_json();
    let drawn: Vec<&View> = VIEWS.iter().filter(|v| v.stands().is_some()).collect();
    assert!(!drawn.is_empty());
    for view in drawn {
        let (side, _) = view.stands().unwrap();
        let other = if side == Side::Back { Side::Left } else { Side::Back };
        let round = Edit::StandView { sheet: sid(view.id), side: other };
        for edit in changes(view.id).into_iter().chain([round]) {
            let said = format!("{edit:?}");
            let why = commit(&mut book, &mut h, vec![edit], st(3)).expect_err(&said);
            assert_eq!(why, EditError::Fixed(view.name.into()), "{said}");
        }
        assert_eq!(gone::drawing(&book, &sid(view.id)).unwrap_err(), EditError::Fixed(view.name.into()));
    }
    assert_eq!(book.to_json(), was);
    let said = EditError::Fixed("Front".into()).to_string();
    assert_eq!(said, "every project has this view: Front can be hidden, but not renamed, moved, turned or deleted");

    // A drawing of the person's own beside it, seen from the same side, takes each of them.
    for edit in changes("own") {
        let (mut book, mut h) = project();
        let said = format!("{edit:?}");
        commit(&mut book, &mut h, vec![edit], st(3)).expect(&said);
    }
}

#[test]
fn how_such_a_view_looks_is_the_persons_own_and_so_is_what_is_drawn_on_it() {
    let (mut book, mut h) = project();
    let front = || sid("front");
    let home = Home { centre: p(10.0, 20.0), mm_per_unit: 2.0, turn: Vec2::new(1.0, 0.0) };
    let note = Body::Note(Note::standing("north".into(), p(0.0, 0.0), 100.0));
    let edits = vec![
        Edit::SheetState { sheet: front(), hidden: true, locked: false, opacity: 0.5 },
        Edit::StyleSheet { sheet: front(), paper: None, veil: 0.2, edge: Edge::Cut, rect: None },
        Edit::SetShows { sheet: front(), beyond: true, hidden: true },
        Edit::SetHome { sheet: front(), home: Some(home) },
        Edit::MoveSheet { sheet: front(), above: Some(sid("own")) },
        add("front", "note", note),
    ];
    for edit in edits {
        let said = format!("{edit:?}");
        commit(&mut book, &mut h, vec![edit], st(3)).expect(&said);
    }
    let head = &book.sheet(&front()).unwrap().head;
    assert_eq!((head.hidden, head.opacity, head.name.as_str(), head.stands), (true, 0.5, "Front", Some(Side::Front)));
}

/// It was made in a step, and Undo takes that step back whole.
#[test]
fn undo_goes_past_the_step_that_made_it() {
    let (mut book, mut h) = (Book::new("Fixed"), History::default());
    commit(&mut book, &mut h, stand(&VIEWS[1]), st(1)).unwrap();
    assert!(undo(&mut book, &mut h, st(2)));
    assert!(book.sheet(&sid("front")).is_none_or(|s| s.head.meta.deleted));
    assert!(redo(&mut book, &mut h, st(3)));
    assert_eq!(book.sheet(&sid("front")).unwrap().head.stands, Some(Side::Front));
}

/// Older files let a view be renamed, and one that was moved became a drawing of the person's own. Both stay as they were.
#[test]
fn an_old_file_keeps_its_own_drawings() {
    let (book, _) = project();
    let old = book.to_json().replacen(r#""name":"Front""#, r#""name":"Street""#, 1);
    let mut book = Book::from_json(&old).unwrap();
    assert_eq!(book.to_json(), old);
    let mut h = History::default();
    for edit in changes("front") {
        assert_eq!(commit(&mut book, &mut h, vec![edit], st(3)), Err(EditError::Fixed("Street".into())));
    }
    assert!(book.sheet(&sid("own")).unwrap().head.stands.is_none());
    let rename = Edit::RenameSheet { sheet: sid("own"), name: "Front".into() };
    commit(&mut book, &mut h, vec![rename, Edit::DeleteSheet { sheet: sid("own") }], st(3)).unwrap();
}

/// Sections from the back and the left show the other side of the cut of two that stay. An older file's are there as they were, where they
/// were, and the person's own.
#[test]
fn a_section_from_the_back_of_an_old_file_is_a_drawing_of_ones_own() {
    let (mut book, mut h) = (Book::new("Old"), History::default());
    let frame = Side::Back.plane(Seen::Section, [Point3::ORIGIN, Point3::new(4000.0, 3000.0, 2500.0)]);
    let made = Edit::AddView { id: sid("back"), name: "Section, back".into(), frame, shows: Shows::new(Seen::Section) };
    let drawn = path::Path::new(p(0.0, 0.0), &[Span::Line { to: p(-100.0, 0.0) }], Tol::RESOLUTION).unwrap();
    let line = Body::Path(Path::new(drawn, 1.0));
    let edits = vec![made, Edit::StandView { sheet: sid("back"), side: Side::Back }, add("back", "line", line)];
    commit(&mut book, &mut h, edits, st(1)).unwrap();
    let plane = |book: &Book| {
        let sheet = book.sheet(&sid("back")).unwrap();
        section::plane_of(sheet, sheet.item(&ItemId("line".into())).unwrap())
    };
    let (was, head) = (plane(&book), book.sheet(&sid("back")).unwrap().head.clone());

    let mut old = Book::from_json(&book.to_json()).unwrap();
    let now = &old.sheet(&sid("back")).unwrap().head;
    assert_eq!((now.stands, now.shows, &now.name, &now.anchor), (None, head.shows, &head.name, &head.anchor));
    assert_eq!(plane(&old), was, "a line on it lies where it did");
    for edit in changes("back") {
        let said = format!("{edit:?}");
        commit(&mut old.clone(), &mut History::default(), vec![edit], st(3)).expect(&said);
    }
    commit(&mut old, &mut h, vec![Edit::DeleteSheet { sheet: sid("back") }], st(3)).unwrap();
}
