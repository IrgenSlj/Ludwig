//! A page as DXF (D2b): the figures lie once each in the model at true size, and every placed view is a window that
//! shows its own figure alone, where the page prints it. A page with a scale of its own is one window onto a drawing
//! at true size.

use crate::dxf::{Record, all, arch, p, path, real, records, sid, whole};
use ludwig_book::dxf::{Dxf, Unwritten, dxf};
use ludwig_book::edit::{Edit, History, Stamp, commit};
use ludwig_book::frame::Frame;
use ludwig_book::hatch::Pattern;
use ludwig_book::model::{
    Anchor, Body, Book, Dimension, Edge, Fill, Hatch, ItemId, Note, Place, Rect, SheetId, SheetKind, View,
};
use ludwig_book::page::{Ink, Page};
use ludwig_book::pen::{Dash, Pen};
use ludwig_book::{Point2, Vec2};
use ludwig_plane::path::Span;

const GOLDEN: &[u8] = include_bytes!("../golden/page.dxf");

fn made(edits: Vec<Edit>) -> Book {
    let mut book = Book::new("Frames");
    commit(&mut book, &mut History::default(), edits, Stamp { nonce: 1, at_ms: 1 }).unwrap();
    book
}

fn sheet(id: &str, name: &str, anchor: Anchor) -> Edit {
    Edit::AddSheet { id: sid(id), name: name.into(), kind: SheetKind::Paper, anchor }
}

fn figure(id: &str) -> Edit {
    sheet(id, id, Anchor::View { view: "plan".into(), frame: Frame::plan(Default::default()) })
}

/// A3 on its side, its corner off the origin.
fn sized(id: &str) -> Edit {
    let rect = Some(Rect { min: p(-20.0, -10.0), max: p(400.0, 287.0) });
    Edit::StyleSheet { sheet: sid(id), paper: None, veil: 0.0, edge: Edge::default(), rect }
}

fn add(sheet: &str, id: &str, pen: Pen, body: Body) -> Edit {
    Edit::Add { sheet: sid(sheet), id: ItemId(id.into()), pen, layer: None, body }
}

fn view(id: &str, of: &str, scale: f64, (turn, x, y): (f64, f64, f64)) -> [Edit; 2] {
    let turn = turn.to_radians();
    let place = Place { a: turn.cos(), b: turn.sin(), t: Vec2::new(x, y) };
    let body = Body::View(View {
        of: sid(of),
        scale,
        without: vec![],
        within: None,
        copy: false,
        mirrored: false,
        fit: Default::default(),
    });
    [add("page", id, Pen::default(), body), Edit::Place { sheet: sid("page"), id: ItemId(id.into()), place }]
}

fn square(x: f64, side: f64) -> Vec<Point2> {
    vec![p(x, 0.0), p(x + side, 0.0), p(x + side, side), p(x, side)]
}

fn hatch(boundary: Vec<Point2>, pattern: Pattern) -> Body {
    Body::Hatch(Hatch { fill: Fill::Pattern(pattern), boundary, holes: vec![], spans: vec![], scale: 1.0 })
}

/// A page that shows the arched frame twice, once turned, and a wide sill with a hatched end, far from its origin.
pub fn book() -> Book {
    let dashed = Pen { dash: Dash::Dashed, ..Pen::default() };
    let sill = [p(5000.0, 0.0), p(8000.0, 0.0), p(8000.0, 300.0)];
    let across = Dimension::new(p(100.0, 40.0), p(160.0, 40.0), "1200".into(), 2.5, 0.25);
    let mut edits = vec![
        sheet("page", "Frame 1/2", Anchor::PAGE),
        sized("page"),
        figure("frame"),
        figure("sill"),
        add("frame", "arch", Pen::default(), arch()),
        add("frame", "axis", dashed, path(p(600.0, -100.0), &[Span::Line { to: p(600.0, 1700.0) }])),
        // What a view does not show, the page's file does not hold.
        add("frame", "aside", Pen::default(), Body::Note(Note::label("aside".into(), p(0.0, 0.0), 100.0))),
        add(
            "sill",
            "edge",
            Pen::default(),
            path(sill[0], &sill[1..].iter().map(|&to| Span::Line { to }).collect::<Vec<_>>()),
        ),
        add("sill", "end", Pen::default(), hatch(square(5000.0, 300.0), Pattern::Lines45)),
    ];
    edits.extend(view("front", "frame", 20.0, (0.0, 100.0, 60.0)));
    edits.extend(view("small", "frame", 50.0, (30.0, 250.0, 60.0)));
    edits.extend(view("low", "sill", 25.0, (0.0, -100.0, 10.0)));
    edits.push(add("page", "across", Pen::default(), Body::Dimension(across)));
    edits.push(add("page", "title", Pen::default(), Body::Note(Note::label("Frame".into(), p(10.0, 280.0), 5.0))));
    made(edits)
}

