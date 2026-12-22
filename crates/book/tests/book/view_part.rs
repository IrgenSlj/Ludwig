//! A view of part of its figure (V114a): one figure holds two plans side by side, and a view shows one of them, cut at
//! the part's edge on screen, in the files and under a press.

use ludwig_book::cache::Derived;
use ludwig_book::cut::{Ring, inside, nearest};
use ludwig_book::dxf::dxf;
use ludwig_book::edit::{Edit, EditError, History, Stamp, commit, undo};
use ludwig_book::frame::Frame;
use ludwig_book::hatch::Pattern;
use ludwig_book::hit::{Bounds, Take, lasso};
use ludwig_book::model::{
    Anchor, Body, Book, Edge, Fill, Hatch, ItemId, Path, Pen, Place, Rect, SheetId, SheetKind, View,
};
use ludwig_book::page::{Ink, Page, pdf::pdf, svg::svg};
use ludwig_book::paint::Geom;
use ludwig_book::placed;
use ludwig_book::view::CSS_PX_PER_MM;
use ludwig_book::{Point2, Point3, Vec2};
use ludwig_math::tol::Tol;
use ludwig_plane::path::{self, Span};

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn sid(id: &str) -> SheetId {
    SheetId(id.into())
}

fn st(n: u32) -> Stamp {
    Stamp { nonce: n, at_ms: 1_797_000_000_000 }
}

fn add(sheet: &str, id: &str, body: Body) -> Edit {
    Edit::Add { sheet: sid(sheet), id: ItemId(id.into()), pen: Pen::default(), layer: None, body }
}

fn line(from: Point2, to: Point2) -> Body {
    Body::Path(Path::new(path::Path::new(from, &[Span::Line { to }], Tol::RESOLUTION).unwrap(), 1.0))
}

/// Shows the first plan and none of the second: 5 m square, in model mm.
const PART: Rect = Rect { min: Point2 { x: -500.0, y: -500.0 }, max: Point2 { x: 4500.0, y: 4500.0 } };

/// Two walls of 4 m, 10 m apart; a beam across both; a hatch that starts in the first plan and leaves it.
fn scene(within: Option<Rect>) -> (Book, History) {
    let (mut book, mut h) = (Book::new("Two plans"), History::default());
    let plan = Anchor::View { view: "plan".into(), frame: Frame::plan(Point3::new(0.0, 0.0, 0.0)) };
    let sheet = |id: &str, anchor| Edit::AddSheet { id: sid(id), name: id.into(), kind: SheetKind::Paper, anchor };
    let hatch = Hatch {
        fill: Fill::Pattern(Pattern::Lines0),
        boundary: vec![p(3000.0, 1000.0), p(6000.0, 1000.0), p(6000.0, 3000.0), p(3000.0, 3000.0)],
        holes: vec![],
        spans: vec![],
        scale: 100.0 / CSS_PX_PER_MM,
    };
    let a4 = Some(Rect { min: p(0.0, 0.0), max: p(210.0, 297.0) });
    let view = Body::View(View {
        of: sid("plan"),
        scale: 100.0,
        without: vec![],
        within,
        copy: false,
        mirrored: false,
        fit: Default::default(),
    });
    let edits = vec![
        sheet("plan", plan),
        add("plan", "first", line(p(0.0, 0.0), p(4000.0, 0.0))),
        add("plan", "second", line(p(10_000.0, 0.0), p(14_000.0, 0.0))),
        add("plan", "beam", line(p(0.0, 4000.0), p(14_000.0, 4000.0))),
        add("plan", "hatch", Body::Hatch(hatch)),
        sheet("p", Anchor::PAGE),
        Edit::StyleSheet { sheet: sid("p"), paper: None, veil: 0.0, edge: Edge::Cut, rect: a4 },
        add("p", "view", view),
        Edit::Place { sheet: sid("p"), id: ItemId("view".into()), place: Place::translate(Vec2::new(50.0, 100.0)) },
    ];
    commit(&mut book, &mut h, edits, st(1)).unwrap();
    (book, h)
}

fn view(book: &Book) -> Derived {
    let page = book.sheet(&sid("p")).unwrap();
    Derived::of(book, page.item(&ItemId("view".into())).unwrap())
}

