//! The issued page (M14, 14.1): a sheet of paper laid out in mm from its top left, y down, with every line, arc
//! and circle kept exact, a dimension's number in the lettering, and what a page cannot carry named.

use ludwig_math::tol::Tol;
use ludwig_plane::curve::{Circle, Curve};
use ludwig_plane::letter;
use ludwig_plane::path::{self, Span};
use ludwig_sketchbook::edit::{Edit, History, Stamp, commit};
use ludwig_sketchbook::frame::Frame;
use ludwig_sketchbook::model::{
    Anchor, Body, Book, Dimension, DimensionKind, Edge, ItemId, Note, Number, Path, Pen, Place, Rect, SheetId,
    SheetKind,
};
use ludwig_sketchbook::page::{Ink, Page, Unpaged};
use ludwig_sketchbook::paint;
use ludwig_sketchbook::pen::Dash;
use ludwig_sketchbook::{Point2, Point3, Vec2};

const SHEET: &str = "s";

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

/// A book with one sheet on `anchor`, lying on `rect`, with `items` on it, each placed by its `Place`.
fn book(anchor: Anchor, rect: Option<Rect>, items: Vec<(&str, Pen, Body, Place)>) -> Book {
    let mut book = Book::new("Issued");
    let mut h = History::default();
    let sheet = SheetId(SHEET.into());
    let mut edits = vec![
        Edit::AddSheet { id: sheet.clone(), name: "Plan".into(), kind: SheetKind::Paper, anchor },
        Edit::StyleSheet { sheet: sheet.clone(), paper: None, veil: 0.0, edge: Edge::Cut, rect },
    ];
    for (id, pen, body, place) in items {
        let id = ItemId(id.into());
        edits.push(Edit::Add { sheet: sheet.clone(), id: id.clone(), pen, body });
        edits.push(Edit::Place { sheet: sheet.clone(), id, place });
    }
    commit(&mut book, &mut h, edits, Stamp { nonce: 1, at_ms: 1_797_000_000_000 }).unwrap();
    book
}

fn page(book: &Book) -> Result<Page, Unpaged> {
    Page::of(book.sheet(&SheetId(SHEET.into())).unwrap())
}

fn path(start: Point2, spans: &[Span]) -> Body {
    Body::Path(Path { path: path::Path::new(start, spans, Tol::RESOLUTION).unwrap(), scale: 0.25 })
}

fn circle(c: Point2, r: f64) -> Body {
    let circle = Circle::new(c, r, Tol::RESOLUTION).unwrap();
    Body::Path(Path { path: path::Path::from_circle(circle, Tol::RESOLUTION).unwrap(), scale: 0.25 })
}

fn rect(min: Point2, size: Vec2) -> Option<Rect> {
    Some(Rect { min, max: min + size })
}

const A4: Vec2 = Vec2 { x: 210.0, y: 297.0 };

fn stroke(ink: &Ink) -> Option<(&path::Path, f64, &[f64])> {
    match ink {
        Ink::Stroke { path, width, dash } => Some((path, *width, dash.as_slice())),
        _ => None,
    }
}

fn strokes(page: &Page) -> Vec<(&path::Path, f64, &[f64])> {
    page.marks.iter().filter_map(|m| stroke(&m.ink)).collect()
}

#[test]
fn on_an_a4_at_1_50_a_1000_mm_model_line_is_20_mm_on_the_page() {
    let (a, b) = (p(20.0, 250.0), p(40.0, 250.0));
    let anchor = Anchor::Page { scale: Some(50.0) };
    assert_eq!(anchor.measure(a, b), Some(1_000.0));
    let moved = Place::translate(Vec2::new(5.0, -10.0));
    let items = vec![
        ("line", Pen::default(), path(a, &[Span::Line { to: b }]), Place::IDENTITY),
        ("moved", Pen::default(), path(a, &[Span::Line { to: b }]), moved),
    ];
    let page = page(&book(anchor, rect(p(0.0, 0.0), A4), items)).unwrap();
    assert_eq!((page.size, page.scale, page.left_out.len()), (A4, Some(50.0), 0));
    let s = strokes(&page);
    assert_eq!(s.len(), 2);
    assert_eq!((s[0].0.start(), s[0].0.end()), (p(20.0, 47.0), p(40.0, 47.0)), "from the top left, y down");
    assert_eq!(s[0].0.curves()[0].length(), 20.0);
    assert_eq!((s[1].0.start(), s[1].0.end()), (p(25.0, 57.0), p(45.0, 57.0)), "placed, then laid out");
    let pen = paint::path(&Path { path: s[0].0.clone(), scale: 0.25 }, Pen::default(), Place::IDENTITY);
    let ludwig_sketchbook::paint::Geom::Path { width, .. } = pen.geom else { unreachable!() };
    assert_eq!((s[0].1, s[0].2, page.marks[0].colour), (width, &[][..], pen.colour), "the pen as the sheet shows it");
}

