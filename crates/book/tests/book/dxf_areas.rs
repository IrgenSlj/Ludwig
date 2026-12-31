//! Solid areas in a DXF file (V114c): each as large as the sheet has it, its holes cut out and its arcs exact, in the model with the
//! lines round it, and what the format cannot say of it named.

use crate::common::p;
use crate::copies::{change, copy, figure, near};
use crate::dxf::{all, records, whole};
use crate::views::{iid, place, sheet, sid};
use ludwig_book::dxf::dxf;
use ludwig_book::dxf::read::{Drawing, read};
use ludwig_book::edit::Edit;
use ludwig_book::hatch::{self, Pattern};
use ludwig_book::model::{Body, Book, Edge, Fill, Hatch, Place, Rect, Span, View};
use ludwig_book::pen::{Colour, Opacity, Outline, Pen};
use ludwig_book::{Point2, Vec2};

const RED: Option<Colour> = Some(Colour(0xff_0000));

fn solid(boundary: Vec<Point2>, holes: Vec<Vec<Point2>>, spans: Vec<Vec<Span>>) -> Hatch {
    Hatch { fill: Fill::Pattern(Pattern::Solid), boundary, holes, spans, scale: 10.0 }
}

fn square(x: f64, side: f64) -> Vec<Point2> {
    vec![p(x, 0.0), p(x + side, 0.0), p(x + side, side), p(x, side)]
}

fn add(on: &str, id: &str, pen: Pen, hatch: Hatch) -> Edit {
    Edit::Add { sheet: sid(on), id: iid(id), pen, layer: None, body: Body::Hatch(hatch) }
}

