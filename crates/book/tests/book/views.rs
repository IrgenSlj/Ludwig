//! A placed view (L1): one figure on a work plane, shown on paper at 1:50 and at 1:10. The figure is the flat frame of
//! docs/KERNEL.md: 1,200 × 1,450 mm around an opening of 980 × 1,180 mm.

use ludwig_book::cache::{Cache, Derived};
use ludwig_book::edit::{Edit, EditError, History, Stamp, commit, undo};
use ludwig_book::frame::Frame;
use ludwig_book::hatch::Pattern;
use ludwig_book::hit::{Bounds, Shape, Take, lasso};
use ludwig_book::model::{
    Anchor, Body, Book, Edge, Fill, Hatch, ItemId, Line, Path, Pen, Place, Rect, Section, SheetId, SheetKind, View,
};
use ludwig_book::page::svg::svg;
use ludwig_book::page::{Ink, Page};
use ludwig_book::paint::Geom;
use ludwig_book::view::CSS_PX_PER_MM;
use ludwig_book::{Point2, Point3, Vec2};
use ludwig_material::pattern::Family;
use ludwig_math::sorted::sort_by;
use ludwig_math::tol::Tol;
use ludwig_plane::path::{self, Span};

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn sid(id: &str) -> SheetId {
    SheetId(id.into())
}

fn iid(id: &str) -> ItemId {
    ItemId(id.into())
}

fn st(n: u32) -> Stamp {
    Stamp { nonce: n, at_ms: 1_797_000_000_000 }
}

fn corners(min: Point2, max: Point2) -> Vec<Point2> {
    vec![min, p(max.x, min.y), max, p(min.x, max.y)]
}

/// A closed rectangle as an exact path, drawn at a zoom of its own.
fn rectangle(min: Point2, max: Point2, scale: f64) -> Path {
    let c = corners(min, max);
    let spans = [c[1], c[2], c[3], c[0]].map(|to| Span::Line { to });
    Path { path: path::Path::new(c[0], &spans, Tol::RESOLUTION).unwrap(), scale }
}

fn add(sheet: &str, id: &str, body: Body) -> Edit {
    Edit::Add { sheet: sid(sheet), id: iid(id), pen: Pen::default(), body }
}

fn place(sheet: &str, id: &str, place: Place) -> Edit {
    Edit::Place { sheet: sid(sheet), id: iid(id), place }
}

fn sheet(id: &str, anchor: Anchor) -> Edit {
    Edit::AddSheet { id: sid(id), name: id.into(), kind: SheetKind::Paper, anchor }
}

fn view(of: &str, scale: f64) -> Body {
    Body::View(View { of: sid(of), scale })
}

fn plan() -> Anchor {
    Anchor::View { view: "plan".into(), frame: Frame::plan(Point3::new(0.0, 0.0, 0.0)) }
}

const FAR: Point2 = Point2 { x: 20.0, y: 20.0 };
const NEAR: Point2 = Point2 { x: 60.0, y: 100.0 };

/// The figure on `plan` and the page `p`, an A4 with the frame at 1:50 at [`FAR`] and at 1:10 at [`NEAR`]. The outline
/// and the opening were drawn at different zooms, which a view must not show.
fn scene() -> (Book, History) {
    let (mut book, mut h) = (Book::new("Frame"), History::default());
    let a4 = Some(Rect { min: p(0.0, 0.0), max: p(210.0, 297.0) });
    let edits = vec![
        sheet("plan", plan()),
        add("plan", "outline", Body::Path(rectangle(p(0.0, 0.0), p(1200.0, 1450.0), 7.0))),
        add("plan", "opening", Body::Path(rectangle(p(110.0, 200.0), p(1090.0, 1380.0), 2.0))),
        sheet("p", Anchor::PAGE),
        Edit::StyleSheet { sheet: sid("p"), paper: None, veil: 0.0, edge: Edge::Cut, rect: a4 },
        add("p", "far", view("plan", 50.0)),
        place("p", "far", Place::translate(FAR.to_vec())),
        add("p", "near", view("plan", 10.0)),
        place("p", "near", Place::translate(NEAR.to_vec())),
    ];
    commit(&mut book, &mut h, edits, st(1)).unwrap();
    (book, h)
}

fn derived(book: &Book, id: &str) -> Derived {
    Derived::of(book, book.sheet(&sid("p")).unwrap().item(&iid(id)).unwrap())
}

