//! Washes in a book (7.4): what is stored is the way of the brush and when it came down, and a page has the same water as the screen.

use crate::common::p;
use ludwig_book::cache::Derived;
use ludwig_book::cut::{self, Left};
use ludwig_book::dry::{Dry, Tool};
use ludwig_book::edit::{Edit, History, Stamp, commit};
use ludwig_book::model::{Anchor, Body, Book, Edge, Guide, ItemId, Pressure, Rect, Sample, SheetId, SheetKind, Stroke};
use ludwig_book::page::{Ink, Page, Picture};
use ludwig_book::paint::{Geom, Part, Rgba};
use ludwig_book::paper::Stock;
use ludwig_book::pen::{Medium, Pen};
use ludwig_book::{Point2, Vec2};
use ludwig_paint::surface::SIDE;
use ludwig_paint::wash::Washes;

/// Sheet units to a px at true size, near enough: 4.5 px to the mm.
const TRUE: f64 = 1.0 / 4.5;
const BEGAN: f64 = 1_798_800_000_000.0;

/// A stroke from x = 20 to 60 mm at this height, in half a second, so many ms after the first.
fn stroke(y: f64, after: f64) -> Body {
    let sample = |i: u32| {
        let t = f64::from(i) / 20.0;
        Sample {
            at: Point2::new(20.0 + 40.0 * t, y),
            pressure: 0.3 + 0.4 * t,
            tilt_deg: 0.0,
            t_ms: 500.0 * t,
            toward_deg: 0.0,
        }
    };
    Body::Stroke(Stroke {
        pressure: Pressure::Device,
        scale: TRUE,
        samples: (0..=20).map(sample).collect(),
        guide: Guide::Hand,
        turns: Vec::new(),
        edge_ink: None,
        stabilization: None,
        began: Some(BEGAN + after),
        kept: Vec::new(),
    })
}

fn book(all: &[(Medium, Body)]) -> Book {
    let (mut book, sheet) = (Book::new("Test"), SheetId("s".into()));
    let rect = Rect { min: p(0.0, 0.0), max: p(100.0, 80.0) };
    let mut edits = vec![
        Edit::AddSheet { id: sheet.clone(), name: "Sketch".into(), kind: SheetKind::Paper, anchor: Anchor::PAGE },
        Edit::StyleSheet {
            sheet: sheet.clone(),
            paper: Some(Stock::Watercolour),
            veil: 0.0,
            edge: Edge::Cut,
            rect: Some(rect),
        },
    ];
    for (i, (medium, body)) in all.iter().enumerate() {
        let pen = Pen { medium: *medium, ..Pen::default() };
        edits.push(Edit::Add {
            sheet: sheet.clone(),
            id: ItemId(format!("i{i}")),
            pen,
            layer: None,
            body: body.clone(),
        });
    }
    commit(&mut book, &mut History::default(), edits, Stamp { nonce: 1, at_ms: 0 }).unwrap();
    book
}

fn brushed(book: &Book) -> Vec<(Dry, Rgba)> {
    let sheet = book.sheet(&SheetId("s".into())).unwrap();
    let one = |item| match &Derived::on(book, None, item).parts[..] {
        [Part { geom: Geom::Dry(d), colour }] => (d.clone(), *colour),
        parts => panic!("{parts:?}"),
    };
    sheet.live().map(one).collect()
}

fn pictures(book: &Book) -> Vec<Picture> {
    let page = Page::of(book, book.sheet(&SheetId("s".into())).unwrap()).unwrap();
    let picture = |m: ludwig_book::page::Mark| if let Ink::Picture(p) = m.ink { Some(p) } else { None };
    page.marks.into_iter().filter_map(picture).collect()
}

