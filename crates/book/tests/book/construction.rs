//! Construction lines (F1): without end, there to snap to and to measure from, and on no page, view or print.

use ludwig_book::Point2;
use ludwig_book::cache::Derived;
use ludwig_book::dxf::{dxf, read::read};
use ludwig_book::edit::{Edit, EditError, History, Stamp, commit, undo};
use ludwig_book::hit::{Take, Window};
use ludwig_book::json;
use ludwig_book::model::{
    Anchor, Body, Book, Construction, Dimension, DimensionKind, ItemId, Number, Path, Pen, Place, Rect, SheetId,
    SheetKind, View,
};
use ludwig_book::page::Page;
use ludwig_book::paint::Geom;
use ludwig_book::refs::{CurveRef, Curves};
use ludwig_math::tol::{EXTENT, Tol};
use ludwig_plane::path::{self, Span};
use ludwig_plane::snap::On;

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn sid(id: &str) -> SheetId {
    SheetId(id.into())
}

fn iid(id: &str) -> ItemId {
    ItemId(id.into())
}

fn change(book: &mut Book, h: &mut History, edits: Vec<Edit>) -> Result<(), EditError> {
    commit(book, h, edits, Stamp { nonce: 1, at_ms: 1_797_000_000_000 }).map(|_| ())
}

fn add(sheet: &str, id: &str, body: Body) -> Edit {
    Edit::Add { sheet: sid(sheet), id: iid(id), pen: Pen::default(), layer: None, body }
}

fn line(a: Point2, b: Point2) -> Body {
    Body::Path(Path::new(path::Path::new(a, &[Span::Line { to: b }], Tol::RESOLUTION).unwrap(), 1.0))
}

fn endless(a: Point2, b: Point2, both: bool) -> Body {
    Body::Construction(Construction::through(a, b, both).unwrap())
}

/// A plan with a wall along x at y 100, a construction line up through (300, 0), and a ray from (0, 500) at 45 degrees.
fn plan() -> (Book, History) {
    let (mut book, mut h) = (Book::new("test"), History::default());
    let anchor =
        Anchor::View { view: "plan".into(), frame: ludwig_book::frame::Frame::plan(ludwig_book::Point3::default()) };
    change(
        &mut book,
        &mut h,
        vec![
            Edit::AddSheet { id: sid("plan"), name: "Ground".into(), kind: SheetKind::Paper, anchor },
            add("plan", "wall", line(p(0.0, 100.0), p(1000.0, 100.0))),
            add("plan", "axis", endless(p(300.0, 0.0), p(300.0, 7.0), true)),
            add("plan", "ray", endless(p(0.0, 500.0), p(1.0, 501.0), false)),
        ],
    )
    .unwrap();
    (book, h)
}

fn key(item: &str, span: usize) -> CurveRef {
    CurveRef { item: iid(item), span }
}

#[test]
fn it_reaches_the_edge_of_model_space_and_crosses_what_is_drawn_exactly() {
    let (book, _) = plan();
    let curves = Curves::of(book.sheet(&sid("plan")).unwrap(), Tol::RESOLUTION);
    assert_eq!(curves.len(), 4, "a wall, two halves of a line and a ray");
    let cross = On::Intersection { a: key("wall", 0), b: key("axis", 1), t1: 0.3, t2: 0.0 };
    let at = curves.locate(&cross, Tol::RESOLUTION).expect("it crosses the wall");
    assert!(at.distance(p(300.0, 100.0)) <= 1e-6, "{at:?}");
    // Its point is an end; as far as it goes, it goes to the edge.
    assert_eq!(curves.locate(&On::End { curve: key("axis", 1), t: 0.0 }, Tol::RESOLUTION), Some(p(300.0, 0.0)));
    assert_eq!(curves.locate(&On::End { curve: key("axis", 1), t: 1.0 }, Tol::RESOLUTION), Some(p(300.0, EXTENT)));
    let far = curves.locate(&On::End { curve: key("ray", 0), t: 1.0 }, Tol::RESOLUTION).unwrap();
    assert!((far.x - (EXTENT - 500.0)).abs() <= 1e-6 && far.y == EXTENT, "{far:?}");
}

