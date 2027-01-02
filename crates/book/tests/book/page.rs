//! The issued page (M14, 14.1–14.2): a sheet of paper laid out in mm from its top left, y down, with every line,
//! arc and circle kept exact, a dimension's number in the lettering, and what a page cannot carry named; then
//! saved as SVG one user unit to the mm, read back bit for bit.

use crate::common::p;
use ludwig_book::edit::{Edit, History, Stamp, commit};
use ludwig_book::frame::Frame;
use ludwig_book::model::{
    Anchor, Body, Book, Dimension, DimensionKind, Edge, ItemId, Line, Note, Number, Path, Pen, Place, Rect, SheetId,
    SheetKind,
};
use ludwig_book::page::pdf::{self, PT, pdf};
use ludwig_book::page::svg::{num, pieces, svg};
use ludwig_book::page::{Ink, Page, Unpaged};
use ludwig_book::paint;
use ludwig_book::pen::Dash;
use ludwig_book::{Point2, Point3, Vec2};
use ludwig_math::tol::Tol;
use ludwig_plane::curve::{Circle, Curve, Way};
use ludwig_plane::letter;
use ludwig_plane::path::{self, Span};

const SHEET: &str = "s";

/// A book with one sheet on `anchor`, lying on `rect`, with `items` on it, each placed by its `Place`.
fn book(anchor: Anchor, rect: Option<Rect>, items: Vec<(&str, Pen, Body, Place)>) -> Book {
    let mut book = Book::new("Issued");
    let mut h = History::default();
    let sheet = SheetId(SHEET.into());
    let mut edits = vec![
        Edit::AddSheet { id: sheet.clone(), name: "Plan".into(), kind: SheetKind::Paper, anchor },
        Edit::StyleSheet { sheet: sheet.clone(), paper: None, veil: 0.0, edge: Edge::Cut, rect },
    ];
    for (id, pen, body, place) in items {
        let id = ItemId(id.into());
        edits.push(Edit::Add { sheet: sheet.clone(), id: id.clone(), pen, layer: None, body });
        edits.push(Edit::Place { sheet: sheet.clone(), id, place });
    }
    commit(&mut book, &mut h, edits, Stamp { nonce: 1, at_ms: 1_797_000_000_000 }).unwrap();
    book
}

fn page(book: &Book) -> Result<Page, Unpaged> {
    Page::of(book, book.sheet(&SheetId(SHEET.into())).unwrap())
}

fn path(start: Point2, spans: &[Span]) -> Body {
    Body::Path(Path::new(path::Path::new(start, spans, Tol::RESOLUTION).unwrap(), 0.25))
}

fn circle(c: Point2, r: f64) -> Body {
    let circle = Circle::new(c, r, Tol::RESOLUTION).unwrap();
    Body::Path(Path::new(path::Path::from_circle(circle, Tol::RESOLUTION).unwrap(), 0.25))
}

fn rect(min: Point2, size: Vec2) -> Option<Rect> {
    Some(Rect { min, max: min + size })
}

const A4: Vec2 = Vec2 { x: 210.0, y: 297.0 };

fn stroke(ink: &Ink) -> Option<(&path::Path, f64, &[f64])> {
    match ink {
        Ink::Stroke { path, width, dash } => Some((path, *width, dash.as_slice())),
        _ => None,
    }
}

fn strokes(page: &Page) -> Vec<(&path::Path, f64, &[f64])> {
    page.marks.iter().filter_map(|m| stroke(&m.ink)).collect()
}

