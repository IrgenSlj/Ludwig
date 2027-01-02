//! A spray can in a book (7.2): how it was held askew is kept, goes with what is turned, and shows in its paint.

use crate::common::p;
use ludwig_book::Vec2;
use ludwig_book::cache::Derived;
use ludwig_book::dry::Dry;
use ludwig_book::edit::{Edit, History, Stamp, commit};
use ludwig_book::model::{
    Anchor, Body, Book, Guide, Item, ItemId, Place, Pressure, Sample, SheetId, SheetKind, Stroke, Strokes,
};
use ludwig_book::paint::{Geom, Part};
use ludwig_book::pen::{Medium, Pen};
use ludwig_book::tape::{self, Tapes};
use ludwig_paint::grain::Grain;
use ludwig_paint::run::Run;
use ludwig_paint::stick::Kind;

/// A can held for half a second, so many degrees from upright, its upper end that way.
fn held(tilt_deg: f64, toward_deg: f64) -> Stroke {
    let sample = |t_ms: f64| Sample { at: p(20.0, 20.0), pressure: 0.5, tilt_deg, t_ms, toward_deg };
    Stroke {
        pressure: Pressure::Device,
        scale: 1.0 / 4.5,
        samples: vec![sample(0.0), sample(500.0)],
        guide: Guide::Hand,
        turns: Vec::new(),
        edge_ink: None,
        stabilization: None,
        began: None,
        kept: Vec::new(),
    }
}

fn book(stroke: Stroke) -> Book {
    let mut book = Book::new("Spray");
    let (sheet, id) = (SheetId("s".into()), ItemId("i".into()));
    let pen = Pen { medium: Medium::Spray, ..Pen::default() };
    let edits = vec![
        Edit::AddSheet { id: sheet.clone(), name: "Sketch".into(), kind: SheetKind::Paper, anchor: Anchor::PAGE },
        Edit::Add { sheet, id, pen, layer: None, body: Body::Stroke(stroke) },
    ];
    commit(&mut book, &mut History::default(), edits, Stamp { nonce: 1, at_ms: 1_797_000_000_000 }).unwrap();
    book
}

fn item(book: &Book) -> Item {
    book.sheet(&SheetId("s".into())).unwrap().live().next().unwrap().clone()
}

fn cloud(book: &Book, item: &Item) -> Dry {
    match &Derived::of(book, item).parts[..] {
        [part] => match &part.geom {
            Geom::Dry(dry) => dry.clone(),
            other => panic!("{other:?}"),
        },
        parts => panic!("{parts:?}"),
    }
}

/// How the last puff leans, and how far over that is.
fn lean(dry: &Dry) -> Vec2 {
    let [.., x, y] = dry.puffs().next().unwrap().last().unwrap();
    Vec2::new(f64::from(x), f64::from(y))
}

