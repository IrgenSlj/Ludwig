//! How large an exact drawing's pen is (G3): by the paper, not the zoom.

use ludwig_book::Point2;
use ludwig_book::edit::{Edit, History, Stamp, commit};
use ludwig_book::frame::Frame;
use ludwig_book::model::{Anchor, Body, Book, ItemId, Path, Pen, Sheet, SheetId, SheetKind, View};
use ludwig_book::nib::{made_for, nib, start};
use ludwig_book::scale::near;
use ludwig_book::view::CSS_PX_PER_MM;
use ludwig_math::tol::Tol;
use ludwig_plane::path::{self, Span};

/// Paper mm to a px at true size.
const PAPER: f64 = 1.0 / CSS_PX_PER_MM;

fn sid(id: &str) -> SheetId {
    SheetId(id.into())
}

fn add(sheet: &str, id: &str, body: Body) -> Edit {
    Edit::Add { sheet: sid(sheet), id: ItemId(id.into()), pen: Pen::default(), layer: None, body }
}

fn line(scale: f64) -> Body {
    let to = Point2::new(100.0, 0.0);
    let path = path::Path::new(Point2::default(), &[Span::Line { to }], Tol::RESOLUTION).unwrap();
    Body::Path(Path::new(path, scale))
}

/// A page and an empty figure, and what else is done to them.
fn book(more: Vec<Edit>) -> Book {
    let mut book = Book::new("test");
    let figure = Anchor::View { view: "plan".into(), frame: Frame::plan(Default::default()) };
    let page = Anchor::PAGE;
    let mut edits = vec![
        Edit::AddSheet { id: sid("page"), name: "page".into(), kind: SheetKind::Paper, anchor: page },
        Edit::AddSheet { id: sid("figure"), name: "figure".into(), kind: SheetKind::Paper, anchor: figure },
    ];
    edits.extend(more);
    commit(&mut book, &mut History::default(), edits, Stamp { nonce: 1, at_ms: 1 }).unwrap();
    book
}

fn sheet<'a>(book: &'a Book, id: &str) -> &'a Sheet {
    book.sheet(&sid(id)).unwrap()
}

#[test]
fn on_a_page_a_pen_is_as_wide_as_on_paper_at_any_zoom() {
    let book = book(vec![]);
    for zoom in [0.01, PAPER, 3.0] {
        assert_eq!(nib(&book, sheet(&book, "page"), zoom), PAPER);
    }
}

#[test]
fn an_empty_figure_takes_the_standard_scale_nearest_the_zoom() {
    let book = book(vec![]);
    for (n, stop) in [(43.0, 50.0), (50.0, 50.0), (90.0, 100.0), (0.21, 0.2), (1e6, 5000.0)] {
        let got = made_for(nib(&book, sheet(&book, "figure"), PAPER * n));
        assert_eq!(got, stop, "seen at 1:{n}");
    }
}

#[test]
fn a_figure_a_view_shows_is_drawn_for_that_scale() {
    let book = book(vec![add("page", "view", Body::View(View::whole(sid("figure"), 75.0)))]);
    assert_eq!(made_for(nib(&book, sheet(&book, "figure"), 0.3)), 75.0);
}

#[test]
fn what_a_figure_has_already_goes_before_its_view_and_the_zoom() {
    let view = add("page", "view", Body::View(View::whole(sid("figure"), 100.0)));
    let book = book(vec![view, add("figure", "old", line(3.7))]);
    assert_eq!(nib(&book, sheet(&book, "figure"), 0.3), 3.7);
}

#[test]
fn a_start_value_is_round_and_as_long_on_paper_at_every_scale() {
    for (n, mm) in [(1.0, 5.0), (20.0, 100.0), (50.0, 250.0), (100.0, 500.0), (0.5, 2.5), (43.0, 250.0)] {
        assert_eq!(start(5.0, PAPER * n), mm, "1:{n}");
    }
}

#[test]
fn the_nearest_scale_is_by_ratio() {
    assert_eq!([1.4, 1.5, 7.0, 7.2, 1e9].map(near), [1.0, 2.0, 5.0, 10.0, 5000.0]);
    assert_eq!([0.0, -1.0, f64::NAN, f64::INFINITY].map(near), [50.0; 4]);
}