/// The box and width of each stroked path among an item's parts, placed on the page.
fn strokes(d: &Derived) -> Vec<(Bounds, f64)> {
    let of = |g: &Geom| match g {
        Geom::Path { path, place, width, .. } => {
            Some((Bounds::of(path.spans().map(|s| place.apply(s.to()))).unwrap(), *width))
        }
        _ => None,
    };
    d.parts.iter().filter_map(|part| of(&part.geom)).collect()
}

fn near(a: Point2, b: Point2) -> bool {
    a.distance(b) < 1e-9
}

fn refused(edits: Vec<Edit>) -> EditError {
    let (mut book, mut h) = scene();
    let before = book.clone();
    let why = commit(&mut book, &mut h, edits, st(2)).unwrap_err();
    assert_eq!(book, before, "a refused batch changes nothing");
    why
}

#[test]
fn one_frame_is_24_mm_wide_at_1_50_and_120_mm_at_1_10_its_lines_equally_wide() {
    let (book, _) = scene();
    let (far, near_) = (strokes(&derived(&book, "far")), strokes(&derived(&book, "near")));
    assert_eq!((far.len(), near_.len()), (2, 2));
    assert!(near(far[0].0.min, FAR) && near(far[0].0.max, FAR + Vec2::new(24.0, 29.0)));
    assert!(near(near_[0].0.min, NEAR) && near(near_[0].0.max, NEAR + Vec2::new(120.0, 145.0)));
    assert!(near(far[1].0.max - Vec2::new(19.6, 23.6), far[1].0.min), "the opening is 980 by 1,180 mm");
    let widths: Vec<f64> = far.iter().chain(&near_).map(|s| s.1).collect();
    assert!(widths.iter().all(|w| *w == widths[0] && *w > 0.0), "{widths:?}");
    // As wide as a line of the same pen drawn on the page at true size.
    let own = ludwig_book::paint::path(
        &rectangle(p(0.0, 0.0), p(9.0, 9.0), 1.0 / CSS_PX_PER_MM),
        Pen::default(),
        Place::IDENTITY,
    );
    assert!(matches!(own.geom, Geom::Path { width, .. } if width == widths[0]));
}

#[test]
fn the_issued_page_shows_both_views_to_scale() {
    let (book, _) = scene();
    let page = Page::of(&book, book.sheet(&sid("p")).unwrap()).unwrap();
    assert!(page.left_out.is_empty());
    let boxes: Vec<(Bounds, f64)> = (page.marks.iter())
        .filter_map(|m| match &m.ink {
            Ink::Stroke { path, width, .. } => Some((Bounds::of(path.spans().map(|s| s.to())).unwrap(), *width)),
            _ => None,
        })
        .collect();
    let size = |i: usize| boxes[i].0.max - boxes[i].0.min;
    assert_eq!(boxes.len(), 4);
    assert!((size(0) - Vec2::new(24.0, 29.0)).length() < 1e-9 && (size(2) - Vec2::new(120.0, 145.0)).length() < 1e-9);
    assert!(boxes.iter().all(|b| b.1 == boxes[0].1));
    // The file says so too: 1:50 starts at 20 mm and runs to 44, 1:10 at 60 and runs to 180.
    let text = svg(&page);
    let xs = |d: &str| -> Vec<f64> {
        let nums = d.split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-' || c == 'e'));
        nums.filter_map(|n| n.parse().ok()).collect()
    };
    let paths: Vec<Vec<f64>> = text.split(" d=\"").skip(1).map(|t| xs(t.split('"').next().unwrap())).collect();
    let has = |i: usize, x: f64| paths[i].iter().any(|v| (v - x).abs() < 1e-9);
    assert!(has(0, 20.0) && has(0, 44.0) && has(2, 60.0) && has(2, 180.0), "{paths:?}");
}