fn show(book: &mut Book, h: &mut History, within: Option<Rect>) -> Result<(), EditError> {
    let edit = Edit::ShowWithin { sheet: sid("p"), id: ItemId("view".into()), within };
    commit(book, h, vec![edit], st(2)).map(drop)
}

#[test]
fn a_view_of_a_part_draws_what_reaches_into_it_between_its_clips() {
    let (book, _) = scene(Some(PART));
    let parts = view(&book).parts;
    let paths = parts.iter().filter(|q| matches!(q.geom, Geom::Path { .. })).count();
    assert_eq!(paths, 2, "the first wall and the beam, not the second wall");
    let Geom::Clip(ring) = &parts[0].geom else { panic!("clipped first: {:?}", parts[0]) };
    // 1:100 from (50, 100): the part's corners lie at -5 and 45 mm from there.
    assert_eq!(ring[..], [p(45.0, 95.0), p(95.0, 95.0), p(95.0, 145.0), p(45.0, 145.0)]);
    assert!(matches!(&parts.last().unwrap().geom, Geom::Clip(ring) if ring.is_empty()), "and the clip ends");
    // The whole figure has no clip.
    let (whole, _) = scene(None);
    assert!(!view(&whole).parts.iter().any(|q| matches!(q.geom, Geom::Clip(_))));
}

#[test]
fn a_press_finds_the_beam_inside_the_part_and_nothing_beyond_it() {
    let (book, _) = scene(Some(PART));
    let d = view(&book);
    assert!(d.shape.touches(p(80.0, 140.0), 0.5), "the beam, inside");
    assert!(!d.shape.touches(p(120.0, 140.0), 0.5), "the beam goes on out there, unseen");
    assert!(!d.shape.touches(p(70.0, 120.0), 0.5), "between the lines");
    let b = d.bounds.unwrap();
    assert!(b.min.x >= 45.0 && b.max.x == 95.0 && b.max.y <= 145.0, "{b:?}");
    // A loop round what is seen takes it, though the beam runs on for 9 m.
    let page = book.sheet(&sid("p")).unwrap();
    let round = Bounds { min: p(40.0, 90.0), max: p(100.0, 150.0) }.ring();
    assert_eq!(lasso(&book, page, &round, Take::Inside).len(), 1);
    let beyond = Bounds { min: p(110.0, 130.0), max: p(130.0, 150.0) }.ring();
    assert!(lasso(&book, page, &beyond, Take::Touch).is_empty());
}

#[test]
fn the_page_clips_in_svg_and_pdf_and_every_clip_is_closed() {
    let (book, _) = scene(Some(PART));
    let page = Page::of(&book, book.sheet(&sid("p")).unwrap()).unwrap();
    assert_eq!(page.left_out, []);
    let rings: Vec<usize> =
        page.marks.iter().filter_map(|m| if let Ink::Clip(r) = &m.ink { Some(r.len()) } else { None }).collect();
    assert_eq!(rings, [4, 0]);
    let text = svg(&page);
    // y runs down on the page: 297 - 95 and 297 - 145.
    assert!(
        text.contains(
            r#"<clipPath id="c0"><path d="M45 202 L95 202 L95 152 L45 152 Z"/></clipPath><g clip-path="url(#c0)">"#
        ),
        "{text}"
    );
    assert_eq!(text.matches("<g ").count(), text.matches("</g>").count());
    let file = String::from_utf8(pdf(&page)).unwrap();
    assert!(file.contains("q 45 202 m 95 202 l 95 152 l 45 152 l h W n\n"), "{file}");
    let state = |c: &str| file.split_whitespace().filter(|w| *w == c).count();
    assert_eq!(state("q"), state("Q"), "each state kept is given back");
}