#[test]
fn the_record_goes_out_and_comes_back_and_a_bad_one_is_refused() {
    let (book, mut h) = plan();
    let mut again: Book = json::from_str(&json::to_string(&book)).unwrap();
    assert_eq!(again, book);
    let text = json::to_string(&book);
    assert!(text.contains(r#""kind":"construction","at":[300.0,0.0],"along":[0.0,1.0],"both":true"#), "{text}");
    assert_eq!(Construction::through(p(1.0, 1.0), p(1.0, 1.0), true), None);
    for (at, along) in [(p(0.0, 0.0), p(2.0, 0.0)), (p(EXTENT, 0.0), p(1.0, 0.0)), (p(f64::NAN, 0.0), p(1.0, 0.0))] {
        let body = Body::Construction(Construction { at, along: along.to_vec(), both: true });
        assert!(change(&mut again, &mut h, vec![add("plan", "bad", body)]).is_err(), "{at:?} {along:?}");
    }
}

#[test]
fn it_is_hit_anywhere_along_it_and_has_no_box_to_zoom_to() {
    let (book, _) = plan();
    let plan = book.sheet(&sid("plan")).unwrap();
    let of = |id: &str| Derived::of(&book, plan.item(&iid(id)).unwrap());
    let (axis, ray) = (of("axis"), of("ray"));
    assert!(axis.shape.touches(p(300.5, -4_000_000.0), 1.0) && !axis.shape.touches(p(302.0, 0.0), 1.0));
    assert!(ray.shape.touches(p(100.0, 600.0), 1.0) && !ray.shape.touches(p(-100.0, 400.0), 1.0), "from its point on");
    assert!(axis.extent().is_none() && axis.bounds.is_some() && of("wall").extent().is_some());
    assert!(matches!(axis.parts[..], [ref part] if matches!(part.geom, Geom::Endless { both: true, .. })));
    let taken = |from, to| Window { from, to }.items(&book, plan).len();
    assert_eq!(taken(p(400.0, 0.0), p(200.0, 50.0)), 1, "touched by a window");
    assert_eq!(Window { from: p(200.0, 0.0), to: p(400.0, 50.0) }.take(), Take::Inside);
    assert_eq!(taken(p(200.0, 0.0), p(400.0, 50.0)), 0, "never inside one");
}

#[test]
fn no_page_or_view_shows_it() {
    let (mut book, mut h) = plan();
    let rect = Rect { min: p(0.0, 0.0), max: p(210.0, 297.0) };
    let view = Body::View(View::whole(sid("plan"), 100.0));
    change(
        &mut book,
        &mut h,
        vec![
            Edit::AddSheet { id: sid("page"), name: "A1".into(), kind: SheetKind::Paper, anchor: Anchor::PAGE },
            Edit::StyleSheet {
                sheet: sid("page"),
                paper: Some(ludwig_book::paper::Stock::ALL[0]),
                veil: 0.0,
                edge: ludwig_book::model::Edge::Cut,
                rect: Some(rect),
            },
            add("page", "view", view),
            add("page", "own", endless(p(50.0, 50.0), p(60.0, 50.0), true)),
        ],
    )
    .unwrap();
    let page = book.sheet(&sid("page")).unwrap();
    let made = Page::of(&book, page).unwrap();
    assert_eq!((made.marks.len(), made.left_out.len()), (1, 0), "the wall, and nothing said to be missing");
    let shown = Derived::of(&book, page.item(&iid("view")).unwrap());
    assert!(!shown.endless() && shown.bounds.unwrap().max.x < 20.0);
}

#[test]
fn a_dimension_follows_it_through_a_move_and_lets_go_when_it_is_deleted() {
    let (mut book, mut h) = plan();
    let on = |curve| Some(On::Nearest { curve, t: 0.0 });
    let dim = Body::Dimension(Dimension {
        kind: DimensionKind::Aligned,
        a: p(0.0, 100.0),
        b: p(300.0, 0.0),
        c: None,
        at: None,
        on: Box::new([None, on(key("axis", 1)), None]),
        through: None,
        unresolved: false,
        text: String::new(),
        number: Number::Plain,
        em: 2.5,
        scale: 1.0,
    });
    change(&mut book, &mut h, vec![add("plan", "dim", dim)]).unwrap();
    let place = Place::translate(p(50.0, 0.0).to_vec());
    change(&mut book, &mut h, vec![Edit::Place { sheet: sid("plan"), id: iid("axis"), place }]).unwrap();
    let read = |book: &Book| match &book.sheet(&sid("plan")).unwrap().item(&iid("dim")).unwrap().body {
        Body::Dimension(d) => (d.b, d.unresolved),
        _ => panic!("a dimension"),
    };
    assert_eq!(read(&book), (p(350.0, 0.0), false));
    change(&mut book, &mut h, vec![Edit::Delete { sheet: sid("plan"), id: iid("axis") }]).unwrap();
    assert_eq!(read(&book), (p(350.0, 0.0), true));
    assert!(undo(&mut book, &mut h, Stamp { nonce: 2, at_ms: 1_797_000_000_001 }));
    assert_eq!(read(&book), (p(350.0, 0.0), false));
}

#[test]
fn it_goes_out_to_dxf_on_a_layer_that_does_not_print_and_comes_back() {
    let (book, _) = plan();
    let file = dxf(&book, book.sheet(&sid("plan")).unwrap()).unwrap();
    assert!(file.lost.is_empty(), "{:?}", file.lost);
    let text = String::from_utf8(file.bytes.clone()).unwrap();
    assert!(text.contains("XLINE") && text.contains("AcDbRay"));
    let back = read(&text, None).unwrap();
    let mut lines: Vec<Construction> = Vec::new();
    for item in &back.items {
        if let Body::Construction(c) = &item.body {
            lines.push(*c);
        }
    }
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0], Construction { at: p(300.0, 0.0), along: p(0.0, 1.0).to_vec(), both: true });
    assert!(!lines[1].both && lines[1].at == p(0.0, 500.0) && (lines[1].along.x - lines[1].along.y).abs() < 1e-12);
}