#[test]
fn how_a_can_is_held_is_saved_and_only_where_it_says_something() {
    let askew = book(held(60.0, 90.0));
    assert!(askew.to_json().contains(r#""t":[0,0,500],"toward":90.0}"#), "{}", askew.to_json());
    assert_eq!(Book::from_json(&askew.to_json()).unwrap(), askew);
    let upright = book(held(0.0, 0.0));
    assert!(!upright.to_json().contains("toward"), "five numbers, as in every book before");
    let listed = |book: &Book| Book { strokes: Strokes::Listed, ..book.clone() };
    assert!(listed(&upright).to_json().contains("[20.0,20.0,0.5,0.0,500.0]"), "and so they were written");
    assert_eq!(Book::from_json(&listed(&askew).to_json()).unwrap(), listed(&askew));
    let more = listed(&askew).to_json().replace("60.0,500.0,90.0]", "60.0,500.0,90.0,1.0]");
    assert!(Book::from_json(&more).is_err());
}

#[test]
fn a_cloud_leans_as_the_can_did_and_a_hand_that_writes_holds_it_upright() {
    let leans = |tilt, toward| {
        let book = book(held(tilt, toward));
        lean(&cloud(&book, &item(&book)))
    };
    assert_eq!(leans(25.0, 40.0), Vec2::ZERO);
    let right = leans(60.0, 0.0);
    assert!((right.x - 0.7).abs() < 0.01 && right.y.abs() < 1e-6, "{right:?}");
    let up = leans(60.0, 90.0);
    assert!((up.y - 0.7).abs() < 0.01 && up.x.abs() < 1e-6, "{up:?}");
    assert!(leans(89.0, 0.0).x <= 1.0 + 1e-6, "no flatter than it can be held");
}

#[test]
fn the_lean_goes_with_what_is_turned_sized_and_mirrored() {
    let book = book(held(60.0, 0.0));
    let was = item(&book);
    // A quarter turn, and twice as large.
    let turned = Item { place: Place { a: 0.0, b: 2.0, t: Vec2::new(5.0, 0.0) }, ..was.clone() };
    let now = lean(&cloud(&book, &turned));
    assert!((now.y - 0.7).abs() < 0.01 && now.x.abs() < 1e-6, "{now:?}");
    let Body::Stroke(up) = (Body::Stroke(held(60.0, 90.0))).turned_over().unwrap() else { unreachable!() };
    assert_eq!(up.samples[0].toward_deg.rem_euclid(360.0), 270.0);
}

/// A card with a square of 10 mm cut out of it, sprayed across from side to side.
#[test]
fn a_stencil_leaves_a_clean_edge() {
    let square = vec![p(15.0, 15.0), p(25.0, 15.0), p(25.0, 25.0), p(15.0, 25.0)];
    let card = tape::card(square, 20.0, 1.0 / 3.78).unwrap();
    let mut across = held(0.0, 0.0);
    for (at, s) in [p(5.0, 20.0), p(35.0, 20.0)].into_iter().zip(&mut across.samples) {
        s.at = at;
    }
    let add =
        |id: &str, pen, body| Edit::Add { sheet: SheetId("s".into()), id: ItemId(id.into()), pen, layer: None, body };
    let mut book = Book::new("Stencil");
    let spray = Pen { medium: Medium::Spray, ..Pen::default() };
    let edits = vec![
        Edit::AddSheet { id: SheetId("s".into()), name: "S".into(), kind: SheetKind::Paper, anchor: Anchor::PAGE },
        add("card", tape::board(), Body::Hatch(card)),
        add("cloud", spray, Body::Stroke(across)),
    ];
    commit(&mut book, &mut History::default(), edits, Stamp { nonce: 1, at_ms: 1_797_000_000_000 }).unwrap();
    assert_eq!(Book::from_json(&book.to_json()).unwrap(), book);

    let sheet = book.sheet(&SheetId("s".into())).unwrap();
    let cloud = sheet.live().nth(1).unwrap();
    let mut parts = Derived::of(&book, cloud).parts;
    Tapes::among(sheet.live()).keep_off(1, cloud, &mut parts);
    let [Part { geom: Geom::Dry(dry), colour }] = &parts[..] else { panic!("{parts:?}") };
    let mut run = Run::new(Grain::FINE);
    run.show(0, &[dry.mark(Kind::Spray, *colour)]);
    // Cells along the cloud's middle: none beyond the edges of the square, and paint right up to them.
    let much = |x: f64, y: f64| run.surface().much((x / dry.cell).floor() as i32, (y / dry.cell).floor() as i32);
    let row = |from: f64, to: f64| {
        (0..200).map(|i| u32::from(much(from + (to - from) * f64::from(i) / 200.0, 20.0))).sum::<u32>()
    };
    assert_eq!([row(5.0, 14.9), row(25.1, 35.0)], [0, 0]);
    assert!(row(15.1, 16.0) > 0 && row(24.0, 24.9) > 0);
}
