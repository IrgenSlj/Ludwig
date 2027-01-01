//! A rubber's stroke (7.1): kept as a stroke, it takes away the paint of the sticks below it on its layer, on the screen and in a print.

use crate::common::p;
use ludwig_book::cache::Derived;
use ludwig_book::cut::{self, Left};
use ludwig_book::dry::{Dry, Tool};
use ludwig_book::edit::{Edit, History, Stamp, commit};
use ludwig_book::hit::Bounds;
use ludwig_book::layer::LayerDef;
use ludwig_book::model::{Anchor, Body, Book, Edge, Item, ItemId, LayerId, Line, Pressure, Rect, Sample, SheetId};
use ludwig_book::model::{Guide, SheetKind, Stroke};
use ludwig_book::page::{Ink, Page};
use ludwig_book::paint::Geom;
use ludwig_book::pen::{Medium, Pen, Size};
use ludwig_paint::stick::Kind;

const TRUE: f64 = 1.0 / 4.5;

fn pen(medium: Medium) -> Pen {
    Pen { medium, ..Pen::default() }
}

fn rubber() -> Pen {
    Pen { rubs: true, size: Size::BOLD, ..pen(Medium::Chalk) }
}

fn stroke(y: f64, scale: f64) -> Body {
    let at = |i: u32| Sample {
        at: p(10.0 + f64::from(i), y),
        pressure: 0.7,
        tilt_deg: 0.0,
        t_ms: f64::from(i) * 9.0,
        toward_deg: 0.0,
    };
    Body::Stroke(Stroke {
        pressure: Pressure::Device,
        scale,
        samples: (0..=50).map(at).collect(),
        guide: Guide::Hand,
        turns: Vec::new(),
        edge_ink: None,
        stabilization: None,
        began: None,
        kept: Vec::new(),
    })
}

fn sid() -> SheetId {
    SheetId("s".into())
}

/// A sheet with these on it from the bottom up, each with its layer.
fn book(marks: &[(Pen, f64, f64, Option<&str>)]) -> Book {
    let mut book = Book::new("Rubbed");
    let rect = Some(Rect { min: p(0.0, 0.0), max: p(100.0, 100.0) });
    let named = |id: &str| Edit::AddLayer { id: LayerId(id.into()), def: LayerDef::new(id.into()) };
    let mut edits = vec![
        named("a"),
        named("b"),
        Edit::AddSheet { id: sid(), name: "Sketch".into(), kind: SheetKind::Paper, anchor: Anchor::PAGE },
        Edit::StyleSheet { sheet: sid(), paper: None, veil: 0.0, edge: Edge::Cut, rect },
    ];
    for (i, &(pen, y, scale, layer)) in marks.iter().enumerate() {
        let (id, layer) = (ItemId(format!("i{i}")), layer.map(|l| LayerId(l.into())));
        edits.push(Edit::Add { sheet: sid(), id, pen, layer, body: stroke(y, scale) });
    }
    commit(&mut book, &mut History::default(), edits, Stamp { nonce: 1, at_ms: 1_797_000_000_000 }).unwrap();
    book
}

/// How much each picture of the page covers, from the bottom up; what is no picture is 0.
fn covers(book: &Book) -> Vec<u64> {
    let page = Page::of(book, book.sheet(&sid()).unwrap()).unwrap();
    let covers = |m: &ludwig_book::page::Mark| match &m.ink {
        Ink::Picture(p) => p.cells.chunks(4).map(|c| u64::from(c[3])).sum(),
        _ => 0,
    };
    page.marks.iter().map(covers).collect()
}

#[test]
fn it_rubs_all_the_paint_below_it_under_ink_too_and_nothing_above() {
    let chalk = |scale| (pen(Medium::Chalk), 20.0, scale, None);
    let (ink, rubs) = ((pen(Medium::Marker), 40.0, TRUE, None), (rubber(), 20.0, TRUE, None));
    let below = [chalk(TRUE), ink, chalk(TRUE / 2.0)];
    let was = covers(&book(&below));
    let now = covers(&book(&[&below[..], &[rubs]].concat()));
    assert_eq!((was.len(), now.len(), now[1]), (3, 3, 0), "the rubber leaves no mark of its own");
    for i in [0, 2] {
        assert!(now[i] > 0 && now[i] * 3 < was[i], "{was:?} {now:?}");
    }
    assert_eq!(covers(&book(&[&[rubs], &below[..]].concat())), was, "what is drawn later is whole");
    assert_eq!(covers(&book(&[rubs])), []);
}

#[test]
fn it_reaches_its_own_layer_alone() {
    let on = |layer| (pen(Medium::Pastel), 20.0, TRUE, Some(layer));
    let was = covers(&book(&[on("a"), on("b")]));
    let now = covers(&book(&[on("a"), on("b"), (rubber(), 20.0, TRUE, Some("a"))]));
    assert_eq!(was.len(), 2, "two layers do not mix");
    assert!(now[0] * 3 < was[0] && now[1] == was[1], "{was:?} {now:?}");
}

fn item(book: &Book, i: usize) -> Item {
    book.sheet(&sid()).unwrap().live().nth(i).unwrap().clone()
}

#[test]
fn it_is_saved_and_no_pen_makes_paint_of_it() {
    let mut book = book(&[(pen(Medium::Chalk), 20.0, TRUE, None), (rubber(), 20.0, TRUE, None)]);
    let saved = book.to_json();
    assert_eq!(saved.matches("\"rubs\":true").count(), 1);
    assert_eq!(Book::from_json(&saved).unwrap(), book);
    let red = |i: usize| Edit::Restyle { sheet: sid(), id: ItemId(format!("i{i}")), pen: pen(Medium::Charcoal) };
    let stamp = Stamp { nonce: 2, at_ms: 1_797_000_000_001 };
    commit(&mut book, &mut History::default(), vec![red(0), red(1)], stamp).unwrap();
    assert_eq!([item(&book, 0).rubs, item(&book, 1).rubs], [false, true]);
    let kind = |i| match &Derived::of(&book, &item(&book, i)).parts[..] {
        [ludwig_book::paint::Part { geom: Geom::Dry(Dry { tool: Tool::Stick(kind), .. }), .. }] => *kind,
        parts => panic!("{parts:?}"),
    };
    assert_eq!([kind(0), kind(1)], [Kind::Charcoal, Kind::Rubber]);
    let line = Body::Line(Line { vertices: vec![p(0.0, 0.0), p(9.0, 0.0)], closed: false, scale: TRUE });
    assert!(!line.keeps(rubber()).rubs, "only a hand rubs");
}

/// Two items would lie on top, over what rubbed them: so what a cut leaves of a stick's stroke is one, in its stretches.
#[test]
fn a_cut_leaves_one_stroke_of_a_stick() {
    let book = book(&[(pen(Medium::Chalk), 20.0, TRUE, None), (rubber(), 20.0, TRUE, None)]);
    for i in [0, 1] {
        let window = cut::Rect(Bounds { min: p(30.0, 0.0), max: p(40.0, 50.0) });
        let Left::Pieces(left) = cut::cut(&item(&book, i), &window, 0.1) else { panic!("it is cut") };
        let [Body::Stroke(s)] = &left[..] else { panic!("{left:?}") };
        assert_eq!((s.kept.len(), s.samples.len()), (2, 51));
    }
}
