//! Paper tape (7.1): what is drawn after it stays off the place under it, on the screen and in a print, and goes on there once it is off.

use crate::common::p;
use ludwig_book::Point2;
use ludwig_book::cache::Derived;
use ludwig_book::edit::{Edit, History, Stamp, commit};
use ludwig_book::hit::winding;
use ludwig_book::json;
use ludwig_book::layer::LayerDef;
use ludwig_book::model::{Anchor, Body, Book, Edge, Fill, Hatch, Item, ItemId, LayerId, Line, Place, Rect, Sheet};
use ludwig_book::model::{SheetId, SheetKind};
use ludwig_book::page::{Ink, Page};
use ludwig_book::paint::{Geom, Part};
use ludwig_book::pen::{Medium, Pen};
use ludwig_book::tape::{self, Tape, Tapes};

fn sid() -> SheetId {
    SheetId("s".into())
}

/// A tape across the sheet's middle, upright.
fn strip(tape: Tape) -> Body {
    let h = tape::strip(p(50.0, 10.0), p(50.0, 90.0), 12.0, 1.0 / 3.78).unwrap();
    Body::Hatch(Hatch { fill: Fill::Tape(tape), ..h })
}

fn line(y: f64) -> Body {
    Body::Line(Line { vertices: vec![p(10.0, y), p(90.0, y + 3.0)], closed: false, scale: 0.25 })
}

fn stamp() -> Stamp {
    Stamp { nonce: 1, at_ms: 1_798_000_000_000 }
}

/// A sheet with these on it from the bottom up, each with its layer.
fn book(items: Vec<(Body, Medium, Option<&str>)>) -> Book {
    let mut book = Book::new("Taped");
    let rect = Some(Rect { min: p(0.0, 0.0), max: p(100.0, 100.0) });
    let mut edits = vec![
        Edit::AddLayer { id: LayerId("a".into()), def: LayerDef::new("a".into()) },
        Edit::AddSheet { id: sid(), name: "Sketch".into(), kind: SheetKind::Paper, anchor: Anchor::PAGE },
        Edit::StyleSheet { sheet: sid(), paper: None, veil: 0.0, edge: Edge::Cut, rect },
    ];
    for (i, (body, medium, layer)) in items.into_iter().enumerate() {
        let pen = Pen { medium, ..Pen::default() };
        let layer = layer.map(|l| LayerId(l.into()));
        edits.push(Edit::Add { sheet: sid(), id: ItemId(format!("i{i}")), pen, layer, body });
    }
    commit(&mut book, &mut History::default(), edits, stamp()).unwrap();
    book
}

fn sheet(book: &Book) -> &Sheet {
    book.sheet(&sid()).unwrap()
}

/// What shows of each item.
fn shown(book: &Book) -> Vec<Vec<Part>> {
    let tapes = Tapes::among(sheet(book).live());
    let parts = |(nth, item): (usize, &Item)| {
        let mut parts = Derived::of(book, item).parts;
        tapes.keep_off(nth, item, &mut parts);
        parts
    };
    sheet(book).live().enumerate().map(parts).collect()
}

/// Whether ink at a point would show through the clips that these parts begin with.
fn shows(parts: &[Part], at: Point2) -> bool {
    let clips = parts.iter().map_while(|p| if let Geom::Clip(ring) = &p.geom { Some(ring) } else { None });
    clips.filter(|ring| !ring.is_empty()).all(|ring| winding(at, ring) != 0)
}

const PEN: Medium = Medium::Pen;

#[test]
fn what_is_drawn_while_it_lies_there_stays_off_and_what_came_before_and_after_does_not() {
    let all = vec![line(20.0), strip(Tape::Lies), line(40.0), strip(Tape::Off), line(60.0)];
    let parts = shown(&book(all.into_iter().map(|b| (b, PEN, None)).collect()));
    let whole = |parts: &[Part]| !parts.is_empty() && parts.iter().all(|p| !matches!(p.geom, Geom::Clip(_)));
    assert!(whole(&parts[0]) && whole(&parts[4]));
    assert!(parts[1].is_empty() && parts[3].is_empty(), "it is off: nothing of it shows");
    // Everywhere near the line, which goes from (10, 40) to (90, 43).
    for (x, y) in (8..92).flat_map(|x| (38..45).map(move |y| (f64::from(x) + 0.3, f64::from(y) + 0.4))) {
        assert_eq!(shows(&parts[2], p(x, y)), (x - 50.0).abs() > 6.0, "{x}, {y}");
    }
    // As many clips end as begin.
    let clips = |on| parts[2].iter().filter(|p| matches!(&p.geom, Geom::Clip(r) if r.is_empty() != on)).count();
    assert_eq!((clips(true), clips(false)), (1, 1));
}