#[test]
fn an_arc_keeps_its_centre_and_radius_and_turns_the_other_way_and_a_circle_stays_one() {
    let c = p(100.0, 200.0);
    let quarter = path(p(130.0, 200.0), &[Span::Arc { center: c, to: p(100.0, 230.0), ccw: true }]);
    let items = vec![
        ("arc", Pen::default(), quarter, Place::IDENTITY),
        ("circle", Pen::default(), circle(p(50.0, 50.0), 10.0), Place::IDENTITY),
    ];
    let page = page(&book(Anchor::Page { scale: Some(50.0) }, rect(p(0.0, 0.0), A4), items)).unwrap();
    let s = strokes(&page);
    let Curve::Arc(arc) = s[0].0.curves()[0] else { panic!("an arc stays an arc") };
    assert_eq!(
        (arc.center(), arc.radius(), arc.start(), arc.end()),
        (p(100.0, 97.0), 30.0, p(130.0, 97.0), p(100.0, 67.0))
    );
    assert!(!arc.ccw(), "counter-clockwise on the sheet, so clockwise in y-down numbers: the same turn on paper");
    let mid = arc.at(0.5);
    let k = 30.0 * std::f64::consts::FRAC_1_SQRT_2;
    assert!(mid.distance(p(100.0 + k, 97.0 - k)) < 1e-12, "through the sheet arc's own middle, flipped: {mid:?}");
    let round = s[1].0.circle().expect("a circle stays a circle");
    assert_eq!((round.center(), round.radius()), (p(50.0, 247.0), 10.0));
}

#[test]
fn eight_and_a_half_km_out_as_at_home() {
    let items = |o: Vec2| {
        vec![
            (
                "line",
                Pen::default(),
                path(p(20.0, 250.0) + o, &[Span::Line { to: p(40.0, 250.0) + o }]),
                Place::IDENTITY,
            ),
            (
                "arc",
                Pen::default(),
                path(
                    p(130.0, 200.0) + o,
                    &[Span::Arc { center: p(100.0, 200.0) + o, to: p(100.0, 230.0) + o, ccw: true }],
                ),
                Place::IDENTITY,
            ),
            ("circle", Pen::default(), circle(p(50.0, 50.0) + o, 10.0), Place::IDENTITY),
        ]
    };
    let anchor = Anchor::Page { scale: Some(50.0) };
    let home = page(&book(anchor.clone(), rect(p(0.0, 0.0), A4), items(Vec2::ZERO))).unwrap();
    let far = Vec2::new(8_500_000.0, -8_500_000.0);
    let away = page(&book(anchor, rect(p(0.0, 0.0) + far, A4), items(far))).unwrap();
    assert_eq!(away, home);
}

#[test]
fn a_dimension_number_is_the_lettering_s_strokes_and_a_note_in_the_hand_is_left_out_and_named() {
    let d = Dimension {
        kind: DimensionKind::Linear(Vec2::new(1.0, 0.0)),
        at: Some(p(30.0, 140.0)),
        number: Number::Plain,
        ..Dimension::new(p(20.0, 150.0), p(60.0, 150.0), "?".into(), 3.5, 0.25)
    };
    let note = Note::sized("North".into(), p(20.0, 100.0), 5.0, None, None);
    let items = vec![
        ("d", Pen::default(), Body::Dimension(d), Place::IDENTITY),
        ("n", Pen::default(), Body::Note(note), Place::IDENTITY),
    ];
    let page = page(&book(Anchor::Page { scale: Some(50.0) }, rect(p(0.0, 0.0), A4), items)).unwrap();
    assert_eq!(page.left_out, vec![ItemId("n".into())]);
    let h = 0.7 * 3.5;
    let lettering = strokes(&page).into_iter().filter(|s| s.1 == letter::LINE * h / letter::HEIGHT).count();
    assert!(lettering >= 4, "2000 drawn as strokes: {lettering}");
}

#[test]
fn a_dashed_line_carries_its_pattern_in_mm() {
    let pen = Pen { dash: Dash::Dashed, ..Pen::default() };
    let items = vec![("line", pen, path(p(20.0, 250.0), &[Span::Line { to: p(120.0, 250.0) }]), Place::IDENTITY)];
    let page = page(&book(Anchor::Page { scale: None }, rect(p(0.0, 0.0), A4), items)).unwrap();
    let (_, width, dash) = strokes(&page)[0];
    assert_eq!(page.scale, None, "a page not to scale is still paper");
    assert_eq!(dash, &[6.0 * width, 4.0 * width][..]);
}

#[test]
fn only_paper_with_a_size_is_paged() {
    let view = Anchor::View { view: "plan".into(), frame: Frame::plan(Point3::new(0.0, 0.0, 0.0)) };
    assert_eq!(page(&book(view, rect(p(0.0, 0.0), A4), vec![])), Err(Unpaged::NotPaper));
    assert_eq!(page(&book(Anchor::PAGE, None, vec![])), Err(Unpaged::NoSize));
}