fn written(book: &Book, id: &str) -> (Dxf, String) {
    let file = dxf(book, book.sheet(&sid(id)).unwrap()).unwrap();
    let text = file.bytes.iter().map(|b| char::from(*b)).collect();
    (file, text)
}

/// Whether a drawn thing lies on the paper.
fn on_paper(r: &Record) -> bool {
    all(r, 67) == ["1"]
}

fn at(r: &Record, code: u16) -> Point2 {
    p(real(r, code), real(r, code + 10))
}

fn corners(r: &Record) -> Vec<Point2> {
    let all = |code| all(r, code).into_iter().map(|v| v.parse::<f64>().unwrap()).collect::<Vec<_>>();
    all(10).into_iter().zip(all(20)).map(|(x, y)| p(x, y)).collect()
}

/// Where a window puts a point of the model on the paper: from its target, scaled, turned, and its middle at its own.
fn through(window: &Record, at_model: Point2) -> Point2 {
    let k = real(window, 41) / real(window, 45);
    let (sin, cos) = real(window, 51).to_radians().sin_cos();
    let d = (at_model - at(window, 17)) * k;
    at(window, 10) + Vec2::new(cos * d.x - sin * d.y, sin * d.x + cos * d.y) - at(window, 12).to_vec() * k
}

/// How many of `points` a window shows.
fn seen(window: &Record, points: &[Point2]) -> usize {
    let (middle, half) = (at(window, 10), Vec2::new(real(window, 40), real(window, 41)) * 0.5);
    let inside = |p: &&Point2| (p.x - middle.x).abs() <= half.x && (p.y - middle.y).abs() <= half.y;
    points.iter().filter(inside).count()
}

#[test]
fn the_page_s_file_holds_what_a_reader_of_the_format_needs() {
    let (_, text) = written(&book(), "page");
    whole(&text);
    let records = records(&text);
    let header = &records[0].1;
    for (name, value) in [("$TILEMODE", "0"), ("$PSLTSCALE", "1")] {
        let at = header.iter().position(|g| *g == (9, name)).expect(name);
        assert_eq!(header[at + 1].1, value, "it opens on the paper, and dashes are measured there");
    }
    let paper = records.iter().rfind(|r| r.0 == "LAYOUT").unwrap();
    assert_eq!((real(paper, 44), real(paper, 45)), (420.0, 297.0));
    let named = [all(paper, 1)[1], all(records.iter().rfind(|r| r.0 == "DICTIONARY").unwrap(), 3)[1]];
    assert_eq!(named, ["Frame 1-2"; 2], "a mark the format keeps for itself is no part of a name");
}

#[test]
fn a_figure_lies_once_in_the_model_at_true_size() {
    let (_, text) = written(&book(), "page");
    let records = records(&text);
    let model: Vec<_> = records.iter().filter(|r| r.0 == "LWPOLYLINE").collect();
    assert!(model.len() == 3 && model.iter().all(|r| !on_paper(r)), "the arch, its axis and the sill, once each");
    assert_eq!(corners(model[0]), [p(0.0, 0.0), p(1200.0, 0.0), p(1200.0, 1000.0), p(0.0, 1000.0)]);
    let sill = corners(model[2]);
    assert_eq!((sill[1] - sill[0], sill[2] - sill[1]), (Vec2::new(3000.0, 0.0), Vec2::new(0.0, 300.0)));
    let texts: Vec<_> = records.iter().filter(|r| r.0 == "TEXT").map(|r| (on_paper(r), all(r, 1)[0])).collect();
    assert_eq!(texts, [(true, "1200"), (true, "Frame")], "a figure's own text stays on its sheet");
}

