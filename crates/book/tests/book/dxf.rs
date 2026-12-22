//! A figure as DXF (D2a): the file holds what a reader of the format needs, a path keeps its arcs and a circle its
//! centre at true size, text is text, what is lost is named, and the bytes are one golden on every target.

use ludwig_book::dxf::dxf;
use ludwig_book::edit::{Edit, History, Stamp, commit};
use ludwig_book::frame::Frame;
use ludwig_book::model::{
    Anchor, Body, Book, Dimension, DimensionKind, Image, ItemId, Note, Number, Path, Place, SheetId, SheetKind, Sticky,
    View,
};
use ludwig_book::pen::{Dash, Pen};
use ludwig_book::{Point2, Vec2};
use ludwig_math::tol::Tol;
use ludwig_plane::curve::Circle;
use ludwig_plane::path::{Path as PlanePath, Span};
use std::collections::{BTreeMap, BTreeSet};

const GOLDEN: &[u8] = include_bytes!("../golden/figure.dxf");
const TOL: Tol = Tol::RESOLUTION;

pub fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

pub fn sid(id: &str) -> SheetId {
    SheetId(id.into())
}

pub fn path(start: Point2, spans: &[Span]) -> Body {
    Body::Path(Path::new(PlanePath::new(start, spans, TOL).unwrap(), 1.0))
}

/// The arched frame: 1200 wide, its sides 1000 high, under an arc of 1200 about the middle of its foot's line.
pub fn arch() -> Body {
    path(
        p(0.0, 0.0),
        &[
            Span::Line { to: p(1200.0, 0.0) },
            Span::Line { to: p(1200.0, 1000.0) },
            Span::Arc { center: p(600.0, 1000.0), to: p(0.0, 1000.0), ccw: true },
            Span::Line { to: p(0.0, 0.0) },
        ],
    )
}

/// A page and a figure with one of everything, the figure shown on the page at 1:20.
pub fn book() -> Book {
    let mut book = Book::new("Frames");
    let (page, figure) = (sid("page"), sid("frame"));
    let view = Anchor::View { view: "plan".into(), frame: Frame::plan(Default::default()) };
    let dashed = Pen { dash: Dash::Dashed, ..Pen::default() };
    let add = |sheet: &SheetId, id: &str, pen, body| Edit::Add {
        sheet: sheet.clone(),
        id: ItemId(id.into()),
        pen,
        layer: None,
        body,
    };
    let hole = PlanePath::from_circle(Circle::new(p(600.0, 1300.0), 80.0, TOL).unwrap(), TOL).unwrap();
    let width = Dimension {
        kind: DimensionKind::Linear(Vec2::new(1.0, 0.0)),
        at: Some(p(600.0, -150.0)),
        number: Number::Plain,
        ..Dimension::new(p(0.0, 0.0), p(1200.0, 0.0), String::new(), 50.0, 5.0)
    };
    let sticky = Note { sticky: Some(Sticky::Mint), ..Note::sized("ask".into(), p(1300.0, 0.0), 40.0, None, None) };
    let edits = vec![
        Edit::AddSheet { id: page.clone(), name: "Page".into(), kind: SheetKind::Paper, anchor: Anchor::PAGE },
        Edit::AddSheet { id: figure.clone(), name: "Frame".into(), kind: SheetKind::Paper, anchor: view },
        add(
            &page,
            "view",
            Pen::default(),
            Body::View(View {
                of: figure.clone(),
                scale: 20.0,
                without: vec![],
                within: None,
                copy: false,
                mirrored: false,
                fit: Default::default(),
            }),
        ),
        add(&figure, "arch", Pen::default(), arch()),
        add(&figure, "axis", dashed, path(p(600.0, -100.0), &[Span::Line { to: p(600.0, 1700.0) }])),
        add(&figure, "hole", Pen::default(), Body::Path(Path::new(hole, 1.0))),
        add(
            &figure,
            "label",
            Pen::default(),
            Body::Note(Note::label("Oak 100 %\n1.2 m²".into(), p(100.0, 600.0), 100.0)),
        ),
        add(&figure, "ask", Pen::default(), Body::Note(sticky)),
        add(&figure, "width", Pen::default(), Body::Dimension(width)),
        add(&figure, "photo", Pen::default(), Body::Image(Image { hash: "0f".repeat(32), w: 4, h: 3 })),
        // The hole is moved and doubled, and the label turned a quarter.
        Edit::Place {
            sheet: figure.clone(),
            id: ItemId("hole".into()),
            place: Place { a: 2.0, b: 0.0, t: Vec2::new(-600.0, -1300.0) },
        },
        Edit::Place { sheet: figure, id: ItemId("label".into()), place: Place { a: 0.0, b: 1.0, t: Vec2::ZERO } },
    ];
    commit(&mut book, &mut History::default(), edits, Stamp { nonce: 1, at_ms: 1 }).unwrap();
    book
}