#[test]
fn while_it_lies_there_it_is_seen_and_keeps_to_its_own_layer() {
    let all = vec![(strip(Tape::Lies), PEN, Some("a")), (line(40.0), PEN, None), (line(50.0), PEN, Some("a"))];
    let parts = shown(&book(all));
    assert!(!parts[0].is_empty());
    assert!(shows(&parts[1], p(50.0, 41.5)) && !shows(&parts[2], p(50.0, 51.5)));
}

#[test]
fn paint_on_a_print_is_bare_where_it_lay() {
    let all = [strip(Tape::Lies), line(40.0), strip(Tape::Off)];
    let book = book(all.into_iter().map(|b| (b, Medium::Pastel, None)).collect());
    let page = Page::of(&book, sheet(&book)).unwrap();
    let [Ink::Picture(paint)] = &page.marks.iter().map(|m| m.ink.clone()).collect::<Vec<_>>()[..] else {
        panic!("one picture: {}", page.marks.len())
    };
    let side = paint.size.x / paint.wide as f64;
    // The paint in a band a millimetre wide, `x` mm from the sheet's left.
    let at = |x: f64| -> u64 {
        let of = |(i, c): (usize, &[u8])| {
            let here = paint.at.x + (i % paint.wide) as f64 * side;
            (x..x + 1.0).contains(&here).then(|| u64::from(c[3]))
        };
        paint.cells.chunks(4).enumerate().filter_map(of).sum()
    };
    assert!((45..55).all(|x| at(f64::from(x)) == 0), "bare under it");
    assert!(at(42.5) > 1000 && at(56.5) > 1000, "and not beside it: {} {}", at(42.5), at(56.5));
}

#[test]
fn deleted_it_comes_off_and_the_marks_stay_as_they_came() {
    let mut book = book([strip(Tape::Lies), line(40.0), line(60.0)].map(|b| (b, PEN, None)).into());
    let delete = |id: &str| Edit::Delete { sheet: sid(), id: ItemId(id.into()) };
    let moved = Edit::Place { sheet: sid(), id: ItemId("i0".into()), place: Place::translate(p(3.0, 0.0).to_vec()) };
    commit(&mut book, &mut History::default(), vec![moved], stamp()).unwrap();
    let fresh = |_: &Sheet| ItemId("off".into());

    let edits = tape::deleted(&book, vec![delete("i0")], fresh);
    let mut after = book.clone();
    commit(&mut after, &mut History::default(), edits, stamp()).unwrap();
    let parts = shown(&after);
    assert_eq!(parts.iter().map(Vec::is_empty).collect::<Vec<_>>(), [true, false, false, true]);
    assert!(!shows(&parts[1], p(53.0, 41.5)) && !shows(&parts[2], p(53.0, 61.5)));
    assert!(tape::at(&after, sheet(&after), p(53.0, 50.0)).is_none());

    // With all that came over it, and with nothing over it, it is deleted like anything.
    let all = vec![delete("i0"), delete("i1"), delete("i2")];
    assert_eq!(tape::deleted(&book, all.clone(), fresh), all);
    let bare = self::book(vec![(line(40.0), PEN, None), (strip(Tape::Lies), PEN, None)]);
    assert_eq!(tape::deleted(&bare, vec![delete("i1")], fresh), [delete("i1")]);
}

#[test]
fn it_is_kept_in_the_file_and_is_four_corners_or_nothing() {
    let book = book(vec![(strip(Tape::Lies), PEN, None), (strip(Tape::Off), PEN, None)]);
    let bodies = |book: &Book| sheet(book).live().map(|i| i.body.clone()).collect::<Vec<_>>();
    let read: Vec<Item> = json::from_str(&json::to_string(&sheet(&book).items)).unwrap();
    assert_eq!(read.iter().map(|i| i.body.clone()).collect::<Vec<_>>(), bodies(&book));

    let Body::Hatch(h) = strip(Tape::Lies) else { unreachable!() };
    assert!(tape::strip(p(1.0, 1.0), p(1.0, 1.0), 12.0, 1.0).is_none());
    let bent = Body::Hatch(Hatch { boundary: h.boundary[..3].to_vec(), ..h });
    let add = Edit::Add { sheet: sid(), id: ItemId("x".into()), pen: Pen::default(), layer: None, body: bent };
    assert!(commit(&mut book.clone(), &mut History::default(), vec![add], stamp()).is_err());
}