/// Every window shows its own figure alone, and each of its corners where the page prints it.
#[test]
fn what_is_seen_through_the_windows_is_what_the_page_prints() {
    let book = book();
    let (_, text) = written(&book, "page");
    let records = records(&text);
    let model: Vec<_> = records.iter().filter(|r| r.0 == "LWPOLYLINE").map(corners).collect();
    let windows: Vec<_> = records.iter().filter(|r| r.0 == "VIEWPORT").skip(1).collect();
    let scales: Vec<_> = windows.iter().map(|w| real(w, 45) / real(w, 41)).collect();
    assert!(scales.iter().zip([20.0, 50.0, 25.0]).all(|(a, b)| (a - b).abs() < 1e-9), "{scales:?}");
    assert!((real(windows[1], 51) - 30.0).abs() < 1e-9);

    let mut through_windows = Vec::new();
    for w in &windows {
        for line in &model {
            let line: Vec<_> = line.iter().map(|&at| through(w, at)).collect();
            match seen(w, &line) {
                0 => {}
                n => {
                    assert_eq!(n, line.len(), "a line is cut by its window, or a neighbour's shows");
                    through_windows.push(line);
                }
            }
        }
    }
    // The views alone: lettering is printed as strokes too.
    let mut alone = book.sheet(&sid("page")).unwrap().clone();
    alone.items.retain(|i| matches!(i.body, Body::View(_)));
    let page = Page::of(&book, &alone).unwrap();
    let printed: Vec<Vec<Point2>> = page
        .marks
        .iter()
        .filter_map(|m| if let Ink::Stroke { path, .. } = &m.ink { Some(path) } else { None })
        .map(|path| {
            let mut all: Vec<_> = [path.start()].into_iter().chain(path.spans().map(|s| s.to())).collect();
            all.truncate(all.len() - usize::from(path.closed()));
            all.into_iter().map(|at| p(at.x, page.size.y - at.y)).collect()
        })
        .collect();
    assert_eq!((through_windows.len(), printed.len()), (5, 5));
    for (seen, printed) in through_windows.iter().zip(&printed) {
        assert_eq!(seen.len(), printed.len());
        assert!(seen.iter().zip(printed).all(|(a, b)| a.distance(*b) < 1e-9), "{seen:?} is printed at {printed:?}");
    }
}

/// A line is as wide as it is printed and its dashes go by that width; a window leaves room for it on every side, and
/// its own frame is not printed.
/// The format measures a window's middle after its turn, from the target. A reader was found that takes no target beside
/// a turn, so every window is aimed by its middle alone, which means the same to both.
#[test]
fn a_window_is_aimed_by_its_middle_alone() {
    let (_, text) = written(&book(), "page");
    let windows: Vec<_> = records(&text).into_iter().filter(|r| r.0 == "VIEWPORT").collect();
    assert_eq!(windows.len(), 4);
    assert!(windows.iter().all(|w| at(w, 17) == p(0.0, 0.0)));
    assert!(windows.iter().any(|w| (real(w, 51) - 30.0).abs() < 1e-9));
}

#[test]
fn lines_keep_their_printed_width_and_a_window_leaves_room_for_them() {
    let book = book();
    let (_, text) = written(&book, "page");
    let records = records(&text);
    let page = Page::of(&book, book.sheet(&sid("page")).unwrap()).unwrap();
    let printed =
        page.marks.iter().find_map(|m| if let Ink::Stroke { width, .. } = &m.ink { Some(*width) } else { None });
    let printed = printed.unwrap();
    let model: Vec<_> = records.iter().filter(|r| r.0 == "LWPOLYLINE").collect();
    for line in &model {
        assert!((real(line, 370) / 100.0 - printed).abs() < 0.05, "{} for {printed}", real(line, 370));
    }
    assert_eq!((all(model[1], 6), real(model[1], 48)), (vec!["DASHED"], printed));

    // The arch and its axis are 1200 by 1800, so 60 by 90 at 1:20.
    let front = records.iter().filter(|r| r.0 == "VIEWPORT").nth(1).unwrap();
    let past = (real(front, 40) - 60.0, real(front, 41) - 90.0);
    assert!((past.0 - 4.0).abs() < 1e-9 && (past.1 - 4.0).abs() < 1e-9, "{past:?}");
    let layer = records.iter().find(|r| r.0 == "LAYER" && all(r, 2) == all(front, 8)).unwrap();
    assert_eq!(all(layer, 290), ["0"]);
}