/// A record of the file: its kind and its groups in order.
pub type Record<'a> = (&'a str, Vec<(u16, &'a str)>);

pub fn records(text: &str) -> Vec<Record<'_>> {
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len() % 2, 0, "a code and a value each");
    let mut out: Vec<Record> = Vec::new();
    for pair in lines.chunks(2) {
        match pair[0].parse().expect("a code") {
            0 => out.push((pair[1], Vec::new())),
            code => out.last_mut().expect("a record first").1.push((code, pair[1])),
        }
    }
    out
}

pub fn all<'a>(record: &Record<'a>, code: u16) -> Vec<&'a str> {
    record.1.iter().filter(|(c, _)| *c == code).map(|(_, v)| *v).collect()
}

pub fn real(record: &Record, code: u16) -> f64 {
    all(record, code)[0].parse().unwrap()
}

/// The figure's file as text: each byte is a character of Windows 1252, which has these at their own numbers.
pub fn text_of(book: &Book) -> String {
    let file = dxf(book, book.sheet(&sid("frame")).unwrap()).unwrap();
    file.bytes.iter().map(|b| char::from(*b)).collect()
}

fn written() -> String {
    text_of(&book())
}

#[test]
fn the_file_holds_what_a_reader_of_the_format_needs() {
    whole(&written());
}