#[test]
fn a_hatch_keeps_its_spacing_on_paper_at_every_scale() {
    let (mut book, mut h) = scene();
    let family = Family::line(0.0, 3.0);
    // Laid at a zoom of 1:50: a pattern's millimetre spans 50 model mm.
    let laid = 50.0 / CSS_PX_PER_MM;
    let section = Section { material: "Concrete".into(), families: vec![family], unit: 50.0 };
    let hatch = |fill, y: f64| {
        Body::Hatch(Hatch {
            fill,
            boundary: corners(p(0.0, y), p(1200.0, y + 200.0)),
            holes: vec![],
            spans: vec![],
            scale: laid,
        })
    };
    let edits = vec![
        add("plan", "section", hatch(Fill::Section(section), 0.0)),
        add("plan", "light", hatch(Fill::Pattern(Pattern::Lines0), 1300.0)),
    ];
    commit(&mut book, &mut h, edits, st(2)).unwrap();
    // The gaps between the marks of each hatch, in paper mm.
    let gaps = |id: &str| -> Vec<f64> {
        let lines = |g: &Geom| match g {
            Geom::Lines { segs, .. } => {
                let mut ys: Vec<f64> = segs.iter().map(|s| s[0].y).collect();
                sort_by(&mut ys, f64::total_cmp);
                ys.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
                Some(ys[1] - ys[0])
            }
            _ => None,
        };
        derived(&book, id).parts.iter().filter_map(|part| lines(&part.geom)).collect()
    };
    let (far, near) = (gaps("far"), gaps("near"));
    assert_eq!((far.len(), near.len()), (2, 2));
    assert!((far[0] - 3.0).abs() < 1e-9 && (near[0] - 3.0).abs() < 1e-9, "the section's 3 mm: {far:?} {near:?}");
    assert!((far[1] - near[1]).abs() < 1e-9, "the light pattern: {far:?} {near:?}");
}

#[test]
fn a_view_is_built_again_when_its_figure_changes_and_only_then() {
    let (mut book, mut h) = scene();
    let mut cache = Cache::default();
    let mut opening = |book: &Book| -> f64 {
        let item = book.sheet(&sid("p")).unwrap().item(&iid("near")).unwrap();
        cache.fill(book, &sid("p"), [item]);
        let shown = strokes(cache.get(book, &sid("p"), item));
        shown[1].0.max.x - shown[1].0.min.x
    };
    assert!((opening(&book) - 98.0).abs() < 1e-9);
    let wider = rectangle(p(100.0, 200.0), p(1100.0, 1380.0), 2.0).path;
    let edit = Edit::Reshape { sheet: sid("plan"), id: iid("opening"), path: wider };
    let version = book.sheet(&sid("p")).unwrap().item(&iid("near")).unwrap().meta.version;
    commit(&mut book, &mut h, vec![edit], st(2)).unwrap();
    assert_eq!(
        book.sheet(&sid("p")).unwrap().item(&iid("near")).unwrap().meta.version,
        version,
        "the view is not edited"
    );
    assert!((opening(&book) - 100.0).abs() < 1e-9, "1,000 mm at 1:10");
    assert!(undo(&mut book, &mut h, st(3)));
    assert!((opening(&book) - 98.0).abs() < 1e-9);
}

#[test]
fn a_view_shows_paths_and_hatches_and_leaves_ink_on_its_own_sheet() {
    let (mut book, mut h) = scene();
    let line = Line { vertices: vec![p(0.0, 0.0), p(500.0, 500.0)], closed: false, scale: 1.0 };
    commit(&mut book, &mut h, vec![add("plan", "ink", Body::Line(line))], st(2)).unwrap();
    assert_eq!(derived(&book, "far").parts.len(), 2);
    // Hidden on the screen is not gone from the paper.
    let hide = Edit::SheetState { sheet: sid("plan"), hidden: true, locked: false, opacity: 1.0 };
    commit(&mut book, &mut h, vec![hide], st(3)).unwrap();
    assert_eq!(derived(&book, "far").parts.len(), 2);
}

#[test]
fn a_view_is_touched_on_its_lines_and_taken_whole_by_a_window() {
    let (book, _) = scene();
    let page = book.sheet(&sid("p")).unwrap();
    let shape = Shape::of(&book, page.item(&iid("near")).unwrap());
    assert!(shape.touches(p(60.0, 150.0), 0.5), "the outline's left edge");
    assert!(!shape.touches(p(120.0, 170.0), 0.5), "nothing is drawn in the opening, so a mark there is erased alone");
    let taken = |min, max, mode| {
        lasso(&book, page, &corners(min, max), mode).iter().map(|i| i.meta.id.clone()).collect::<Vec<_>>()
    };
    assert_eq!(taken(p(10.0, 10.0), p(50.0, 60.0), Take::Inside), ["far"]);
    assert!(taken(p(50.0, 90.0), p(100.0, 260.0), Take::Inside).is_empty());
    assert_eq!(taken(p(50.0, 90.0), p(100.0, 260.0), Take::Touch), ["near"]);
}