#[test]
fn a_hatch_s_lines_lie_on_the_paper_where_they_are_printed_and_the_loss_is_named() {
    let book = book();
    let (file, text) = written(&book, "page");
    let records = records(&text);
    let lines: Vec<_> = records.iter().filter(|r| r.0 == "LINE" && all(r, 8) == ["HATCH"]).collect();
    let page = Page::of(&book, book.sheet(&sid("page")).unwrap()).unwrap();
    let printed =
        page.marks.iter().find_map(|m| if let Ink::Segments { segs, .. } = &m.ink { Some(segs) } else { None });
    let printed = printed.unwrap();
    assert!(lines.len() > 3 && lines.len() == printed.len() && lines.iter().all(|r| on_paper(r)));
    for (line, [a, b]) in lines.iter().zip(printed) {
        let flip = |at: &Point2| p(at.x, page.size.y - at.y);
        assert!(at(line, 10).distance(flip(a)) < 1e-9 && at(line, 11).distance(flip(b)) < 1e-9);
    }
    let lost: Vec<_> = file.lost.iter().map(|(id, what)| (id.0.as_str(), *what)).collect();
    assert_eq!(
        lost,
        [("low", "a hatch, kept as its lines"), ("across", "a dimension, kept as its lines and its number")]
    );
}

/// A page at 1:50 is drawn in the model at true size and seen whole, so 24 mm on it is a length of 1200.
#[test]
fn a_page_with_a_scale_is_one_window_onto_a_drawing_at_true_size() {
    let line = path(p(0.0, 0.0), &[Span::Line { to: p(24.0, 0.0) }]);
    let label = Body::Note(Note::label("door".into(), p(0.0, 10.0), 5.0));
    let mut edits = vec![sheet("page", "Plan", Anchor::PAGE), sized("page")];
    edits.push(Edit::ScaleSheet { sheet: sid("page"), scale: Some(50.0) });
    edits.extend([add("page", "line", Pen::default(), line), add("page", "label", Pen::default(), label)]);
    edits.push(add("page", "area", Pen::default(), hatch(square(0.0, 20.0), Pattern::Solid)));
    let book = made(edits);
    let (file, text) = written(&book, "page");
    whole(&text);
    let records = records(&text);
    let line = records.iter().find(|r| r.0 == "LWPOLYLINE").unwrap();
    assert!(!on_paper(line) && corners(line) == [p(1000.0, 500.0), p(2200.0, 500.0)], "{line:?}");
    let label = records.iter().find(|r| r.0 == "TEXT").unwrap();
    assert!(!on_paper(label) && (real(label, 40) - 175.0).abs() < 1e-9);
    let window = records.iter().rfind(|r| r.0 == "VIEWPORT").unwrap();
    assert_eq!((real(window, 40), real(window, 41), real(window, 45)), (420.0, 297.0, 297.0 * 50.0));
    let (from, to) = (through(window, p(0.0, 0.0)), through(window, p(21_000.0, 14_850.0)));
    assert!(from.distance(p(0.0, 0.0)) < 1e-9 && to.distance(p(420.0, 297.0)) < 1e-9, "the whole paper");
    let area = records.iter().find(|r| r.0 == "HATCH").unwrap();
    assert!(!on_paper(area) && corners(area)[3..] == [p(2000.0, 1500.0), p(1000.0, 1500.0)], "{area:?}");
    assert_eq!(file.lost, []);
}

#[test]
fn a_view_with_nothing_to_show_is_named_and_a_sheet_without_a_size_in_mm_is_refused() {
    let mut edits = vec![sheet("page", "Model", Anchor::PAGE), sized("page"), figure("empty")];
    edits.extend(view("shown", "empty", 50.0, (0.0, 0.0, 0.0)));
    edits.push(sheet("loose", "Loose", Anchor::PAGE));
    edits.push(sheet("table", "Table", Anchor::Table { table: "t".into(), cells: "A1".into() }));
    let book = made(edits);
    let (file, text) = written(&book, "page");
    whole(&text);
    assert_eq!(file.lost, [(ItemId("shown".into()), "a placed view with nothing to show")]);
    let paper = records(&text).into_iter().rfind(|r| r.0 == "LAYOUT").unwrap();
    assert_eq!(all(&paper, 1)[1], "Page", "the model's own name is taken");
    let refused = |id: &str| dxf(&book, book.sheet(&SheetId(id.into())).unwrap());
    assert_eq!((refused("loose"), refused("table")), (Err(Unwritten::NoSize), Err(Unwritten::NoDrawing)));
}

#[test]
fn the_page_s_file_is_one_golden_on_every_target() {
    let (file, text) = written(&book(), "page");
    if std::env::var_os("LUDWIG_GOLDEN").is_some_and(|v| v == "write") {
        std::fs::write(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/page.dxf"), &file.bytes)
            .unwrap();
        return;
    }
    assert!(file.bytes == GOLDEN, "the DXF drifted:\n got {text}");
}
