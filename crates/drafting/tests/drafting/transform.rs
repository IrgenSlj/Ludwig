//! Items carried through a motion as a batch (docs/PLANE.md 3.3, D6): a drafted path's coordinates are rewritten,
//! its place folded in, to the bit for a move; a copy leaves the original; any other item moves by its place; a
//! batch that would break or miss an item carries nothing.

use crate::rig::{Rig, bits, on, path};
use ludwig_book::edit::{self, Edit, History, Stamp};
use ludwig_book::model::{Body, Book, Item, ItemId, Note, Place, Sheet};
use ludwig_drafting::ENTRIES;
use ludwig_drafting::refs::{Fault, Ref, TOL};
use ludwig_drafting::transform::carry;
use ludwig_math::tol::EXTENT;
use ludwig_plane::curve::Refusal;
use ludwig_plane::path::{Path, Refused, Span};
use ludwig_plane::place::Motion;
use ludwig_plane::snap::On;
use ludwig_sketchbook::tool::catalogue::Catalogue;
use ludwig_sketchbook::{Point2, Vec2};

fn ids(names: &[&str]) -> Vec<ItemId> {
    names.iter().map(|n| ItemId((*n).into())).collect()
}

/// Fresh names for copies: copy-0, copy-1, …
fn names() -> impl FnMut() -> ItemId {
    let mut n = 0;
    move || {
        n += 1;
        ItemId(format!("copy-{}", n - 1))
    }
}

/// The rig's book with the edits committed.
fn committed(book: &Book, edits: Vec<Edit>) -> Book {
    let mut book = book.clone();
    edit::commit(&mut book, &mut History::default(), edits, Stamp { nonce: 9, at_ms: 9 }).unwrap();
    book
}

fn item<'a>(book: &'a Book, sheet: &Sheet, id: &str) -> &'a Item {
    book.sheet(&sheet.id()).unwrap().item(&ItemId(id.into())).unwrap()
}

/// Coordinates, as bits, moved by `d` one by one.
fn plus(bits: Vec<u64>, d: Vec2) -> Vec<u64> {
    let shift = |k: usize| if k.is_multiple_of(2) { d.x } else { d.y };
    bits.into_iter().enumerate().map(|(k, b)| (f64::from_bits(b) + shift(k)).to_bits()).collect()
}

/// A path's coordinates moved by `d` one by one, as bits.
fn shifted(p: &Path, d: Vec2) -> Vec<u64> {
    plus(bits(p), d)
}

#[test]
fn a_move_rewrites_a_drafted_path_to_the_bit_and_snaps_find_it_there() {
    let r = Rig::new(Catalogue::with(&ENTRIES));
    let sheet = r.sheet().clone();
    let d = Vec2::new(0.1 + 0.2, -1.0 / 3.0);
    let edits =
        carry(r.pad.book(), &sheet, &ids(&["wall", "arc", "wall"]), &Motion::moved(d), false, names(), TOL).unwrap();
    assert_eq!(edits.len(), 2, "the wall named twice is carried once");
    let book = committed(r.pad.book(), edits);
    for id in ["wall", "arc"] {
        let (was, now) = (item(r.pad.book(), &sheet, id), item(&book, &sheet, id));
        assert_eq!(bits(path(now)), shifted(path(was), d), "{id}: every point plus the move, exactly");
        assert!(now.place.is_identity() && now.pen() == was.pen());
    }
    assert_eq!(item(&book, &sheet, "beam"), item(r.pad.book(), &sheet, "beam"), "an item not named stays");
    let start = path(item(r.pad.book(), &sheet, "wall")).start();
    let end = Ref::On(On::End { curve: on("wall", 0), t: 0.0 });
    let found = ludwig_drafting::refs::Curves::of(book.sheet(&sheet.id()).unwrap(), TOL).resolve(&end, TOL).unwrap();
    assert_eq!((found.x.to_bits(), found.y.to_bits()), ((start.x + d.x).to_bits(), (start.y + d.y).to_bits()));
}

#[test]
fn a_place_is_folded_in_and_goes_back_to_identity() {
    let r = Rig::new(Catalogue::with(&ENTRIES));
    let sheet = r.sheet().clone();
    let t = Vec2::new(7.25, -3.5);
    let placed = Edit::Place { sheet: sheet.id(), id: ItemId("wall".into()), place: Place::translate(t) };
    let book = committed(r.pad.book(), vec![placed]);
    let dragged = book.sheet(&sheet.id()).unwrap().clone();
    let d = Vec2::new(-2.0, 0.5);
    let book =
        committed(&book, carry(&book, &dragged, &ids(&["wall"]), &Motion::moved(d), false, names(), TOL).unwrap());
    let now = item(&book, &sheet, "wall");
    let was = shifted(path(item(r.pad.book(), &sheet, "wall")), t);
    assert_eq!(bits(path(now)), plus(was, d), "where the drag left it, then moved");
    assert!(now.place.is_identity());
}