#[test]
fn a_view_turns_and_moves_but_never_scales() {
    let (mut book, mut h) = scene();
    let quarter = Place { a: 0.0, b: 1.0, t: Vec2::new(100.0, 50.0) };
    commit(&mut book, &mut h, vec![place("p", "far", quarter)], st(2)).unwrap();
    let turned = strokes(&derived(&book, "far"))[0].0;
    assert!(near(turned.min, p(71.0, 50.0)) && near(turned.max, p(100.0, 74.0)), "{turned:?}");
    let grown = Place { a: 1.01, b: 0.0, t: Vec2::ZERO };
    assert!(matches!(refused(vec![place("p", "far", grown)]), EditError::Invalid(why) if why.contains("1:N")));
}

#[test]
fn a_view_lies_on_paper_without_a_scale_and_shows_a_plane() {
    let to_scale = Anchor::Page { scale: Some(20.0) };
    let on = |edits: Vec<Edit>| match refused(edits) {
        EditError::Invalid(why) => why,
        other => panic!("{other:?}"),
    };
    let paper = on(vec![sheet("q", to_scale), add("q", "v", view("plan", 5.0))]);
    assert!(paper.contains("no scale of its own"), "{paper}");
    assert_eq!(on(vec![add("plan", "v", view("plan", 5.0))]), paper, "a figure holds no view, so no view shows one");
    assert_eq!(on(vec![Edit::ScaleSheet { sheet: sid("p"), scale: Some(50.0) }]), paper);
    let plane = on(vec![sheet("q", Anchor::PAGE), add("p", "v", view("q", 5.0))]);
    assert!(plane.contains("a sheet on a plane"), "{plane}");
    assert_eq!(refused(vec![add("p", "v", view("gone", 5.0))]), EditError::NoSheet(sid("gone")));
    for n in [0.0, -50.0, f64::NAN, f64::INFINITY] {
        on(vec![add("p", "v", view("plan", n))]);
    }
}

#[test]
fn a_deleted_figure_leaves_an_empty_view_that_the_page_names() {
    let (mut book, mut h) = scene();
    commit(&mut book, &mut h, vec![Edit::DeleteSheet { sheet: sid("plan") }], st(2)).unwrap();
    let empty = derived(&book, "far");
    assert!(matches!(empty.parts.as_slice(), [part] if matches!(part.geom, Geom::Frame(_))));
    assert!(empty.shape.touches(FAR, 0.5), "it can still be picked and deleted");
    let page = Page::of(&book, book.sheet(&sid("p")).unwrap()).unwrap();
    assert!(page.marks.is_empty());
    assert_eq!(page.left_out, [iid("far"), iid("near")]);
    assert!(undo(&mut book, &mut h, st(3)));
    assert_eq!(derived(&book, "far").parts.len(), 2);
}

#[test]
fn a_book_with_a_view_reads_back_as_written() {
    let (book, _) = scene();
    let text = book.to_json();
    assert!(
        text.contains(r#""kind":"view","of":"plan","scale":50.0"#)
            || text.contains(r#""kind":"view","of":"plan","scale":50"#),
        "{text}"
    );
    assert_eq!(Book::from_json(&text).unwrap(), book);
    let bad = text.replacen(r#""kind":"view","of":"plan","scale":50"#, r#""kind":"view","of":"plan","scale":-50"#, 1);
    assert!(Book::from_json(&bad).unwrap_err().to_string().contains("scale"));
}

/// Fine for the figure, a hundred times too fine for its view: the page names what it does not print.
#[test]
fn a_hatch_too_fine_for_a_view_shows_as_its_outline_and_is_named() {
    let (mut book, mut h) = scene();
    let laid = 50.0 / CSS_PX_PER_MM;
    let hatch = Hatch {
        fill: Fill::Pattern(Pattern::Dots),
        boundary: corners(p(0.0, 0.0), p(1200.0, 200.0)),
        holes: vec![],
        spans: vec![],
        scale: laid,
    };
    let edits = vec![add("plan", "dots", Body::Hatch(hatch)), add("p", "full", view("plan", 1.0))];
    commit(&mut book, &mut h, edits, st(2)).unwrap();
    let frames = |id: &str| derived(&book, id).parts.iter().filter(|part| matches!(part.geom, Geom::Frame(_))).count();
    assert_eq!((frames("far"), frames("full")), (0, 1));
    assert_eq!(Page::of(&book, book.sheet(&sid("p")).unwrap()).unwrap().left_out, [iid("full")]);
}
