//! What is drawn on the views of the building, in its place in the model (V153, VC2).

use crate::common::p;
use crate::copies::figure;
use crate::parts::{frame, pid};
use crate::views::{iid, sid, st};
use ludwig_book::edit::{Edit, History, commit};
use ludwig_book::figures::{loose, painted, pieces, reach};
use ludwig_book::frame::Frame;
use ludwig_book::hatch::Pattern;
use ludwig_book::layer::{LayerDef, LayerId};
use ludwig_book::model::{Anchor, Body, Book, Definition, Fill, Hatch, Note, Path, SheetKind, View};
use ludwig_book::part::How;
use ludwig_book::pen::{Colour, Dash, Pen};
use ludwig_book::{Point3, Vec3};
use ludwig_math::tol::Tol;
use ludwig_plane::path::{self, Span};

fn straight(a: (f64, f64), b: (f64, f64)) -> Body {
    let path = path::Path::new(p(a.0, a.1), &[Span::Line { to: p(b.0, b.1) }], Tol::RESOLUTION).unwrap();
    Body::Path(Path::new(path, 1.0))
}

fn on(sheet: &str, id: &str, pen: Pen, body: Body) -> Edit {
    Edit::Add { sheet: sid(sheet), id: iid(id), pen, layer: None, body }
}

fn with(mut edits: Vec<Edit>) -> Book {
    let (mut book, mut h) = (Book::new("Drawn"), History::default());
    let front = Frame::Plane {
        origin: Point3::new(100.0, 0.0, 50.0),
        u: Vec3::new(0.0, 1.0, 0.0),
        v: Vec3::new(0.0, 0.0, 1.0),
    };
    let sheet = |id: &str, anchor| Edit::AddSheet { id: sid(id), name: id.into(), kind: SheetKind::Paper, anchor };
    edits.insert(0, sheet("page", Anchor::PAGE));
    edits.insert(0, sheet("side", Anchor::View { view: "side".into(), frame: front }));
    commit(&mut book, &mut h, edits, st(1)).unwrap();
    book
}

#[test]
fn a_line_lies_on_the_plane_of_its_figure_in_its_colour_and_none_is_from_a_page() {
    let red = Pen { colour: Some(Colour(0xc0_2010)), ..Pen::default() };
    let line = || straight((10.0, 20.0), (30.0, 20.0));
    let book = with(vec![on("side", "a", red, line()), on("page", "b", red, line())]);
    let all = pieces(&book);
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].ends, [Point3::new(100.0, 10.0, 70.0), Point3::new(100.0, 30.0, 70.0)]);
    assert_eq!(all[0].colour.0 >> 8, 0xc0_2010);
    let told = &painted(&book, true).bytes()[4..];
    assert_eq!((told.len(), &told[12..15]), (32, &[0xc0, 0x20, 0x10][..]));
    assert_eq!(f32::from_le_bytes(told[20..24].try_into().unwrap()), 30.0);
}

#[test]
fn dashes_have_their_gaps_and_a_hidden_layer_nothing() {
    let line = || straight((0.0, 0.0), (1000.0, 0.0));
    let long = |book: &Book| -> f64 { pieces(book).iter().map(|q| (q.ends[1] - q.ends[0]).length()).sum() };
    let dashed = with(vec![on("side", "a", Pen { dash: Dash::Dashed, ..Pen::default() }, line())]);
    assert!(pieces(&dashed).len() > 2 && (200.0..900.0).contains(&long(&dashed)), "{}", long(&dashed));
    let layer = |hidden| Edit::AddLayer {
        id: LayerId("grid".into()),
        def: LayerDef { hidden, ..LayerDef::new("Grid".into()) },
    };
    let laid = |hidden| {
        let add = Edit::Add {
            sheet: sid("side"),
            id: iid("a"),
            pen: Pen::default(),
            layer: Some(LayerId("grid".into())),
            body: line(),
        };
        with(vec![layer(hidden), add])
    };
    assert_eq!((long(&laid(false)), pieces(&laid(true)).len()), (1000.0, 0));
}