#[test]
fn a_copy_leaves_the_original_and_other_items_move_by_their_place() {
    let r = Rig::new(Catalogue::with(&ENTRIES));
    let sheet = r.sheet().clone();
    let note = Body::Note(Note {
        text: "door".into(),
        at: Point2::new(1.0, 2.0),
        em: 3.0,
        extent: Vec2::ZERO,
        sticky: None,
        lettered: false,
        typed: false,
    });
    let pen = item(r.pad.book(), &sheet, "wall").pen();
    let add = Edit::Add { sheet: sheet.id(), id: ItemId("n".into()), pen, layer: None, body: note.clone() };
    let book = committed(r.pad.book(), vec![add]);
    let with_note = book.sheet(&sheet.id()).unwrap().clone();
    let d = Vec2::new(4.0, 8.0);
    let edits = carry(&book, &with_note, &ids(&["n", "beam"]), &Motion::moved(d), true, names(), TOL).unwrap();
    let book = committed(&book, edits);
    let beam = item(&book, &sheet, "beam");
    assert_eq!(beam, item(r.pad.book(), &sheet, "beam"), "the original stays");
    let (copy, of_note) = (item(&book, &sheet, "copy-0"), item(&book, &sheet, "copy-1"));
    assert_eq!(bits(path(copy)), shifted(path(beam), d), "copies in the sheet's order: the beam first");
    assert_eq!((copy.pen(), copy.place), (beam.pen(), Place::IDENTITY));
    let Body::Path(drawn) = &beam.body else { panic!() };
    assert!(matches!(&copy.body, Body::Path(p) if p.scale == drawn.scale));
    assert_eq!((&of_note.body, of_note.place), (&note, Place::translate(d)), "a note moves by its place");
    assert_eq!(item(&book, &sheet, "n").place, Place::IDENTITY);

    let pivot = Point2::new(1.0, -2.0);
    let motion = Motion::scaled(pivot, 2.0).unwrap();
    let scale =
        carry(&book, book.sheet(&sheet.id()).unwrap(), &ids(&["copy-1"]), &motion, false, names(), TOL).unwrap();
    let scaled = committed(&book, scale);
    let scaled_note = item(&scaled, &sheet, "copy-1");
    assert_eq!(scaled_note.body, note);
    assert_eq!(scaled_note.pen(), of_note.pen());
    assert_eq!(scaled_note.place, Place::scale_about(2.0, pivot).after(&of_note.place));
}

#[test]
fn a_batch_that_would_break_or_miss_an_item_carries_nothing() {
    let r = Rig::new(Catalogue::with(&ENTRIES));
    let sheet = r.sheet().clone();
    let by = |m: &Motion, items: &[&str]| carry(r.pad.book(), &sheet, &ids(items), m, false, names(), TOL);
    let step = Motion::moved(Vec2::new(1.0, 0.0));
    assert_eq!(by(&step, &[]), Err(Fault::TooFew));
    assert_eq!(by(&step, &["wall", "door"]), Err(Fault::Missing(1)));
    let away = Motion::moved(Vec2::new(EXTENT, 0.0));
    assert_eq!(by(&away, &["beam", "wall"]), Err(Fault::Carried(1, Refused { span: 0, why: Refusal::OutOfSpace })));
    let flip = Motion::mirrored(Point2::ORIGIN, Point2::new(0.0, 1.0), TOL).unwrap();
    let edits = by(&flip, &["arc"]).unwrap();
    let book = committed(r.pad.book(), edits);
    let turned = path(item(&book, &sheet, "arc")).spans().next().unwrap();
    assert!(matches!(turned, Span::Arc { ccw: false, .. }), "a mirror turns the arc round");
    let note = Body::Note(Note {
        text: "n".into(),
        at: Point2::ORIGIN,
        em: 3.0,
        extent: Vec2::ZERO,
        sticky: None,
        lettered: false,
        typed: false,
    });
    let pen = item(r.pad.book(), &sheet, "wall").pen();
    let book = committed(
        r.pad.book(),
        vec![Edit::Add { sheet: sheet.id(), id: ItemId("n".into()), pen, layer: None, body: note }],
    );
    let with_note = book.sheet(&sheet.id()).unwrap();
    assert_eq!(carry(&book, with_note, &ids(&["wall", "n"]), &flip, false, names(), TOL), Err(Fault::Mirrored(1)));
}
