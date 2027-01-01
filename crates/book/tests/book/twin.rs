//! A sketch copied with all that is in it (2.7).

use ludwig_book::edit::{Edit, History, Stamp, commit, undo};
use ludwig_book::layer::{LayerDef, LayerId};
use ludwig_book::model::{Anchor, Body, Book, GroupId, Image, Item, ItemId, Path, Pen, Place, SheetId, SheetKind};
use ludwig_book::pen::Colour;
use ludwig_book::{Point2, Vec2, twin};
use ludwig_math::tol::Tol;
use ludwig_plane::path::{self, Span};

fn st(nonce: u32) -> Stamp {
    Stamp { nonce, at_ms: 1_797_000_000_000 }
}

fn sid(id: &str) -> SheetId {
    SheetId(id.into())
}

fn lid(id: &str) -> LayerId {
    LayerId(id.into())
}

fn iid(id: &str) -> ItemId {
    ItemId(id.into())
}

fn add(id: &str, layer: Option<&str>, body: Body) -> Edit {
    let pen = Pen { colour: Some(Colour(0x20_60c0)), ..Pen::default() };
    Edit::Add { sheet: sid("one"), id: iid(id), pen, layer: layer.map(lid), body }
}

fn line(y: f64) -> Body {
    let to = Point2::new(100.0, y);
    Body::Path(Path::new(path::Path::new(Point2::new(0.0, y), &[Span::Line { to }], Tol::RESOLUTION).unwrap(), 1.0))
}

/// A sketch under another: two marks in a group on a hidden layer of its own, one on a layer of the project, one on none that was
/// moved, and a background on a locked layer.
fn scene(background: LayerDef) -> (Book, History) {
    let (mut book, mut h) = (Book::new("Sketches"), History::default());
    let sheet = |id: &str, kind| Edit::AddSheet { id: sid(id), name: id.into(), kind, anchor: Anchor::PAGE };
    let own = LayerDef { of: Some(sid("one")), ..LayerDef::new("Shadows".into()) };
    let image = Body::Image(Image { hash: "5f".repeat(32), w: 40, h: 30 });
    let tie = |id: &str| Edit::Tie { sheet: sid("one"), id: iid(id), group: Some(GroupId("g".into())) };
    let edits = vec![
        sheet("plan", SheetKind::Paper),
        sheet("one", SheetKind::Trace),
        sheet("over", SheetKind::Trace),
        Edit::AddLayer { id: lid("all"), def: LayerDef::new("Shadows".into()) },
        Edit::AddLayer { id: lid("own"), def: own.clone() },
        Edit::AddLayer { id: lid("back"), def: LayerDef { locked: false, ..background.clone() } },
        add("p", Some("back"), image),
        add("a", Some("own"), line(1.0)),
        add("b", Some("own"), line(2.0)),
        add("c", Some("all"), line(3.0)),
        add("d", None, line(4.0)),
        Edit::Place { sheet: sid("one"), id: iid("d"), place: Place { t: Vec2::new(5.0, 6.0), ..Place::IDENTITY } },
        tie("a"),
        tie("b"),
        Edit::SetLayer { id: lid("own"), def: LayerDef { hidden: true, ..own } },
        Edit::SetLayer { id: lid("back"), def: background },
        Edit::SheetState { sheet: sid("one"), hidden: true, locked: true, opacity: 0.6 },
    ];
    commit(&mut book, &mut h, edits, st(1)).unwrap();
    (book, h)
}

fn copied(book: &mut Book, h: &mut History) {
    let mut n = 0;
    let fresh = || {
        n += 1;
        lid(&format!("new-{n}"))
    };
    let edits = twin::sketch(book, &sid("one"), &sid("two"), "one again", fresh).unwrap();
    commit(book, h, edits, st(2)).unwrap();
}

fn layers(book: &Book, sheet: &str) -> Vec<(String, Option<LayerDef>)> {
    let of = |i: &Item| (i.meta.id.clone(), book.layer_of(i).map(|l| l.def.clone()));
    book.sheet(&sid(sheet)).unwrap().live().map(of).collect()
}

fn background() -> LayerDef {
    let def = LayerDef::new("one".into());
    LayerDef { of: Some(sid("one")), system: Some("Behind".into()), locked: true, ..def }
}

#[test]
fn a_copy_has_every_mark_as_it_lies_and_layers_of_its_own() {
    let (mut book, mut h) = scene(background());
    copied(&mut book, &mut h);
    let sheet = |id: &str| book.sheet(&sid(id)).unwrap();
    let mark = |i: &Item| (i.meta.id.clone(), book.pen(i), i.place, i.tied.clone(), i.high, i.body.clone());
    let marks = |id: &str| sheet(id).live().map(mark).collect::<Vec<_>>();
    assert_eq!(marks("two"), marks("one"));
    let def = |was: &LayerDef| LayerDef { of: Some(sid("two")), ..was.clone() };
    for ((id, was), (_, now)) in layers(&book, "one").iter().zip(layers(&book, "two")) {
        let want = was.as_ref().map(|was| match id.as_str() {
            "p" => LayerDef { name: "one again".into(), ..def(was) },
            "c" => was.clone(),
            _ => def(was),
        });
        assert_eq!(now, want, "{id}");
    }
    let head = &sheet("two").head;
    assert_eq!((head.hidden, head.locked, head.opacity), (false, false, 0.6), "it is to be drawn on");
    let stack: Vec<_> = book.sheets.iter().map(|s| s.head.meta.id.as_str()).collect();
    assert_eq!(stack, ["plan", "one", "two", "over"]);
}

#[test]
fn one_undo_takes_it_back_and_the_first_is_not_touched() {
    let (mut book, mut h) = scene(background());
    let was = (book.sheet(&sid("one")).unwrap().clone(), layers(&book, "one"));
    copied(&mut book, &mut h);
    assert_eq!((book.sheet(&sid("one")).unwrap().clone(), layers(&book, "one")), was);
    assert!(undo(&mut book, &mut h, st(3)));
    assert!(book.sheet(&sid("two")).unwrap().head.meta.deleted);
    assert_eq!(book.layers_of(&sid("two")).count(), 0);
}

#[test]
fn a_background_of_before_gets_a_layer_that_says_whose_it_is() {
    let (mut book, mut h) = scene(LayerDef { of: None, ..background() });
    copied(&mut book, &mut h);
    let (_, back) = layers(&book, "two").remove(0);
    assert_eq!(back, Some(LayerDef { name: "one again".into(), of: Some(sid("two")), ..background() }));
}

#[test]
fn only_a_sketch_is_copied_so() {
    let (book, _) = scene(background());
    assert!(twin::sketch(&book, &sid("plan"), &sid("two"), "two", || lid("n")).is_err());
}
