//! What is drawn on the views of the building, in its place in the model (V153, VC2).

use crate::copies::figure;
use crate::views::{iid, p, sid, st};
use ludwig_book::edit::{Edit, History, commit};
use ludwig_book::figures::{bytes, pieces};
use ludwig_book::frame::Frame;
use ludwig_book::layer::{LayerDef, LayerId};
use ludwig_book::model::{Anchor, Body, Book, Path, SheetKind, View};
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
    let told = bytes(&book);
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
