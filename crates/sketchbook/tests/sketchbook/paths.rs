//! An exact path in the book: what Ludwig's 2D tools draw on a plan. It goes through an edit, reads back from the file
//! bit for bit, names a refused span, and is drawn and hit along its arcs.

use ludwig_math::tol::Tol;
use ludwig_plane::path::{self, Span};
use ludwig_sketchbook::cache::Derived;
use ludwig_sketchbook::edit::{Edit, EditError, History, Stamp, commit, undo};
use ludwig_sketchbook::hit::Shape;
use ludwig_sketchbook::model::{Anchor, Body, Book, ItemId, Note, Path, Pen, Place, SheetId, SheetKind};
use ludwig_sketchbook::{Point2, Vec2};

fn st(nonce: u32) -> Stamp {
    Stamp { nonce, at_ms: 1_797_000_000_000 + nonce as u64 }
}

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn bits(p: Point2) -> (u64, u64) {
    (p.x.to_bits(), p.y.to_bits())
}

/// A room on a plan, in model mm: three walls and a door swing back to the start, with values no short decimal
/// spells and an arc end 2e-7 mm off its circle.
fn room() -> (Point2, Vec<Span>) {
    let start = p(0.1 + 0.2, -0.0);
    let spans = vec![
        Span::Line { to: p(4200.3, 1e-9) },
        Span::Line { to: p(4200.3, 3150.7) },
        Span::Arc { center: p(3300.3, 3150.7), to: p(3300.3, 4050.7000002), ccw: true },
        Span::Line { to: start },
    ];
    (start, spans)
}

fn drawn(scale: f64) -> Body {
    let (start, spans) = room();
    Body::Path(Path { path: path::Path::new(start, &spans, Tol::RESOLUTION).unwrap(), scale })
}

fn plan() -> (Book, History) {
    let mut book = Book::new("Flat");
    let mut h = History::default();
    let sheet = Edit::AddSheet {
        id: SheetId("s".into()),
        name: "Plan".into(),
        kind: SheetKind::Trace,
        anchor: Anchor::View {
            view: "plan-1".into(),
            frame: ludwig_sketchbook::frame::Frame::plan(Default::default()),
        },
    };
    commit(&mut book, &mut h, vec![sheet], st(1)).unwrap();
    (book, h)
}

fn add(body: Body) -> Edit {
    Edit::Add { sheet: SheetId("s".into()), id: ItemId("room".into()), pen: Pen::default(), body }
}

#[test]
fn a_path_reads_back_from_the_file_bit_for_bit() {
    let (mut book, mut h) = plan();
    commit(&mut book, &mut h, vec![add(drawn(0.5))], st(2)).unwrap();
    let text = book.to_json();
    let body = concat!(
        r#""kind":"path","start":[0.30000000000000004,-0.0],"spans":[{"to":[4200.3,1e-9]},{"to":[4200.3,3150.7]},"#,
        r#"{"to":[3300.3,4050.7000002],"center":[3300.3,3150.7],"ccw":true},{"to":[0.30000000000000004,-0.0]}],"#,
        r#""scale":0.5"#
    );
    assert!(text.contains(body), "{text}");
    let back = Book::from_json(&text).unwrap();
    assert_eq!(back, book);
    assert_eq!(back.to_json(), text);
    let item = back.sheet(&SheetId("s".into())).unwrap().item(&ItemId("room".into())).unwrap();
    let Body::Path(got) = &item.body else { panic!("{:?}", item.body) };
    let (start, spans) = room();
    assert_eq!(bits(got.path.start()), bits(start));
    for (a, b) in got.path.spans().zip(&spans) {
        assert_eq!(bits(a.to()), bits(b.to()));
        if let (Span::Arc { center: c, .. }, Span::Arc { center: d, .. }) = (a, b) {
            assert_eq!(bits(c), bits(*d));
        }
    }
}