/// Whether a file has all a reader of the format needs, each thing it points to in it.
pub fn whole(text: &str) {
    let records = records(text);
    let sections: Vec<_> = records.iter().filter(|r| r.0 == "SECTION").map(|r| all(r, 2)[0]).collect();
    assert_eq!(sections, ["HEADER", "CLASSES", "TABLES", "BLOCKS", "ENTITIES", "OBJECTS"]);
    assert_eq!(records.last().unwrap().0, "EOF");
    let header = &records[0];
    let set = |name: &str| {
        let at = header.1.iter().position(|g| *g == (9, name)).expect(name);
        header.1[at + 1].1
    };
    assert_eq!((set("$ACADVER"), set("$INSUNITS")), ("AC1015", "4"), "the format of 2000, in millimetres");

    let named =
        |kind: &str| -> BTreeSet<&str> { records.iter().filter(|r| r.0 == kind).flat_map(|r| all(r, 2)).collect() };
    for (kind, needs) in [
        ("LTYPE", &["BYBLOCK", "BYLAYER", "CONTINUOUS"][..]),
        ("LAYER", &["0"]),
        ("STYLE", &["STANDARD"]),
        ("APPID", &["ACAD"]),
        ("DIMSTYLE", &["STANDARD"]),
        ("BLOCK_RECORD", &["*MODEL_SPACE", "*PAPER_SPACE"]),
        ("BLOCK", &["*MODEL_SPACE", "*PAPER_SPACE"]),
        ("DICTIONARY", &[]),
        ("LAYOUT", &[]),
    ] {
        assert!(needs.iter().all(|n| named(kind).contains(n)), "{kind} lacks one of {needs:?}");
    }

    // Every record has a handle of its own below the next one to give, and its owner is in the file.
    let handle = |r: &Record| {
        all(r, if r.0 == "DIMSTYLE" { 105 } else { 5 }).first().map(|h| u64::from_str_radix(h, 16).unwrap())
    };
    let kept: Vec<u64> = records.iter().filter(|r| !["SECTION", "ENDSEC"].contains(&r.0)).filter_map(handle).collect();
    let own: BTreeSet<u64> = kept.iter().copied().collect();
    assert_eq!(own.len(), kept.len(), "no handle twice");
    assert!(own.iter().all(|h| *h < u64::from_str_radix(set("$HANDSEED"), 16).unwrap()));
    for r in &records {
        for owner in all(r, 330) {
            let owner = u64::from_str_radix(owner, 16).unwrap();
            assert!(owner == 0 || own.contains(&owner), "{} is owned by {owner:X}, which is not there", r.0);
        }
    }
    // A dictionary, a layout and a block's record point to what is there; each space has one layout, and the paper a
    // window that stands for all of it.
    let points = |kind: &str, code| -> Vec<u64> {
        let hex = |h: &str| u64::from_str_radix(h, 16).unwrap();
        records.iter().filter(|r| r.0 == kind).flat_map(|r| all(r, code)).map(hex).collect()
    };
    // A block that is no space has no layout.
    let spaces = points("BLOCK_RECORD", 340).into_iter().filter(|h| *h != 0).collect();
    let to = [points("DICTIONARY", 350), spaces, points("LAYOUT", 331)];
    assert_eq!(to.each_ref().map(Vec::len), [4, 2, 1]);
    assert!(to.iter().flatten().all(|h| own.contains(h)), "{to:X?}");
    let windows: Vec<_> = records.iter().filter(|r| r.0 == "VIEWPORT").map(|r| all(r, 69)[0].to_owned()).collect();
    assert_eq!(windows, (1..=windows.len()).map(|n| n.to_string()).collect::<Vec<_>>(), "the whole paper first");
    // What is drawn names only layers, line types and styles that are defined.
    for r in records.iter().filter(|r| all(r, 100).first() == Some(&"AcDbEntity")) {
        assert!(
            all(r, 8).iter().all(|l| named("LAYER").contains(l))
                && all(r, 6).iter().all(|l| named("LTYPE").contains(l))
        );
        assert!(all(r, 7).iter().all(|s| named("STYLE").contains(s)));
    }
}

#[test]
fn a_path_keeps_its_arcs_and_its_size_and_a_circle_its_centre() {
    let text = written();
    let records = records(&text);
    let lines: Vec<_> = records.iter().filter(|r| r.0 == "LWPOLYLINE").collect();
    let arch = lines[0];
    assert_eq!((all(arch, 90), all(arch, 70)), (vec!["4"], vec!["1"]), "four corners, closed");
    assert_eq!((all(arch, 10), all(arch, 20)), (vec!["0", "1200", "1200", "0"], vec!["0", "0", "1000", "1000"]));
    // Half a turn: a bulge of 1, on the corner where the arc starts.
    let at = arch.1.iter().position(|g| g.0 == 42).unwrap();
    assert_eq!((arch.1[at - 2], arch.1[at - 1]), ((10, "1200"), (20, "1000")));
    let bulge = real(arch, 42);
    assert!(all(arch, 42).len() == 1 && (bulge - 1.0).abs() < 1e-15, "{bulge}");

    let axis = lines[1];
    assert_eq!((all(axis, 90), all(axis, 70), all(axis, 6)), (vec!["2"], vec!["0"], vec!["DASHED"]));
    let circles: Vec<_> = records.iter().filter(|r| r.0 == "CIRCLE").collect();
    assert_eq!(
        (circles.len(), real(circles[0], 10), real(circles[0], 20), real(circles[0], 40)),
        (1, 600.0, 1300.0, 160.0)
    );
}