#[test]
fn on_an_a4_at_1_50_a_1000_mm_model_line_is_20_mm_on_the_page() {
    let (a, b) = (p(20.0, 250.0), p(40.0, 250.0));
    let anchor = Anchor::Page { scale: Some(50.0) };
    assert_eq!(anchor.measure(a, b), Some(1_000.0));
    let moved = Place::translate(Vec2::new(5.0, -10.0));
    let items = vec![
        ("line", Pen::default(), path(a, &[Span::Line { to: b }]), Place::IDENTITY),
        ("moved", Pen::default(), path(a, &[Span::Line { to: b }]), moved),
    ];
    let page = page(&book(anchor, rect(p(0.0, 0.0), A4), items)).unwrap();
    assert_eq!((page.size, page.scale, page.left_out.len()), (A4, Some(50.0), 0));
    let s = strokes(&page);
    assert_eq!(s.len(), 2);
    assert_eq!((s[0].0.start(), s[0].0.end()), (p(20.0, 47.0), p(40.0, 47.0)), "from the top left, y down");
    assert_eq!(s[0].0.curves()[0].length(), 20.0);
    assert_eq!((s[1].0.start(), s[1].0.end()), (p(25.0, 57.0), p(45.0, 57.0)), "placed, then laid out");
    let pen = paint::path(&Path::new(s[0].0.clone(), 0.25), Pen::default(), Place::IDENTITY);
    let ludwig_book::paint::Geom::Path { width, .. } = pen.geom else { unreachable!() };
    assert_eq!((s[0].1, s[0].2, page.marks[0].colour), (width, &[][..], pen.colour), "the pen as the sheet shows it");
}

#[test]
fn an_arc_keeps_its_centre_and_radius_and_turns_the_other_way_and_a_circle_stays_one() {
    let c = p(100.0, 200.0);
    let quarter = path(p(130.0, 200.0), &[Span::Arc { center: c, to: p(100.0, 230.0), ccw: true }]);
    let items = vec![
        ("arc", Pen::default(), quarter, Place::IDENTITY),
        ("circle", Pen::default(), circle(p(50.0, 50.0), 10.0), Place::IDENTITY),
    ];
    let page = page(&book(Anchor::Page { scale: Some(50.0) }, rect(p(0.0, 0.0), A4), items)).unwrap();
    let s = strokes(&page);
    let Curve::Arc(arc) = s[0].0.curves()[0] else { panic!("an arc stays an arc") };
    assert_eq!(
        (arc.center(), arc.radius(), arc.start(), arc.end()),
        (p(100.0, 97.0), 30.0, p(130.0, 97.0), p(100.0, 67.0))
    );
    assert!(!arc.ccw(), "counter-clockwise on the sheet, so clockwise in y-down numbers: the same turn on paper");
    let mid = arc.at(0.5);
    let k = 30.0 * std::f64::consts::FRAC_1_SQRT_2;
    assert!(mid.distance(p(100.0 + k, 97.0 - k)) < 1e-12, "through the sheet arc's own middle, flipped: {mid:?}");
    let round = s[1].0.circle().expect("a circle stays a circle");
    assert_eq!((round.center(), round.radius()), (p(50.0, 247.0), 10.0));
}

#[test]
fn eight_and_a_half_km_out_as_at_home() {
    let items = |o: Vec2| {
        vec![
            (
                "line",
                Pen::default(),
                path(p(20.0, 250.0) + o, &[Span::Line { to: p(40.0, 250.0) + o }]),
                Place::IDENTITY,
            ),
            (
                "arc",
                Pen::default(),
                path(
                    p(130.0, 200.0) + o,
                    &[Span::Arc { center: p(100.0, 200.0) + o, to: p(100.0, 230.0) + o, ccw: true }],
                ),
                Place::IDENTITY,
            ),
            ("circle", Pen::default(), circle(p(50.0, 50.0) + o, 10.0), Place::IDENTITY),
        ]
    };
    let anchor = Anchor::Page { scale: Some(50.0) };
    let home = page(&book(anchor.clone(), rect(p(0.0, 0.0), A4), items(Vec2::ZERO))).unwrap();
    let far = Vec2::new(8_500_000.0, -8_500_000.0);
    let away = page(&book(anchor, rect(p(0.0, 0.0) + far, A4), items(far))).unwrap();
    assert_eq!(away, home);
}