#[test]
fn a_wet_stroke_keeps_when_it_began_and_a_file_without_is_as_it_was() {
    let book = book(&[(Medium::InkWash, stroke(40.0, 250.0)), (Medium::Coffee, stroke(60.0, 9000.0))]);
    let saved = book.to_json();
    assert_eq!(saved.matches("\"began\":").count(), 2);
    assert!(saved.contains("\"ink_wash\"") && saved.contains("\"coffee\""));
    assert_eq!(Book::from_json(&saved).unwrap(), book);
    let tools: Vec<Tool> = brushed(&book).iter().map(|(d, _)| d.tool).collect();
    assert_eq!(tools, [Tool::Wet(BEGAN + 250.0), Tool::Wet(BEGAN + 9000.0)]);
    let Body::Stroke(stroke) = stroke(40.0, 0.0) else { panic!("a stroke") };
    let dry = Body::Stroke(Stroke { began: None, ..stroke });
    assert!(!ludwig_book::json::to_string(&dry).contains("began"));
}

#[test]
fn a_page_has_the_water_that_the_screen_shows() {
    let book = book(&[(Medium::InkWash, stroke(36.0, 0.0)), (Medium::Coffee, stroke(42.0, 900.0))]);
    let all: Vec<_> = brushed(&book)
        .iter()
        .map(|(d, colour)| match d.tool {
            Tool::Wet(began) => d.wash(began, *colour),
            tool => panic!("{tool:?}"),
        })
        .collect();
    let mut washes = Washes::new(Stock::Watercolour.relief());
    washes.show(0, &all);
    assert!(washes.go(u64::MAX, u32::MAX));
    let [picture] = &pictures(&book)[..] else { panic!("two washes that run together are one picture") };
    // The page's top left is (0, 80) on the sheet.
    let (left, top) = ((picture.at.x / 0.125) as i32, ((80.0 - picture.at.y) / 0.125) as i32);
    let side = SIDE as i32;
    let mut seen = 0;
    for ((i, j), _) in washes.changed().into_iter().filter(|(_, there)| *there) {
        let tile = washes.picture((i, j));
        for (k, px) in tile.chunks_exact(4).enumerate().filter(|(_, px)| px[3] > 0) {
            let (x, y) = (i * side + k as i32 % side - left, top - 1 - (j * side + k as i32 / side));
            let at = (y as usize * picture.wide + x as usize) * 4;
            assert_eq!(&picture.cells[at..at + 4], px);
            seen += 1;
        }
    }
    assert!(seen > 20_000, "{seen} cells");
    assert_eq!(picture.size.x, picture.wide as f64 * 0.125);
}

#[test]
fn what_is_cut_from_a_wash_takes_all_of_it_and_it_moves_as_it_is() {
    let book = book(&[(Medium::InkWash, stroke(40.0, 0.0))]);
    let item = book.sheet(&SheetId("s".into())).unwrap().live().next().unwrap().clone();
    let at = |x: f64| cut::Capsule { a: p(x, 40.0), b: p(x, 40.0), r: 2.0 };
    assert_eq!(cut::cut(&item, &at(40.0), 0.1), Left::Pieces(Vec::new()));
    assert_eq!(cut::cut(&item, &at(90.0), 0.1), Left::Whole);
    // The paper repeats after 64 mm.
    let [(dry, colour)] = &brushed(&book)[..] else { panic!("one") };
    let part = Part { geom: Geom::Dry(dry.clone()), colour: *colour }.moved(Vec2::new(64.0, 0.0));
    let Geom::Dry(far) = part.geom else { panic!("still a wash") };
    let played = |d: &Dry| {
        let mut washes = Washes::new(Stock::Watercolour.relief());
        washes.show(0, &[d.wash(BEGAN, *colour)]);
        washes.go(u64::MAX, u32::MAX);
        let all = washes.changed().into_iter().filter(|(_, there)| *there);
        all.map(|((i, j), _)| ((i, j), washes.picture((i, j)))).collect::<Vec<_>>()
    };
    let moved: Vec<_> = played(dry).into_iter().map(|((i, j), t)| ((i + 8, j), t)).collect();
    assert!(played(&far) == moved);
}