/// Any arc comes back from its two ends and its bulge: the same centre and radius, turning the same way.
#[test]
fn an_arc_comes_back_from_its_bulge() {
    let c = p(8_000.0, -3_000.0);
    for degrees in [1.0_f64, 45.0, 90.0, 179.0, 200.0, 300.0, 350.0] {
        for ccw in [true, false] {
            let turn = degrees.to_radians() * if ccw { 1.0 } else { -1.0 };
            let (from, to) = (c + Vec2::new(500.0, 0.0), c + Vec2::new(turn.cos(), turn.sin()) * 500.0);
            let mut book = book();
            let add = Edit::Add {
                sheet: sid("frame"),
                id: ItemId("arc".into()),
                pen: Pen::default(),
                layer: None,
                body: path(from, &[Span::Arc { center: c, to, ccw }]),
            };
            commit(&mut book, &mut History::default(), vec![add], Stamp { nonce: 2, at_ms: 2 }).unwrap();
            let text = text_of(&book);
            let records = records(&text);
            let arc = records.iter().rfind(|r| r.0 == "LWPOLYLINE").unwrap();
            let [a, b] = [0, 1].map(|i| p(all(arc, 10)[i].parse().unwrap(), all(arc, 20)[i].parse().unwrap()));
            let bulge = real(arc, 42);
            // The centre lies (1 - b²) / 4b of the chord to the left of its middle.
            let chord = b - a;
            let centre = a.midpoint(b) + Vec2::new(-chord.y, chord.x) * ((1.0 - bulge * bulge) / (4.0 * bulge));
            assert!(
                centre.distance(c) < 1e-6 && (centre.distance(a) - 500.0).abs() < 1e-6,
                "{degrees} {ccw}: {centre:?}"
            );
            assert_eq!(bulge > 0.0, ccw);
        }
    }
}

#[test]
fn text_is_text_at_its_height_and_what_is_lost_is_named() {
    let book = book();
    let out = dxf(&book, book.sheet(&sid("frame")).unwrap()).unwrap();
    let text = text_of(&book);
    let records = records(&text);
    let texts: Vec<_> = records.iter().filter(|r| r.0 == "TEXT").collect();
    let said: Vec<_> = texts.iter().map(|t| all(t, 1)[0]).collect();
    assert_eq!(said, ["Oak 100 %", "1.2 m²", "ask", "1200"]);
    let first = texts[0];
    assert_eq!((real(first, 40), real(first, 50)), (70.0, 90.0), "the capitals' height, and a quarter turn");
    // The label's first base line starts 15 in and 115 down from (100, 600), then turns about the origin.
    assert!((real(first, 10) + 485.0).abs() < 1e-9 && (real(first, 20) - 115.0).abs() < 1e-9, "{first:?}");

    let mut lost: BTreeMap<&str, &str> = BTreeMap::new();
    for (id, what) in &out.lost {
        assert!(lost.insert(&id.0, what).is_none());
    }
    let want = [
        ("ask", "the paper of a sticky note"),
        ("photo", "a picture"),
        ("width", "a dimension, kept as its lines and its number"),
    ];
    assert_eq!(lost, want.into());
}

#[test]
fn a_sign_outside_the_file_s_set_is_written_by_its_number_or_as_its_plain_mark() {
    for (typed, kept) in [
        ("Ø20 ±0.5 90° café", "Ø20 ±0.5 90° café"),
        ("10\u{2009}000, 12′30″", "10 000, 12'30\""),
        ("Ω ≥ 5", "\\U+03A9 \\U+2265 5"),
        ("100 % oak", "100 % oak"),
        ("a%%c ^", "a%%%%%%c ^ "),
    ] {
        let mut book = book();
        let note = Body::Note(Note::label(typed.into(), Point2::ORIGIN, 50.0));
        let add =
            Edit::Add { sheet: sid("frame"), id: ItemId("sign".into()), pen: Pen::default(), layer: None, body: note };
        commit(&mut book, &mut History::default(), vec![add], Stamp { nonce: 2, at_ms: 2 }).unwrap();
        let text = text_of(&book);
        assert_eq!(all(records(&text).iter().rfind(|r| r.0 == "TEXT").unwrap(), 1), [kept]);
    }
}

#[test]
fn the_file_is_one_golden_on_every_target() {
    let book = book();
    let file = dxf(&book, book.sheet(&sid("frame")).unwrap()).unwrap().bytes;
    if std::env::var_os("LUDWIG_GOLDEN").is_some_and(|v| v == "write") {
        std::fs::write(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/figure.dxf"), &file)
            .unwrap();
        return;
    }
    assert!(file == GOLDEN, "the DXF drifted:\n got {}", written());
}