#[test]
fn a_refused_span_is_named_in_the_file() {
    let (mut book, mut h) = plan();
    commit(&mut book, &mut h, vec![add(drawn(0.5))], st(2)).unwrap();
    let text = book.to_json();
    let refused = |from: &str, to: &str| {
        assert!(text.contains(from), "{from}");
        Book::from_json(&text.replace(from, to)).unwrap_err().to_string()
    };
    let off = refused("4050.7000002", "4050.71");
    assert!(off.ends_with("body.spans[2]: its end is off its circle"), "{off}");
    let none = refused(r#""spans":[{"to":[4200.3,1e-9]},"#, r#""spans":[],"x":["#);
    assert!(none.ends_with("body.spans: a path needs a span"), "{none}");
    let line = refused(r#"{"to":[4200.3,1e-9]}"#, r#"{"to":[0.30000000000000004,0]}"#);
    assert!(line.ends_with("body.spans[0]: no longer than the resolution"), "{line}");
    assert!(Book::from_json(&text.replace(r#","ccw":true"#, "")).unwrap_err().to_string().contains("ccw"));
}

#[test]
fn a_reshaped_path_holds_its_place_in_its_coordinates_and_undo_brings_both_back() {
    let (mut book, mut h) = plan();
    let (sheet, id) = (SheetId("s".into()), ItemId("room".into()));
    let place = Place::translate(Vec2::new(5.0, -2.5));
    let placed = Edit::Place { sheet: sheet.clone(), id: id.clone(), place };
    commit(&mut book, &mut h, vec![add(drawn(0.5)), placed], st(2)).unwrap();
    let before = book.clone();
    let moved = path::Path::new(p(1.0, 1.0), &[Span::Line { to: p(2.0, 3.0) }], Tol::RESOLUTION).unwrap();
    let reshape = Edit::Reshape { sheet: sheet.clone(), id: id.clone(), path: moved.clone() };
    commit(&mut book, &mut h, vec![reshape], st(3)).unwrap();
    let item = book.sheet(&sheet).unwrap().item(&id).unwrap().clone();
    assert_eq!(item.body, Body::Path(Path { path: moved, scale: 0.5 }), "the scale it was drawn at stays");
    assert!(item.place.is_identity());
    assert!(undo(&mut book, &mut h, st(4)));
    let back = book.sheet(&sheet).unwrap().item(&id).unwrap();
    let was = before.sheet(&sheet).unwrap().item(&id).unwrap();
    assert_eq!((&back.body, back.place), (&was.body, place));
    let note = Edit::Add {
        sheet: sheet.clone(),
        id: ItemId("n".into()),
        pen: Pen::default(),
        body: Body::Note(Note { text: "door".into(), at: p(0.0, 0.0), em: 3.0, extent: Vec2::ZERO, sticky: None }),
    };
    let line = path::Path::new(p(0.0, 0.0), &[Span::Line { to: p(1.0, 0.0) }], Tol::RESOLUTION).unwrap();
    let not = Edit::Reshape { sheet, id: ItemId("n".into()), path: line };
    let refused = commit(&mut book, &mut h, vec![note, not], st(5)).unwrap_err();
    assert_eq!(refused, EditError::Invalid("only a drafted path is reshaped"));
}

#[test]
fn an_edit_checks_the_scale() {
    let (mut book, mut h) = plan();
    let refused = commit(&mut book, &mut h, vec![add(drawn(0.0))], st(2)).unwrap_err();
    assert_eq!(refused, EditError::Invalid("scale must be positive"));
}

#[test]
fn a_path_is_drawn_and_hit_along_its_arcs() {
    let (mut book, mut h) = plan();
    commit(&mut book, &mut h, vec![add(drawn(0.5))], st(2)).unwrap();
    let item = book.sheet(&SheetId("s".into())).unwrap().item(&ItemId("room".into())).unwrap();
    let derived = Derived::of(item);
    let Shape::Path { path, .. } = &derived.shape else { panic!("expected an analytic hit shape") };
    let [part] = &derived.parts[..] else { panic!("expected one analytic stroke") };
    let ludwig_sketchbook::paint::Geom::Path { path: drawn, .. } = &part.geom else {
        panic!("expected an analytic stroke")
    };
    assert_eq!(drawn, &path.path);
    let (start, spans) = room();
    assert_eq!((drawn.start(), drawn.end()), (start, start));
    assert_eq!(drawn.spans().collect::<Vec<_>>(), spans);
    assert!(derived.shape.touches(drawn.curves()[2].at(0.37), 0.0));
}

#[test]
fn analytic_pick_and_sweep_follow_the_arc_at_the_old_chords_maximum_error() {
    let (mut book, mut h) = plan();
    let circle = ludwig_plane::curve::Circle::new(p(0.0, 0.0), 25_000.0, Tol::RESOLUTION).unwrap();
    let path = path::Path::from_circle(circle, Tol::RESOLUTION).unwrap();
    let arc = path.curves()[0];
    let exact = arc.at(1.0 / 128.0);
    let chord = arc.at(0.0).lerp(arc.at(1.0 / 64.0), 0.5);
    let Body::Path(body) = drawn(0.01) else { unreachable!() };
    let edit = add(Body::Path(ludwig_sketchbook::model::Path { path, ..body }));
    commit(&mut book, &mut h, vec![edit], st(2)).unwrap();
    let mut item = book.sheet(&SheetId("s".into())).unwrap().item(&ItemId("room".into())).unwrap().clone();
    item.place = Place::from([0.0, 2.0, 8_500_000.0, -7_000_000.0]);
    let shape = Shape::of(&item);
    let tangent = (exact - circle.center()).perp() * (30.0 / circle.radius());
    assert!(shape.touches(item.place.apply(exact), 0.01));
    assert!(!shape.touches(item.place.apply(chord), 0.01));
    let radial = (exact - circle.center()) * (30.0 / circle.radius());
    assert!(shape.erased_by(item.place.apply(exact - radial), item.place.apply(exact + radial), 0.01));
    assert!(shape.erased_by(item.place.apply(exact - tangent), item.place.apply(exact + tangent), 0.01));
}