/// A square with a round hole, half a disc, and a disc of a quarter and three quarters that run clockwise.
fn areas() -> [(&'static str, Hatch); 3] {
    let line = || vec![Span::Line; 4];
    let about = |c: Point2, ccw| Span::Arc { center: c, ccw };
    [
        (
            "holed",
            solid(
                square(0.0, 1000.0),
                vec![vec![p(700.0, 500.0), p(300.0, 500.0)]],
                vec![line(), vec![about(p(500.0, 500.0), true); 2]],
            ),
        ),
        (
            "half",
            solid(vec![p(2000.0, 0.0), p(3000.0, 0.0)], vec![], vec![vec![Span::Line, about(p(2500.0, 0.0), true)]]),
        ),
        ("disc", solid(vec![p(100.0, 0.0), p(0.0, 100.0)], vec![], vec![vec![about(Point2::ORIGIN, false); 2]])),
    ]
}

fn book() -> Book {
    let mut book = Book::new("Areas");
    let red = Pen { colour: RED, ..Pen::default() };
    let rect = Some(Rect { min: p(0.0, 0.0), max: p(420.0, 297.0) });
    let mut edits = vec![sheet(
        "plan",
        ludwig_book::placed::block_anchor(&sid("plan"), ludwig_book::frame::Frame::plan(Default::default())),
    )];
    edits.extend(areas().map(|(id, hatch)| add("plan", id, red, hatch)));
    edits.extend([
        place("plan", "disc", Place { a: 0.0, b: 2.0, t: Vec2::new(5000.0, 300.0) }),
        sheet("block", figure("block")),
        add("block", "half", red, areas()[1].1.clone()),
        crate::views::add("plan", "copy", Body::View(View { mirrored: true, scale: 0.5, ..copy("block") })),
        sheet("page", ludwig_book::model::Anchor::PAGE),
        Edit::StyleSheet { sheet: sid("page"), paper: None, veil: 0.0, edge: Edge::default(), rect },
        crate::views::add("page", "view", Body::View(View::whole(sid("plan"), 50.0))),
    ]);
    change(&mut book, edits);
    book
}

fn written(book: &Book, on: &str) -> (String, Vec<&'static str>) {
    let out = dxf(book, book.sheet(&sid(on)).unwrap()).unwrap();
    (out.bytes.iter().map(|b| char::from(*b)).collect(), out.lost.iter().map(|(_, what)| *what).collect())
}

fn hatches(d: &Drawing) -> Vec<&Hatch> {
    d.items.iter().filter_map(|i| if let Body::Hatch(h) = &i.body { Some(h) } else { None }).collect()
}

#[test]
fn a_solid_area_is_as_large_in_the_file_with_its_holes_and_arcs() {
    let pi = std::f64::consts::PI;
    let want = [1e6 - pi * 4e4, pi * 125_000.0, pi * 4e4, pi * 125_000.0 * 4.0];
    // Behind a page they lie in the model at true size too, not on the paper.
    for on in ["plan", "page"] {
        let (text, lost) = written(&book(), on);
        whole(&text);
        assert_eq!(lost, [] as [&str; 0]);
        let back = read(&text, None).unwrap();
        let got: Vec<f64> = hatches(&back).iter().map(|h| hatch::area(h)).collect();
        assert_eq!(got.len(), want.len(), "{on}");
        assert!(got.iter().zip(want).all(|(a, b)| (a / b - 1.0).abs() < 1e-9), "{got:?} is not {want:?}");
        assert!(back.items.iter().all(|i| i.colour == RED));
        let disc = &hatches(&back)[2].boundary;
        near(disc, &[p(5000.0, 500.0), p(4800.0, 300.0)]);
        let half = &hatches(&back)[3].boundary;
        near(half, &[p(-4000.0, 0.0), p(-6000.0, 0.0)]);
    }
}

#[test]
fn what_the_format_cannot_say_of_an_area_is_named() {
    let mut book = book();
    let pale = Pen { colour: RED, opacity: Opacity::new(0.4).unwrap(), ..Pen::default() };
    let edged = Pen { colour: RED, outline: Outline::Ink(None), ..Pen::default() };
    change(
        &mut book,
        vec![
            add("plan", "pale", pale, solid(square(9000.0, 10.0), vec![], vec![])),
            add("plan", "edged", edged, solid(square(9500.0, 10.0), vec![], vec![])),
        ],
    );
    let (text, lost) = written(&book, "plan");
    assert_eq!(lost, ["how much shows through an area, kept as a paler colour", "a hatch's dots or outline"]);
    let colours: Vec<String> =
        records(&text).iter().filter(|r| r.0 == "HATCH").map(|r| all(r, 62)[0].to_owned()).collect();
    // Red with six tenths white in it is #ff9999, nearest to number 21, #ff9f7f.
    assert_eq!(colours, ["1", "1", "1", "1", "21", "1"]);
    let (_, lost) = written(&book, "page");
    assert_eq!(lost, ["how much shows through an area, kept as a paler colour", "a hatch's dots or outline"], "once");
}

/// A hatch without a colour is its outline alone: on the page, under the pointer and in the file, arcs kept (2.5, V281).
#[test]
fn a_hatch_without_a_fill_is_written_as_its_lines() {
    use ludwig_book::cache::Derived;
    use ludwig_book::hit::Shape;
    use ludwig_book::paint::Geom;

    let mut book = book();
    let [(_, holed), ..] = areas();
    let bare = Pen { outline: Outline::Alone(RED), ..Pen::default() };
    change(&mut book, vec![add("plan", "bare", bare, holed)]);
    let item = book.sheet(&sid("plan")).unwrap().item(&iid("bare")).unwrap().clone();
    let drawn = Derived::of(&book, &item);
    assert!(drawn.parts.iter().all(|p| !matches!(p.geom, Geom::Rings(_))), "nothing covers what lies under it");
    assert_eq!(drawn.parts.len(), 2, "its line and that of the hole");
    let shape = Shape::of(&book, &item);
    assert!(!shape.touches(p(100.0, 500.0), 5.0), "inside it one picks what shows");
    assert!(shape.touches(p(2.0, 500.0), 5.0) && shape.touches(p(302.0, 500.0), 5.0));

    let count = |text: &str, kind: &str| records(text).iter().filter(|r| r.0 == kind).count();
    let (text, lost) = written(&book, "plan");
    assert_eq!((count(&text, "HATCH"), count(&text, "LWPOLYLINE")), (4, 2), "the four others are areas");
    assert_eq!(lost, [] as [&str; 0]);
    let round: Vec<_> = records(&text).into_iter().filter(|r| r.0 == "LWPOLYLINE").collect();
    assert!(round.iter().all(|r| all(r, 62) == ["1"] && all(r, 70) == ["1"]), "red and closed");
    assert_eq!(all(&round[1], 42).len(), 2, "the hole's arcs stay arcs");
    assert_eq!(written(&book, "page").1, [] as [&str; 0]);
}
