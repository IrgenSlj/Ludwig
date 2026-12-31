//! How high a thing lies over its drawing (2.43, V443): a line has a place of its own in the model, whatever the drawing it is on.

use crate::common::p;
use crate::views::{iid, sid, st};
use ludwig_book::edit::{Edit, EditError, History, commit, undo};
use ludwig_book::figures::{Eye, drawn, edges, pieces, reach, under};
use ludwig_book::frame::Frame;
use ludwig_book::model::{Anchor, Body, Book, Path, SheetKind};
use ludwig_book::pen::Pen;
use ludwig_book::section::{Side, level, plane_of, standing};
use ludwig_book::{Point3, Vec3};
use ludwig_math::tol::Tol;
use ludwig_plane::path::{self, Span};

const TOP: Frame =
    Frame::Plane { origin: Point3::new(0.0, 0.0, 0.0), u: Vec3::new(1.0, 0.0, 0.0), v: Vec3::new(0.0, 1.0, 0.0) };
/// Where a front that every project has stands before solids that end at y -500.
const FRONT: Frame =
    Frame::Plane { origin: Point3::new(0.0, -1500.0, 0.0), u: Vec3::new(1.0, 0.0, 0.0), v: Vec3::new(0.0, 0.0, 1.0) };

/// A plan, a front that every project has and a page, each with a line from 0,0 to 1000,0.
fn drawings() -> (Book, History) {
    let (mut book, mut h) = (Book::new("Heights"), History::default());
    let line = path::Path::new(p(0.0, 0.0), &[Span::Line { to: p(1000.0, 0.0) }], Tol::RESOLUTION).unwrap();
    let sheet = |id: &str, anchor| Edit::AddSheet { id: sid(id), name: id.into(), kind: SheetKind::Paper, anchor };
    let on = |s: &str, id: &str| {
        let body = Body::Path(Path::new(line.clone(), 1.0));
        Edit::Add { sheet: sid(s), id: iid(id), pen: Pen::default(), layer: None, body }
    };
    let edits = vec![
        sheet("top", Anchor::View { view: "top".into(), frame: TOP }),
        sheet("front", Anchor::View { view: "front".into(), frame: FRONT }),
        sheet("page", Anchor::PAGE),
        Edit::StandView { sheet: sid("front"), side: Side::Front },
        on("top", "a"),
        on("front", "b"),
        on("page", "c"),
    ];
    commit(&mut book, &mut h, edits, st(1)).unwrap();
    (book, h)
}

fn lift(
    book: &mut Book,
    h: &mut History,
    sheet: &str,
    id: &str,
    high: impl Into<Option<f64>>,
) -> Result<(), EditError> {
    commit(book, h, vec![Edit::Lift { sheet: sid(sheet), id: iid(id), high: high.into() }], st(2)).map(|_| ())
}

fn lies(book: &Book, sheet: &str, id: &str) -> [Point3; 2] {
    let on = book.sheet(&sid(sheet)).unwrap();
    edges(book, on, on.item(&iid(id)).unwrap())[0]
}

fn along(y: f64, z: f64) -> [Point3; 2] {
    [Point3::new(0.0, y, z), Point3::new(1000.0, y, z)]
}

#[test]
fn a_line_lies_so_high_over_its_plan_in_the_model_and_is_found_there() {
    let (mut book, mut h) = drawings();
    assert_eq!(lies(&book, "top", "a"), along(0.0, 0.0));
    lift(&mut book, &mut h, "top", "a", 3000.0).unwrap();
    assert_eq!(lies(&book, "top", "a"), along(0.0, 3000.0));
    assert!(pieces(&book).iter().any(|piece| piece.ends == along(0.0, 3000.0)), "3D paints it there");
    assert!(reach(&book, true).contains(&along(0.0, 3000.0)), "and it is brought into sight there");
    // Seen level from the south: a pointer at 3000 is on it, one at 0 is not. On the plan it is where it was drawn.
    let eye =
        |z| Eye { through: Point3::new(400.0, 0.0, z), way: Vec3::new(0.0, -1.0, 0.0), away: None, mm_per_px: 10.0 };
    let lines: Vec<_> = drawn(&book, true).into_iter().filter(|d| d.item == iid("a")).collect();
    assert!(under(&book, &lines, &eye(0.0), 6.0).is_empty());
    let met = under(&book, &lines, &eye(3000.0), 6.0);
    assert_eq!((met[0].at, met[0].on), (Point3::new(400.0, 0.0, 3000.0), p(400.0, 0.0)));
}

/// Such a view follows the solids, so its own plane says nothing of what is drawn on it. What was drawn before there were heights stays
/// on the plane it was drawn on, and the view with it.
#[test]
fn on_a_view_of_every_project_it_is_measured_from_0() {
    let (mut book, mut h) = drawings();
    let goes = |book: &Book| standing(book, book.sheet(&sid("front")).unwrap());
    assert_eq!((lies(&book, "front", "b"), goes(&book)), (along(0.0, 0.0), Some(Side::Front)));
    lift(&mut book, &mut h, "front", "b", None).unwrap();
    assert_eq!((lies(&book, "front", "b"), goes(&book)), (along(-1500.0, 0.0), None), "drawn before");
    lift(&mut book, &mut h, "front", "b", 500.0).unwrap();
    assert_eq!(lies(&book, "front", "b"), along(-500.0, 0.0), "towards who looks at it");
    let front = book.sheet(&sid("front")).unwrap();
    let plane = plane_of(front, front.item(&iid("b")).unwrap());
    assert_eq!(
        plane,
        level(
            &Frame::Plane { origin: Point3::default(), u: Vec3::new(1.0, 0.0, 0.0), v: Vec3::new(0.0, 0.0, 1.0) },
            500.0
        )
    );
}

#[test]
fn a_file_without_heights_stays_as_it_was_and_one_with_them_reads_back() {
    let (mut book, mut h) = drawings();
    lift(&mut book, &mut h, "front", "b", None).unwrap();
    let old = book.to_json();
    assert!(!old.contains("\"high\""));
    assert_eq!(Book::from_json(&old).unwrap().to_json(), old);
    // On its drawing's own plane a line has no height to write.
    lift(&mut book, &mut h, "top", "a", 0.0).unwrap();
    assert!(!book.to_json().contains("\"high\""));
    lift(&mut book, &mut h, "top", "a", 3000.0).unwrap();
    lift(&mut book, &mut h, "front", "b", 0.0).unwrap();
    let told = book.to_json();
    assert_eq!(told.matches("\"high\"").count(), 2);
    assert_eq!(Book::from_json(&told).unwrap(), book);
    assert!(undo(&mut book, &mut h, st(3)) && undo(&mut book, &mut h, st(4)));
    assert!(!book.to_json().contains("\"high\""), "undone, it lies where it lay");
}

#[test]
fn what_lies_on_a_page_has_no_height_and_none_leaves_the_model() {
    let (mut book, mut h) = drawings();
    assert!(matches!(lift(&mut book, &mut h, "page", "c", 10.0), Err(EditError::Invalid(_))));
    for high in [f64::NAN, f64::INFINITY, 1e300] {
        assert!(matches!(lift(&mut book, &mut h, "top", "a", high), Err(EditError::Invalid(_))), "{high}");
    }
}
