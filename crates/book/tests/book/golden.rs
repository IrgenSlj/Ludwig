//! The wire forms pinned byte for byte. A book written today must read back equal and write the same bytes, so a
//! saved file and the merge tie-break (which compares written JSON) never drift by accident. `LUDWIG_GOLDEN=write cargo test -p ludwig-book golden::` rewrites the files after a
//! deliberate change. The files are compiled in, so the pins hold on wasm too (where no directory is open).

use ludwig_book::frame::Frame;
use ludwig_book::hatch::Pattern;
use ludwig_book::model::*;
use ludwig_book::off::Mark;
use ludwig_book::order::OrderKey;
use ludwig_book::paper::Stock;
use ludwig_book::view::Home;
use ludwig_book::{Point2, Point3, Vec2, Vec3};

const BOOK: &str = include_str!("../golden/book.json");
/// The same book as written before the media were renamed (2026-12-12): never rewritten.
const BOOK_BEFORE_MEDIA: &str = include_str!("../golden/book-before-media.json");

fn golden(name: &str, want: &str, text: &str) {
    if std::env::var_os("LUDWIG_GOLDEN").is_some_and(|v| v == "write") {
        std::fs::write(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden").join(name), text).unwrap();
        return;
    }
    assert!(text == want, "{name} drifted:\n got {text}\nwant {want}");
}

fn meta(id: &str, order: &str) -> Meta {
    Meta {
        id: id.into(),
        version: 3,
        nonce: 4_000_000_000,
        deleted: false,
        order: OrderKey::parse(order).unwrap(),
        at_ms: 1_765_000_000_123,
    }
}

fn item(id: &str, order: &str, body: Body) -> Item {
    Item {
        meta: meta(id, order),
        medium: Medium::Pencil,
        size: Size::MEDIUM,
        dash: Dash::Solid,
        colour: None,
        opacity: Opacity::FULL,
        outline: Outline::None,
        light: None,
        burn: None,
        rubs: false,
        on: None,
        tied: None,
        high: None,
        mark: Mark::default(),
        stood: false,
        veil: None,
        place: Place::IDENTITY,
        body,
    }
}

fn head(id: &str, order: &str, kind: SheetKind, anchor: Anchor) -> SheetHead {
    SheetHead {
        meta: meta(id, order),
        name: format!("Sheet {id}"),
        kind,
        anchor,
        paper: None,
        veil: DEFAULT_VEIL,
        edge: Edge::Cut,
        rect: None,
        home: None,
        hidden: false,
        without: Vec::new(),
        was: Vec::new(),
        solids: Vec::new(),
        apart: false,
        folder: None,
        locked: false,
        opacity: 1.0,
        title: None,
        print: None,
        legend: false,
        lists: Vec::new(),
        hung: Vec::new(),
        below: 1.0,
        sun: USUAL_SUN,
        family: None,
        shows: None,
        stands: None,
    }
}

fn s(x: f64, y: f64, p: f64, tilt: f64, t: f64) -> Sample {
    Sample { at: Point2::new(x, y), pressure: p, tilt_deg: tilt, t_ms: t, toward_deg: 0.0 }
}

/// One of every choice the format holds, with awkward numbers and text.
fn book() -> Book {
    let p = Point2::new;
    let v = Vec2::new;
    let stroke = |pressure, guide| {
        Body::Stroke(Stroke {
            pressure,
            scale: 0.25,
            samples: vec![s(0.0, -0.0, 0.5, 0.0, 0.0), s(0.1, 1e-7, 1.0, 12.5, 16.666666666666668)],
            guide,
            turns: Vec::new(),
            edge_ink: None,
            stabilization: None,
            began: None,
            kept: Vec::new(),
        })
    };
    let mut items = vec![
        item("a", "1", stroke(Pressure::Device, Guide::Hand)),
        item("b", "2", stroke(Pressure::Simulated, Guide::Ruler { a: p(1e21, 2.0), b: p(-3.5, 4.25) })),
        item("c", "3", stroke(Pressure::Device, Guide::Compass { centre: p(5e-324, 0.3), radius: 15.0 })),
        item(
            "d",
            "4",
            stroke(
                Pressure::Device,
                Guide::Template {
                    hole: Hole::Ellipse,
                    centre: p(1.0, 2.0),
                    axis: v(0.6, 0.8),
                    size: v(12.0, 6.928203230275509),
                },
            ),
        ),
        item(
            "e",
            "5",
            stroke(
                Pressure::Device,
                Guide::Template { hole: Hole::Square, centre: p(0.0, 0.0), axis: v(1.0, 0.0), size: v(5.0, 5.0) },
            ),
        ),
        item(
            "f",
            "6",
            Body::Line(Line {
                vertices: vec![p(0.0, 0.0), p(10.0, 0.0), p(10.0, 1.7976931348623157e308)],
                closed: true,
                scale: 1.0,
            }),
        ),
        Item {
            opacity: Opacity::new(0.4).unwrap(),
            ..item("g", "7", Body::Line(Line { vertices: vec![p(0.0, 0.0), p(2.0, 2.0)], closed: false, scale: 0.5 }))
        },
        Item {
            outline: Outline::Ink(Some(Colour(0x2b_4c8c))),
            light: None,
            burn: None,
            rubs: false,
            ..item(
                "h",
                "8",
                Body::Hatch(Hatch {
                    fill: Fill::Pattern(Pattern::Cross),
                    boundary: vec![p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0)],
                    holes: vec![vec![p(1.0, 1.0), p(2.0, 1.0), p(2.0, 2.0)]],
                    spans: vec![],
                    scale: 0.125,
                }),
            )
        },
        Item {
            outline: Outline::Ink(None),
            light: None,
            burn: None,
            rubs: false,
            ..item(
                "i",
                "9",
                Body::Hatch(Hatch {
                    fill: Fill::Pattern(Pattern::Solid),
                    boundary: vec![p(0.0, 0.0), p(1.0, 0.0), p(1.0, 1.0)],
                    holes: vec![],
                    spans: vec![],
                    scale: 2.0,
                }),
            )
        },
        item(
            "j",
            "A",
            Body::Note(Note {
                text: "Quote \" slash \\ line\nTab\t bell \u{7} é ∅ 🙂 </script>".into(),
                at: p(3.0, 4.0),
                em: 4.5,
                extent: v(40.0, 6.0),
                sticky: Some(Sticky::Mint),
                lettered: false,
                typed: false,
            }),
        ),
        item(
            "k",
            "B",
            Body::Note(Note {
                text: String::new(),
                at: p(0.0, 0.0),
                em: 1.0,
                extent: v(1.0, 1.0),
                sticky: None,
                lettered: false,
                typed: false,
            }),
        ),
    ];
    let styled = &mut items[6];
    styled.medium = Medium::Pen;
    styled.size = Size::BOLD;
    styled.dash = Dash::DashDot;
    styled.colour = Some(Colour(0x2b_4c8c));
    styled.place = Place { a: 0.8, b: -0.6, t: v(12.0, -7.5) };
    let gone = &mut items[1];
    gone.meta.deleted = true;
    gone.meta.version = 9;
    gone.medium = Medium::Marker;
    gone.size = Size::FINE;
    gone.dash = Dash::Dotted;

    let mut page = head("p1", "1", SheetKind::Paper, Anchor::Page { scale: Some(50.0) });
    page.paper = Some(Stock::Satin);
    page.rect = Some(Rect { min: p(0.0, -297.0), max: p(210.0, 0.0) });
    page.home = Some(Home { centre: p(105.0, -148.5), mm_per_unit: 1.0, turn: v(0.6, 0.8) });
    page.locked = true;
    let mut trace = head(
        "p2",
        "2",
        SheetKind::Trace,
        Anchor::View { view: "plan".into(), frame: Frame::plan(Point3::new(1.0, 2.0, 3.0)) },
    );
    trace.veil = 0.3;
    trace.edge = Edge::Torn;
    trace.hidden = true;
    trace.home = Some(Home { centre: p(0.0, 0.0), mm_per_unit: 0.02, turn: v(1.0, 0.0) });
    let camera = Frame::Camera {
        eye: Point3::new(0.0, -5000.0, 1600.0),
        forward: Vec3::new(0.0, 1.0, 0.0),
        up: Vec3::new(0.0, 0.0, 1.0),
        half_height: 0.41421356237309503,
        shift: 0.0,
    };
    let mut taped = head("p3", "3", SheetKind::Trace, Anchor::View { view: "camera 1".into(), frame: camera });
    taped.edge = Edge::Taped;
    taped.paper = Some(Stock::Detail);
    let sheets = vec![
        Sheet { head: page, items },
        Sheet { head: trace, items: vec![] },
        Sheet { head: taped, items: vec![] },
        Sheet {
            head: head("p4", "4", SheetKind::Paper, Anchor::DrawingSheet { sheet: "A-101".into() }),
            items: vec![],
        },
        Sheet {
            head: head("p5", "5", SheetKind::Paper, Anchor::Table { table: "doors".into(), cells: "B2:C4".into() }),
            items: vec![],
        },
        Sheet { head: head("p6", "6", SheetKind::Paper, Anchor::PAGE), items: vec![] },
    ];
    Book {
        format: FORMAT.into(),
        project: "golden ✓".into(),
        strokes: Strokes::Listed,
        sheets,
        parts: Vec::new(),
        part_types: Vec::new(),
        materials: Vec::new(),
        layers: Vec::new(),
        prints: Vec::new(),
        eyes: Vec::new(),
        levels: Vec::new(),
        line_types: Vec::new(),
        grids: Vec::new(),
        recipes: Vec::new(),
        uses: Vec::new(),
    }
}