#[test]
fn a_dimension_number_is_the_lettering_s_strokes_and_a_note_in_the_hand_is_left_out_and_named() {
    let d = Dimension {
        kind: DimensionKind::Linear(Vec2::new(1.0, 0.0)),
        at: Some(p(30.0, 140.0)),
        number: Number::Plain,
        ..Dimension::new(p(20.0, 150.0), p(60.0, 150.0), "?".into(), 3.5, 0.25)
    };
    let note = Note::sized("North".into(), p(20.0, 100.0), 5.0, None, None);
    let items = vec![
        ("d", Pen::default(), Body::Dimension(d), Place::IDENTITY),
        ("n", Pen::default(), Body::Note(note), Place::IDENTITY),
    ];
    let page = page(&book(Anchor::Page { scale: Some(50.0) }, rect(p(0.0, 0.0), A4), items)).unwrap();
    assert_eq!(page.left_out, vec![ItemId("n".into())]);
    let h = 0.7 * 3.5;
    let lettering = strokes(&page).into_iter().filter(|s| s.1 == letter::LINE * h / letter::HEIGHT).count();
    assert!(lettering >= 4, "2000 drawn as strokes: {lettering}");
}

#[test]
fn a_dashed_line_carries_its_pattern_in_mm() {
    let pen = Pen { dash: Dash::Dashed, ..Pen::default() };
    let items = vec![("line", pen, path(p(20.0, 250.0), &[Span::Line { to: p(120.0, 250.0) }]), Place::IDENTITY)];
    let page = page(&book(Anchor::Page { scale: None }, rect(p(0.0, 0.0), A4), items)).unwrap();
    let (_, width, dash) = strokes(&page)[0];
    assert_eq!(page.scale, None, "a page not to scale is still paper");
    assert_eq!(dash, &[6.0 * width, 4.0 * width][..]);
}

#[test]
fn only_paper_with_a_size_is_paged() {
    let view = Anchor::View { view: "plan".into(), frame: Frame::plan(Point3::new(0.0, 0.0, 0.0)) };
    assert_eq!(page(&book(view, rect(p(0.0, 0.0), A4), vec![])), Err(Unpaged::NotPaper));
    let said = Unpaged::NotPaper.to_string();
    assert_eq!(said, "this drawing is in the model, not on paper: place a view of it on a sheet");
    assert_eq!(page(&book(Anchor::PAGE, None, vec![])), Err(Unpaged::NoSize));
}

#[test]
fn a_placed_path_below_paper_resolution_is_not_there_and_said() {
    let line = path(p(0.0, 0.0), &[Span::Line { to: p(1.0, 0.0) }]);
    let paper = rect(p(0.0, 0.0), A4);
    for (scale, issue) in [(0.000002, true), (0.0000005, false)] {
        let placed = Place::from([scale, 0.0, 209.999_998, 297.0]);
        let source = book(Anchor::PAGE, paper, vec![("edge", Pen::default(), line.clone(), placed)]);
        let page = page(&source).unwrap();
        assert_eq!((strokes(&page).len(), page.short), if issue { (1, 0) } else { (0, 1) });
    }
}

/// The A4 at 1:50 the SVG golden is written from: the 1,000 mm line, a quarter turned counter-clockwise, three
/// quarters turned clockwise, a circle, a dashed line, a closed box, a line by hand and a dimension.
fn a4_book() -> Book {
    let line = |a: Point2, to: &[Point2]| path(a, &to.iter().map(|&to| Span::Line { to }).collect::<Vec<_>>());
    let d = Dimension {
        kind: DimensionKind::Linear(Vec2::new(1.0, 0.0)),
        at: Some(p(30.0, 140.0)),
        number: Number::Plain,
        ..Dimension::new(p(20.0, 150.0), p(60.0, 150.0), "?".into(), 3.5, 0.25)
    };
    let quarter = Span::Arc { center: p(100.0, 200.0), to: p(100.0, 230.0), ccw: true };
    let three = Span::Arc { center: p(150.0, 100.0), to: p(150.0, 120.0), ccw: false };
    let dashed = Pen { dash: Dash::Dashed, ..Pen::default() };
    let at = Place::IDENTITY;
    let items = vec![
        ("line", Pen::default(), line(p(20.0, 250.0), &[p(40.0, 250.0)]), at),
        ("quarter", Pen::default(), path(p(130.0, 200.0), &[quarter]), at),
        ("three", Pen::default(), path(p(170.0, 100.0), &[three]), at),
        ("circle", Pen::default(), circle(p(50.0, 50.0), 10.0), at),
        ("dashed", dashed, line(p(20.0, 20.0), &[p(120.0, 20.0)]), at),
        (
            "box",
            Pen::default(),
            line(p(20.0, 280.0), &[p(60.0, 280.0), p(60.0, 290.0), p(20.0, 290.0), p(20.0, 280.0)]),
            at,
        ),
        (
            "hand",
            Pen::default(),
            Body::Line(Line { vertices: vec![p(150.0, 250.0), p(180.0, 260.0)], closed: false, scale: 0.25 }),
            at,
        ),
        ("d", Pen::default(), Body::Dimension(d), at),
    ];
    book(Anchor::Page { scale: Some(50.0) }, rect(p(0.0, 0.0), A4), items)
}