/// A dot is seen in 3D too, as a short stroke, and the pattern is wide enough to tell from a whole line (V240).
#[test]
fn dots_are_seen_in_3d() {
    let line = |x: f64| straight((0.0, 0.0), (x, 0.0));
    let runs = |dash, x| -> Vec<f64> {
        let book = with(vec![on("side", "a", Pen { dash, ..Pen::default() }, line(x))]);
        pieces(&book).iter().map(|q| (q.ends[1] - q.ends[0]).length()).collect()
    };
    let mixed = runs(Dash::DashDot, 1000.0);
    assert!(mixed.len() > 4 && (mixed[0] / mixed[1] - 8.0).abs() < 1e-6, "a dash, then a dot: {mixed:?}");
    let dots = runs(Dash::Dotted, 1000.0);
    assert!(dots.len() > 4 && dots.iter().all(|d| (d - mixed[1]).abs() < 1e-6), "{dots:?}");
    // A short line is broken as well.
    assert!(runs(Dash::Dashed, 4.0 * mixed[1]).len() > 1);
}

/// A block is seen where its copies lie, and stands nowhere itself.
#[test]
fn a_block_stands_where_it_is_copied() {
    let block = Edit::AddSheet { id: sid("b"), name: "Block".into(), kind: SheetKind::Paper, anchor: figure("b") };
    let book = with(vec![
        block,
        on("b", "in", Pen::default(), straight((0.0, 5.0), (50.0, 5.0))),
        on("side", "copy", Pen::default(), Body::View(View::copy(sid("b")))),
    ]);
    let ends: Vec<_> = pieces(&book).iter().map(|q| q.ends).collect();
    assert_eq!(ends, [[Point3::new(100.0, 0.0, 55.0), Point3::new(100.0, 50.0, 55.0)]]);
}

/// What a view of 3D brings into sight when it shows everything (2.32): the box of each thing it paints, and of nothing else.
#[test]
fn all_that_is_painted_has_a_box_to_be_brought_into_sight() {
    let (line, far) = (straight((40.0, 0.0), (90.0, 30.0)), straight((0.0, 900.0), (10.0, 900.0)));
    let away = LayerDef { hidden: true, ..LayerDef::new("Away".into()) };
    let mut book = with(vec![
        Edit::AddLayer { id: LayerId("away".into()), def: away },
        on("side", "line", Pen::default(), line),
        Edit::Add {
            sheet: sid("side"),
            id: iid("far"),
            pen: Pen::default(),
            layer: Some(LayerId("away".into())),
            body: far,
        },
    ]);
    let line = [Point3::new(100.0, 40.0, 50.0), Point3::new(100.0, 90.0, 80.0)];
    assert_eq!(
        (reach(&book, false), reach(&book, true)),
        (vec![line], vec![line]),
        "a hidden layer counts for nothing"
    );
    let hides = Edit::SheetState { sheet: sid("side"), hidden: true, locked: false, opacity: 1.0 };
    commit(&mut book, &mut History::default(), vec![hides], st(9)).unwrap();
    assert!(reach(&book, false).is_empty(), "nor a hidden drawing, where 3D paints it not");
}