#[test]
fn a_window_in_dxf_is_the_part_and_a_hatch_ends_at_its_edge() {
    let (book, _) = scene(Some(PART));
    let file = dxf(&book, book.sheet(&sid("p")).unwrap()).unwrap();
    let text = String::from_utf8(file.bytes).unwrap();
    let groups: Vec<(&str, &str)> =
        text.lines().map(str::trim).collect::<Vec<_>>().chunks(2).map(|c| (c[0], c[1])).collect();
    let windows: Vec<usize> = (0..groups.len()).filter(|&i| groups[i] == ("0", "VIEWPORT")).collect();
    let of = |from: usize, code: &str| groups[from..].iter().find(|g| g.0 == code).unwrap().1.parse::<f64>().unwrap();
    let size: Vec<_> = windows.iter().map(|&w| (of(w, "10"), of(w, "20"), of(w, "40"), of(w, "41"))).collect();
    // The part's right edge at 95 cuts it; elsewhere it ends 2 mm past the drawing, inside the part: 48 to 95 and 98 to 142.
    assert!(size.contains(&(71.5, 120.0, 47.0, 44.0)), "{size:?}");
    // The hatch lies on the paper as lines, from x = 80 to the part's edge at 95, not to 110.
    let lines: Vec<usize> = (0..groups.len()).filter(|&i| groups[i] == ("0", "LINE")).collect();
    let ends: Vec<f64> = lines.iter().map(|&l| of(l, "10").max(of(l, "11"))).collect();
    assert!(!ends.is_empty() && ends.iter().all(|x| (x - 95.0).abs() < 1e-6), "{ends:?}");
}

#[test]
fn its_part_changes_in_one_step_and_what_it_shows_stays_where_it_lies() {
    let (mut book, mut h) = scene(None);
    let place = |book: &Book| book.sheet(&sid("p")).unwrap().item(&ItemId("view".into())).unwrap().place;
    let before = (book.to_json(), place(&book));
    show(&mut book, &mut h, Some(PART)).unwrap();
    assert_eq!(place(&book), before.1);
    let text = book.to_json();
    assert!(text.contains(r#""within":[-500"#), "{text}");
    assert_eq!(Book::from_json(&text).unwrap().to_json(), text);
    undo(&mut book, &mut h, st(3));
    assert!(!book.to_json().contains("within"), "a book without a part keeps its bytes");
    for bad in [[0.0, 0.0, 0.0, 5.0], [0.0, 5.0, 5.0, 0.0], [0.0, 0.0, f64::NAN, 5.0]] {
        assert!(matches!(show(&mut book, &mut h, Some(Rect::from(bad))), Err(EditError::Invalid(_))), "{bad:?}");
    }
}

#[test]
fn a_view_is_placed_by_the_middle_of_its_part_and_an_empty_part_leaves_its_mark_there() {
    let (mut book, mut h) = scene(None);
    let plan = book.sheet(&sid("plan")).unwrap();
    let v = View {
        of: sid("plan"),
        scale: 100.0,
        without: vec![],
        within: Some(PART),
        copy: false,
        mirrored: false,
        fit: Default::default(),
    };
    assert_eq!(
        placed::centred(&book, plan, &v, p(105.0, 148.0)).t,
        Vec2::new(85.0, 128.0),
        "the part's middle is (2000, 2000)"
    );
    show(&mut book, &mut h, Some(Rect::from([4900.0, 9000.0, 5100.0, 9200.0]))).unwrap();
    let d = view(&book);
    assert!(matches!(&d.parts[..], [only] if matches!(only.geom, Geom::Frame(_))));
    assert_eq!(d.bounds.unwrap().min, p(95.0, 186.0), "about (100, 191), the middle of what it would show");
}

#[test]
fn a_segment_and_a_point_are_brought_inside_a_turned_ring() {
    let ring = [p(0.0, -5.0), p(5.0, 0.0), p(0.0, 5.0), p(-5.0, 0.0)];
    let [a, b] = inside(&Ring(&ring), [p(-10.0, 0.0), p(10.0, 0.0)]).unwrap();
    assert!((a - p(-5.0, 0.0)).length() < 1e-9 && (b - p(5.0, 0.0)).length() < 1e-9, "{a:?} {b:?}");
    assert_eq!(inside(&Ring(&ring), [p(4.0, 4.0), p(9.0, 4.0)]), None);
    assert_eq!(nearest(&ring, p(1.0, 1.0)), p(1.0, 1.0));
    assert_eq!(nearest(&ring, p(5.0, 5.0)), p(2.5, 2.5));
}