fn a4() -> Page {
    page(&a4_book()).unwrap()
}

fn golden(name: &str, want: &str, text: &str) {
    if std::env::var_os("LUDWIG_GOLDEN").is_some_and(|v| v == "write") {
        std::fs::write(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden").join(name), text).unwrap();
        return;
    }
    assert!(text == want, "{name} drifted:\n got {text}\nwant {want}");
}

#[test]
fn the_svg_is_sized_in_mm_one_unit_to_the_mm_and_the_same_bytes_everywhere() {
    let text = svg(&a4());
    assert!(text.contains(r#"width="210mm" height="297mm" viewBox="0 0 210 297""#));
    golden("page-a4.svg", include_str!("../golden/page-a4.svg"), &text);
    golden("page-a4-book.json", include_str!("../golden/page-a4-book.json"), &a4_book().to_json());
}

#[test]
fn a_counter_clockwise_arc_on_the_sheet_sweeps_0_and_one_past_a_quarter_turn_is_written_in_quarters() {
    let text = svg(&a4());
    assert!(text.contains(r#"<path d="M130 97 A30 30 0 0 0 100 67" "#), "a quarter, counter-clockwise on paper");
    assert!(
        text.contains(r#"<path d="M170 197 A20 20 0 0 1 150 217 A20 20 0 0 1 130 197 A20 20 0 0 1 150 177" "#),
        "three quarters, clockwise on paper"
    );
    assert!(text.contains(r#"<circle cx="50" cy="247" r="10" "#));
    assert!(text.contains(r#"<path d="M20 17 L60 17 L60 7 L20 7 L20 17 Z" "#), "a closed outline joins at its start");
}

/// A value of an attribute on an element's line.
fn attr(line: &str, name: &str) -> f64 {
    let at = line.find(&format!(" {name}=\"")).unwrap_or_else(|| panic!("{name} in {line}")) + name.len() + 3;
    line[at..].split('"').next().unwrap().parse().unwrap()
}

/// A path's data as commands and their numbers.
fn commands(line: &str) -> Vec<(char, Vec<f64>)> {
    let d = line.split("d=\"").nth(1).unwrap().split('"').next().unwrap();
    let mut out: Vec<(char, Vec<f64>)> = Vec::new();
    for token in d.split(' ') {
        assert!(token.trim_start_matches(char::is_alphabetic) != "-0" && !token.contains('e'), "{token}");
        let mut chars = token.chars();
        match chars.next() {
            Some(c) if c.is_ascii_alphabetic() => out.push((c, chars.as_str().parse().into_iter().collect())),
            _ => out.last_mut().unwrap().1.push(token.parse().unwrap()),
        }
    }
    out
}

#[test]
fn our_own_reader_takes_every_stroke_back_bit_for_bit() {
    let page = a4();
    assert!(page.marks.iter().any(|m| matches!(m.ink, Ink::Fill { even_odd: false, .. })), "the hand's ink is filled");
    let text = svg(&page);
    let lines: Vec<&str> = text.lines().skip(2).collect();
    assert_eq!(lines.len(), page.marks.len() + 1, "one line a mark, then the close");
    let (mut paths, mut arcs) = (0, 0);
    for (m, line) in page.marks.iter().zip(&lines) {
        let Ink::Stroke { path, width, .. } = &m.ink else { continue };
        assert_eq!(attr(line, "stroke-width"), *width);
        if let Some(c) = path.circle() {
            assert_eq!((attr(line, "cx"), attr(line, "cy"), attr(line, "r")), (c.center().x, c.center().y, c.radius()));
            continue;
        }
        paths += 1;
        let read = commands(line);
        assert_eq!((read[0].0, Point2::new(read[0].1[0], read[0].1[1])), ('M', path.start()), "{line}");
        let mut next = read[1..].iter();
        for curve in path.curves() {
            let end = |n: &[f64]| Point2::new(n[n.len() - 2], n[n.len() - 1]);
            match curve {
                Curve::Free(_) => unreachable!("the sample page has none"),
                Curve::Seg(s) => assert_eq!(next.next().map(|(c, n)| (*c, end(n))), Some(('L', s.b()))),
                Curve::Arc(a) => {
                    arcs += 1;
                    let n = pieces(a);
                    assert!(n == 1 || a.sweep().abs() > std::f64::consts::FRAC_PI_2, "a quarter or less is one piece");
                    for k in 1..=n {
                        let (c, read) = next.next().unwrap();
                        let flags = (0.0, f64::from(u8::from(a.ccw())));
                        assert_eq!(
                            (*c, read[0], read[1], read[2], (read[3], read[4])),
                            ('A', a.radius(), a.radius(), 0.0, flags)
                        );
                        assert_eq!(end(read), a.at(k as f64 / n as f64), "{line}");
                    }
                }
                Curve::Circle(_) => unreachable!(),
            }
        }
        assert!(next.next().is_none_or(|(c, _)| *c == 'Z'));
    }
    assert!(paths >= 9 && arcs >= 6, "{paths} paths, {arcs} arcs read");
}

/// What the page draws, for the reader we did not write (`tools/page-check.mjs`): the page's size and scale, the
/// 1,000 mm line's element, and each stroke's element with its curves, each curve's middle last.
fn drawn(page: &Page) -> String {
    let pt = |p: Point2| format!("{},{}", num(p.x), num(p.y));
    let seg = |a: Point2, b: Point2| format!("[\"L\",{},{},{}]", pt(a), pt(b), pt(a.lerp(b, 0.5)));
    let mut strokes = Vec::new();
    for (i, m) in page.marks.iter().enumerate() {
        let curves: Vec<String> = match &m.ink {
            Ink::Stroke { path, .. } => match path.circle() {
                Some(c) => {
                    let (at, r) = (c.center(), c.radius());
                    vec![format!("[\"C\",{},{},{}]", pt(at), num(r), pt(at + Vec2::new(r, 0.0)))]
                }
                None => path
                    .curves()
                    .iter()
                    .map(|c| match c {
                        Curve::Arc(a) => format!("[\"A\",{},{},{}]", pt(a.center()), num(a.radius()), pt(a.at(0.5))),
                        c => seg(c.at(0.0), c.at(1.0)),
                    })
                    .collect(),
            },
            Ink::Segments { segs, .. } => segs.iter().map(|[a, b]| seg(*a, *b)).collect(),
            Ink::Fill { .. } | Ink::Dots { .. } | Ink::Clip(_) | Ink::Press(_) | Ink::Picture(_) => continue,
        };
        strokes.push(format!("[{i},[{}]]", curves.join(",")));
    }
    let scale = page.scale.map_or("null".into(), num);
    let size = pt(Point2::ORIGIN + page.size);
    format!("{{\"size\":[{size}],\"scale\":{scale},\"line\":0,\"strokes\":[\n{}\n]}}\n", strokes.join(",\n"))
}

#[test]
fn what_the_page_draws_is_kept_beside_it_for_another_reader() {
    let page = a4();
    let (line, s) = (&page.marks[0].ink, strokes(&page)[0].0);
    assert!(matches!(line, Ink::Stroke { .. }) && s.curves()[0].length() * page.scale.unwrap() == 1_000.0);
    golden("page-a4.json", include_str!("../golden/page-a4.json"), &drawn(&page));
}

/// The bytes of each object, found where the cross-reference table says they start.
fn objects(file: &str) -> Vec<&str> {
    let start: usize = file.rsplit("startxref\n").next().unwrap().lines().next().unwrap().parse().unwrap();
    let table = &file[start..];
    assert!(table.starts_with("xref\n0 "), "startxref points at the table");
    let entries: Vec<&str> = table.lines().skip(3).take_while(|l| !l.starts_with("trailer")).collect();
    let mut out = Vec::new();
    for (n, entry) in entries.iter().enumerate() {
        assert!(entry.len() == 19 && entry.ends_with(" 00000 n "), "20 bytes with the line end: {entry:?}");
        let at: usize = entry[..10].parse().unwrap();
        let object = &file[at..];
        assert!(object.starts_with(&format!("{} 0 obj\n", n + 1)), "object {} at {at}", n + 1);
        out.push(&object[..object.find("\nendobj\n").unwrap()]);
    }
    out
}

/// A dictionary entry's number: the first token after `key`.
fn entry(text: &str, key: &str) -> f64 {
    let at = text.find(&format!("{key} ")).unwrap_or_else(|| panic!("{key} in {text}")) + key.len() + 1;
    text[at..].split([' ', ']', '>']).next().unwrap().parse().unwrap()
}

#[test]
fn the_pdf_is_one_a4_page_in_points_and_the_same_bytes_everywhere() {
    let bytes = pdf(&a4());
    let file = std::str::from_utf8(&bytes).expect("every byte is ASCII");
    assert!(file.starts_with("%PDF-1.7\n") && file.ends_with("%%EOF\n"));
    let objects = objects(file);
    assert_eq!(objects.len(), 4);
    let page = objects[2];
    let a4 = format!("[0 0 {} {}]", num(210.0 * PT), num(297.0 * PT));
    assert!(page.contains(&format!("/MediaBox {a4}")), "{page}");
    let stream = objects[3];
    let length = entry(stream, "/Length") as usize;
    let body = &stream[stream.find("stream\n").unwrap() + 7..];
    assert_eq!(&body[length..], "\nendstream", "the length counts the content and no more");
    golden("page-a4.pdf", include_str!("../golden/page-a4.pdf"), file);
}

#[test]
fn a_reader_s_measuring_tool_reads_the_1000_mm_line_as_1000_mm() {
    let bytes = pdf(&a4());
    let page = objects(std::str::from_utf8(&bytes).unwrap())[2];
    let vp = &page[page.find("/VP [").unwrap()..];
    let bbox = vp[vp.find("/BBox [").unwrap() + 7..].split(']').next().unwrap();
    let bbox: Vec<f64> = bbox.split(' ').map(|n| n.parse().unwrap()).collect();
    assert_eq!(bbox, [0.0, 0.0, 210.0 * PT, 297.0 * PT], "the viewport covers the page");
    assert!(vp.contains("/Subtype /RL /R (1 mm = 50 mm)"));
    let x = entry(&vp[vp.find("/X [").unwrap()..], "/C");
    assert!((x * 20.0 * PT - 1000.0).abs() < 1e-9, "20 paper mm in points read {} mm", x * 20.0 * PT);
    assert_eq!(
        (entry(&vp[vp.find("/D [").unwrap()..], "/C"), entry(&vp[vp.find("/A [").unwrap()..], "/C")),
        (1.0, 1.0)
    );
}

/// A cubic's point at `u`.
fn bezier(p: [Point2; 4], u: f64) -> Point2 {
    let v = 1.0 - u;
    let w = [v * v * v, 3.0 * u * v * v, 3.0 * u * u * v, u * u * u];
    Point2::ORIGIN + (0..4).fold(Vec2::new(0.0, 0.0), |s, k| s + (p[k] - Point2::ORIGIN) * w[k])
}

#[test]
fn our_own_reader_replays_each_mark_onto_its_curves() {
    let page = a4();
    let bytes = pdf(&page);
    let stream = objects(std::str::from_utf8(&bytes).unwrap())[3];
    let content = stream[stream.find("stream\n").unwrap() + 7..].split("\nendstream").next().unwrap();
    let (first, marks) = content.split_once('\n').unwrap();
    assert_eq!(first, format!("{} 0 0 {} 0 {} cm 1 J 1 j", num(PT), num(-PT), num(297.0 * PT)), "mm, y down");
    let (paper, marks) = marks.split_once('\n').unwrap();
    assert_eq!(
        paper, "1 g 0 0 210 297 re f 0 g",
        "white paper lies under it all, so no reader shows it clear or black"
    );
    let marks: Vec<&str> = marks.lines().collect();
    assert_eq!(marks.len(), page.marks.len());
    let (mut cubics, mut worst) = (0, 0.0_f64);
    for (m, line) in page.marks.iter().zip(&marks) {
        assert!(line.starts_with("q ") && line.ends_with(" Q"), "{line}");
        let Ink::Stroke { path, width, .. } = &m.ink else { continue };
        assert_eq!(entry(line, "RG"), *width, "the pen's width in mm: {line}");
        // The path's operators in turn, each with its numbers.
        let mut ops: Vec<(&str, Vec<f64>)> = Vec::new();
        let mut args = Vec::new();
        for token in line[line.find(" d ").unwrap() + 3..].split(' ') {
            match token.parse::<f64>() {
                Ok(n) => args.push(n),
                Err(_) => ops.push((token, std::mem::take(&mut args))),
            }
        }
        let xy = |n: &[f64], k: usize| Point2::new(n[2 * k], n[2 * k + 1]);
        let mut ops = ops.into_iter();
        let mut on = |c: Point2, r: f64, at: Point2, from: Point2, (op, n): (&str, Vec<f64>)| {
            assert_eq!((op, xy(&n, 2)), ("c", at), "{line}");
            let curve = [from, xy(&n, 0), xy(&n, 1), at];
            for k in 0..=16 {
                worst = worst.max(((bezier(curve, k as f64 / 16.0) - c).length() - r).abs() / r);
            }
            cubics += 1;
        };
        let (op, n) = ops.next().unwrap();
        if let Some(c) = path.circle() {
            let (at, r) = (c.center(), c.radius());
            assert_eq!((op, xy(&n, 0)), ("m", at + Vec2::new(r, 0.0)));
            let mut from = at + Vec2::new(r, 0.0);
            for k in 1..=16 {
                let t = k as f64 * std::f64::consts::FRAC_PI_8;
                let next = ops.next().unwrap();
                let to = xy(&next.1, 2);
                assert!((to - (at + Vec2::new(t.cos(), t.sin()) * r)).length() < 1e-12 * r, "{line}");
                on(at, r, to, from, next);
                from = to;
            }
        } else {
            assert_eq!((op, xy(&n, 0)), ("m", path.start()), "{line}");
            for curve in path.curves() {
                match curve {
                    Curve::Seg(s) => assert_eq!(ops.next().map(|(o, n)| (o, xy(&n, 0))), Some(("l", s.b()))),
                    Curve::Arc(a) => {
                        let n = pdf::pieces(a);
                        assert!(a.sweep().abs() / n as f64 <= std::f64::consts::FRAC_PI_8 + 1e-12);
                        for k in 1..=n {
                            let (from, to) = (a.at((k - 1) as f64 / n as f64), a.at(k as f64 / n as f64));
                            on(a.center(), a.radius(), to, from, ops.next().unwrap());
                        }
                    }
                    Curve::Circle(_) | Curve::Free(_) => unreachable!(),
                }
            }
        }
        let rest: Vec<&str> = ops.map(|(o, _)| o).collect();
        let closed = path.closed() || path.circle().is_some();
        assert_eq!(rest, if closed { vec!["h", "S", "Q"] } else { vec!["S", "Q"] }, "{line}");
    }
    assert!(cubics >= 60, "{cubics} cubics read");
    assert!(worst < 6.7e-8, "the cubics keep within {worst} of the radius");
}

/// A cubic from `from` to `to` lies on the path's curve, at every eighth of it.
fn lies_on(path: &path::Path, from: Point2, [a, b, to]: [Point2; 3]) {
    for t in (0..=8).map(|k| f64::from(k) / 8.0) {
        let (u, v, w) = (from.lerp(a, t), a.lerp(b, t), b.lerp(to, t));
        let q = u.lerp(v, t).lerp(v.lerp(w, t), t);
        let off = path.curves().iter().map(|c| c.nearest(q).unwrap().1.distance(q)).fold(1e9, f64::min);
        assert!(off < 4e-6, "{q:?} is {off} off");
    }
}

#[test]
fn an_ellipse_and_a_cubic_are_written_as_cubics() {
    let oval = Way::Ellipse { center: p(100.0, 100.0), long: Vec2::new(30.0, 40.0), ratio: 0.4, ccw: true };
    let bend = Way::Cubic { a: p(60.0, 20.0), b: p(140.0, 30.0) };
    let spans = [Span::Free { way: oval, to: p(70.0, 60.0) }, Span::Free { way: bend, to: p(130.0, 40.0) }];
    let items = vec![("free", Pen::default(), path(p(130.0, 140.0), &spans), Place::IDENTITY)];
    let page = page(&book(Anchor::Page { scale: None }, rect(p(0.0, 0.0), A4), items)).unwrap();
    let (on, ..) = strokes(&page)[0];
    // The page's y runs down.
    assert!(on.start().distance(p(130.0, 157.0)) < 1e-9);
    let all = svg(&page);
    let line = all.lines().find(|l| l.contains(" C")).unwrap();
    let read = commands(line);
    assert_eq!(read.iter().filter(|(c, _)| *c == 'C').count(), 8 + 1);
    let mut at = on.start();
    for (_, n) in read.iter().filter(|(c, _)| *c == 'C') {
        let next = [0, 2, 4].map(|i| p(n[i], n[i + 1]));
        lies_on(on, at, next);
        at = next[2];
    }
    assert_eq!(at, on.end());
    assert!(!pdf(&page).is_empty());
}

/// A line that a scale makes shorter than can be told is no reason to have no page (5.11): it goes, the rest stays, and how many went is said.
#[test]
fn a_line_too_short_for_paper_stops_no_page() {
    let (line, far) = (|to| Span::Line { to }, 2000.0);
    let tiny = 1.5e-4; // mm in the model: at 1:200 three quarters of the resolution
    let chain = path(
        p(0.0, 0.0),
        &[
            line(p(far, 0.0)),
            line(p(far, tiny)),
            Span::Arc { center: p(far, 1000.0 + tiny), to: p(far + 1000.0, 1000.0 + tiny), ccw: true },
            line(p(0.0, far)),
        ],
    );
    let place = Place { a: 1.0 / 200.0, b: 0.0, t: Vec2::new(50.0, 50.0) };
    let items = vec![
        ("chain", Pen::default(), chain, place),
        ("dot", Pen::default(), path(p(0.0, 0.0), &[line(p(tiny, 0.0))]), place),
        ("ring", Pen::default(), circle(p(500.0, 500.0), tiny), place),
    ];
    let page = page(&book(Anchor::PAGE, rect(p(0.0, 0.0), A4), items)).unwrap();
    assert_eq!((page.short, page.left_out.len(), page.marks.len()), (3, 0, 1));
    let Ink::Stroke { path, .. } = &page.marks[0].ink else { panic!("{:?}", page.marks) };
    assert_eq!(path.spans().count(), 3);
    assert!(path.curves().iter().map(|c| c.length()).sum::<f64>() > 30.0);
}

/// An arc may end a little off its circle. Drawn larger than it is, that is more than can be told: its centre is put right.
#[test]
fn an_arc_drawn_larger_stays_an_arc() {
    let quarter = path(p(10.0, 0.0), &[Span::Arc { center: p(0.0, 0.0), to: p(0.0, 10.0 + 8e-7), ccw: true }]);
    let place = Place { a: 5.0, ..Place::IDENTITY };
    let page = page(&book(Anchor::PAGE, rect(p(0.0, 0.0), A4), vec![("arc", Pen::default(), quarter, place)])).unwrap();
    let Ink::Stroke { path, .. } = &page.marks[0].ink else { panic!("{:?}", page.marks) };
    let Curve::Arc(arc) = &path.curves()[0] else { panic!("{path:?}") };
    assert!((arc.radius() - 50.0).abs() < 1e-5 && page.short == 0);
}