/// The lines that make no solid are in the model without the switch: 3D and the drawing show one model (V227).
#[test]
fn a_line_that_makes_no_solid_is_loose_and_an_outline_is_not() {
    let square = |x: f64| {
        let to = [(x + 10.0, 0.0), (x + 10.0, 10.0), (x, 10.0), (x, 0.0)].map(|(x, y)| Span::Line { to: p(x, y) });
        Body::Path(Path::new(path::Path::new(p(x, 0.0), &to, Tol::RESOLUTION).unwrap(), 1.0))
    };
    let def = Definition { of: sid("side"), outline: iid("post"), holes: Vec::new(), how: How::Depth(50.0), ..frame() };
    let part = Edit::AddPart { id: pid("p"), def };
    let mut edits = vec![
        on("side", "post", Pen::default(), square(0.0)),
        on("side", "line", Pen::default(), straight((40.0, 0.0), (90.0, 0.0))),
        part,
    ];
    let book = with(edits.clone());
    assert_eq!((pieces(&book).len(), loose(&book).len()), (5, 1));
    assert_eq!(loose(&book)[0].ends, [Point3::new(100.0, 40.0, 50.0), Point3::new(100.0, 90.0, 50.0)]);
    // Off with the solid, its outline is a line as any other.
    edits.push(Edit::DeletePart { id: pid("p") });
    assert_eq!(loose(&with(edits.clone())).len(), 5);
    // A sheet that is hidden shows none.
    edits.push(Edit::SheetState { sheet: sid("side"), hidden: true, locked: false, opacity: 1.0 });
    assert_eq!(loose(&with(edits)).len(), 0);
}

/// A filled area is there in triangles in its colour, those of one plane together, and a hatch by its lines (2.33).
#[test]
fn a_filled_area_lies_on_its_plane_and_hides_no_line() {
    let area = |x: f64, pattern| {
        let boundary = vec![p(x, 0.0), p(x + 100.0, 0.0), p(x + 100.0, 100.0), p(x, 100.0)];
        let holes = vec![vec![p(x + 25.0, 25.0), p(x + 75.0, 25.0), p(x + 75.0, 75.0), p(x + 25.0, 75.0)]];
        Body::Hatch(Hatch { fill: Fill::Pattern(pattern), boundary, holes, spans: vec![], scale: 1.0 })
    };
    let red = Pen { colour: Some(Colour(0xc0_2010)), ..Pen::default() };
    let book = with(vec![
        on("side", "a", red, area(0.0, Pattern::Solid)),
        on("side", "b", red, area(200.0, Pattern::Solid)),
        on("side", "c", red, area(400.0, Pattern::Lines45)),
        on("page", "d", red, area(0.0, Pattern::Solid)),
    ]);
    let shown = painted(&book, false);
    assert_eq!((shown.areas.len(), shown.pieces.len() > 10), (1, true), "one plane, and the lines of the third");
    let faces = &shown.areas[0].1;
    let size = |[a, b, c]: [Point3; 3]| (b - a).cross(c - a).length() / 2.0;
    assert_eq!(faces.iter().map(|f| size(f.corners)).sum::<f64>(), 2.0 * 7500.0, "with its hole");
    assert!(faces.iter().all(|f| f.colour.0 >> 8 == 0xc0_2010 && f.corners.iter().all(|q| q.x == 100.0)));
    let bytes = shown.bytes();
    let number = |i: usize| u32::from_le_bytes(bytes[4 * i..4 * i + 4].try_into().unwrap()) as usize;
    assert_eq!((number(0), number(1)), (1, 3 * faces.len()));
    assert_eq!(bytes.len(), 8 + 16 * (3 * faces.len() + 2 * shown.pieces.len()));
}

/// A text in the hand's font stays in the box that it has on the page; one with a sign that the lettering lacks is its box.
#[test]
fn a_text_has_its_letters_inside_its_box() {
    let ends = |text: &str| {
        let note = Note::sized(text.into(), p(0.0, 200.0), 50.0, Some(2.0), None);
        let corners = note.corners();
        let book = with(vec![on("side", "a", Pen::default(), Body::Note(note))]);
        (loose(&book), corners)
    };
    let (pieces, corners) = ends("Wide hall");
    assert!(pieces.len() > 20);
    for q in pieces.iter().flat_map(|piece| piece.ends) {
        let (along, up) = (q.y, q.z - 50.0);
        assert!(along >= corners[0].x - 1e-6 && along <= corners[1].x + 1e-6, "{q:?} in {corners:?}");
        assert!(up <= corners[0].y + 1e-6 && up >= corners[2].y - 1e-6, "{q:?} in {corners:?}");
    }
    assert_eq!(ends("\u{1f642}").0.len(), 4);
}
