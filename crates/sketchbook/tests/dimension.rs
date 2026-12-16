//! Dimensions (G4, M12): one body for the pad's and Ludwig's; a measured number kept as text and measured again by
//! the writer, in the same undo step, when its place or its sheet's scale changes; a typed one kept as typed; an
//! earlier book's reads unchanged.

use ludwig_sketchbook::edit::{Edit, History, Stamp, commit, undo};
use ludwig_sketchbook::model::{
    Anchor, Body, Book, Dimension, DimensionKind, ItemId, Number, Pen, Place, SheetId, SheetKind,
};
use ludwig_sketchbook::{Point2, Vec2};

fn st(nonce: u32) -> Stamp {
    Stamp { nonce, at_ms: 1_797_000_000_000 + nonce as u64 }
}

const SHEET: &str = "s";

/// A page at 1:100 in paper mm, with a dimension 30 mm long on it.
fn page(number: Number) -> (Book, History) {
    let mut book = Book::new("Flat");
    let mut h = History::default();
    let sheet = SheetId(SHEET.into());
    let add_sheet = Edit::AddSheet {
        id: sheet.clone(),
        name: "Plan".into(),
        kind: SheetKind::Paper,
        anchor: Anchor::Page { scale: Some(100.0) },
    };
    let d = Dimension {
        kind: DimensionKind::Linear(Vec2::new(1.0, 0.0)),
        at: Some(Point2::new(15.0, -10.0)),
        number,
        ..Dimension::new(Point2::new(0.0, 0.0), Point2::new(30.0, 40.0), "?".into(), 3.5, 0.25)
    };
    let add = Edit::Add { sheet, id: ItemId("d".into()), pen: Pen::default(), body: Body::Dimension(d) };
    commit(&mut book, &mut h, vec![add_sheet, add], st(1)).unwrap();
    (book, h)
}

fn number(book: &Book) -> String {
    let sheet = book.sheet(&SheetId(SHEET.into())).unwrap();
    let Some(Body::Dimension(d)) = sheet.live().map(|i| &i.body).next() else { panic!("no dimension") };
    d.text.clone()
}

fn rescale(book: &mut Book, h: &mut History, n: f64, nonce: u32) {
    commit(book, h, vec![Edit::ScaleSheet { sheet: SheetId(SHEET.into()), scale: Some(n) }], st(nonce)).unwrap();
}

#[test]
fn the_writer_measures_a_measured_number_when_it_is_laid_and_when_its_sheet_is_rescaled() {
    let (mut book, mut h) = page(Number::Plain);
    assert_eq!(number(&book), "3000", "30 mm along it at 1:100, whole millimetres, no unit");
    rescale(&mut book, &mut h, 50.0, 2);
    assert_eq!(number(&book), "1500");
    assert!(undo(&mut book, &mut h, st(3)));
    assert_eq!(number(&book), "3000", "the scale and the number are one step");
    commit(&mut book, &mut h, vec![Edit::ScaleSheet { sheet: SheetId(SHEET.into()), scale: None }], st(4)).unwrap();
    assert_eq!(number(&book), "", "nothing to scale, nothing measured");
}

#[test]
fn a_measured_number_follows_its_place_and_a_typed_one_stays() {
    let (mut book, mut h) = page(Number::Readout);
    assert_eq!(number(&book), "3\u{2009}000 mm", "read the way the pad reads a length");
    // Turned a quarter and doubled: the horizontal measure turns with it, so it reads twice as long.
    let place = Place { a: 0.0, b: 2.0, t: Vec2::new(5.0, 5.0) };
    let moved = Edit::Place { sheet: SheetId(SHEET.into()), id: ItemId("d".into()), place };
    commit(&mut book, &mut h, vec![moved], st(2)).unwrap();
    assert_eq!(number(&book), "6\u{2009}000 mm");

    let typed =
        Edit::Retext { sheet: SheetId(SHEET.into()), id: ItemId("d".into()), text: "6 m".into(), extent: Vec2::ZERO };
    commit(&mut book, &mut h, vec![typed], st(3)).unwrap();
    rescale(&mut book, &mut h, 20.0, 4);
    assert_eq!(number(&book), "6 m", "typed over, it is kept as typed");
}

#[test]
fn a_dimension_keeps_its_kind_placement_and_number_through_the_file_and_an_earlier_book_reads_as_typed() {
    let (book, _) = page(Number::Plain);
    let again = Book::from_json(&book.to_json()).unwrap();
    assert_eq!(again, book);

    let earlier = r#"{"kind":"dimension","a":[0,0],"b":[3,4],"text":"5.00","em":2,"scale":0.5}"#;
    let body: Body = ludwig_sketchbook::json::from_str(earlier).unwrap();
    let plain = Dimension::new(Point2::new(0.0, 0.0), Point2::new(3.0, 4.0), "5.00".into(), 2.0, 0.5);
    assert_eq!(body, Body::Dimension(plain));
}