/// An older file keeps its lists and is the same to the byte; a new book has steps, which say the same in less.
#[test]
fn strokes_are_written_in_steps_where_the_book_says_so() {
    let listed = book();
    let steps = Book { strokes: Strokes::Steps, ..book() };
    let text = steps.to_json();
    assert!(text.contains(r#""strokes":"steps""#) && text.contains(r#""samples":{"x":["#));
    assert!(!listed.to_json().contains(r#""strokes""#));
    let back = Book::from_json(&text).unwrap();
    assert_eq!(back.to_json(), text);
    let same = Book { strokes: Strokes::Listed, ..back };
    assert_eq!(same, Book::from_json(&listed.to_json()).unwrap());
    assert_eq!(Book::new("new").strokes, Strokes::Steps);
    // A copy of an older one has steps, and what was saved beside the book stays as it was.
    assert_eq!(ludwig_book::format::in_steps(&listed.to_json()).unwrap(), text);
    assert_eq!(ludwig_book::format::in_steps(&text).unwrap(), text);
}

#[test]
fn a_book_writes_its_pinned_bytes_and_reads_back_equal() {
    let b = book();
    let text = b.to_json();
    golden("book.json", BOOK, &text);
    let back = Book::from_json(&text).unwrap();
    assert_eq!(back, b);
    assert_eq!(back.to_json(), text);
}

#[test]
fn a_book_from_before_the_media_were_renamed_reads_as_the_same_book() {
    assert_ne!(BOOK_BEFORE_MEDIA, BOOK);
    let old = Book::from_json(BOOK_BEFORE_MEDIA).unwrap();
    // It is also from before a mark had an opacity or a hatch an outline: every mark reads as full, no hatch outlined.
    let mut want = book();
    for i in want.sheets.iter_mut().flat_map(|s| s.items.iter_mut()) {
        (i.opacity, i.outline) = (Opacity::FULL, Outline::None);
    }
    assert_eq!(old, want);
    let full = BOOK
        .replace(r#""opacity":0.4,"#, "")
        .replace(r##""outline":"#2b4c8c","##, "")
        .replace(r#""outline":"medium","#, "");
    assert_eq!(old.to_json(), full, "written back under the current names");
}
