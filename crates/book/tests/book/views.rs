//! A placed view (L1) and dimensions through it (L2): one figure on a work plane, shown on paper at 1:50 and at 1:10. The figure is the flat frame of
//! docs/KERNEL.md: 1,200 × 1,450 mm around an opening of 980 × 1,180 mm.

use crate::common::p;
use ludwig_book::cache::{Cache, Derived};
use ludwig_book::edit::{Edit, EditError, History, Stamp, commit, undo};
use ludwig_book::frame::Frame;
use ludwig_book::hatch::Pattern;
use ludwig_book::hit::{Bounds, Shape, Take, lasso};
use ludwig_book::model::{
    Anchor, Body, Book, Dimension, DimensionKind, Edge, Fill, Hatch, ItemId, Line, Note, Number, Path, Pen, Place,
    Rect, Section, SheetId, SheetKind, View,
};
use ludwig_book::page::svg::svg;
use ludwig_book::page::{Ink, Page};
use ludwig_book::paint::Geom;
use ludwig_book::placed;
use ludwig_book::refs::CurveRef;
use ludwig_book::view::CSS_PX_PER_MM;
use ludwig_book::{Point2, Point3, Vec2, Vec3};
use ludwig_material::pattern::Family;
use ludwig_math::sorted::sort_by;
use ludwig_math::tol::Tol;
use ludwig_plane::path::{self, Span};
use ludwig_plane::snap::On;

pub fn sid(id: &str) -> SheetId {
    SheetId(id.into())
}

pub fn iid(id: &str) -> ItemId {
    ItemId(id.into())
}

pub fn st(n: u32) -> Stamp {
    Stamp { nonce: n, at_ms: 1_797_000_000_000 }
}

fn corners(min: Point2, max: Point2) -> Vec<Point2> {
    vec![min, p(max.x, min.y), max, p(min.x, max.y)]
}

/// A closed rectangle as an exact path, drawn at a zoom of its own.
fn rectangle(min: Point2, max: Point2, scale: f64) -> Path {
    let c = corners(min, max);
    let spans = [c[1], c[2], c[3], c[0]].map(|to| Span::Line { to });
    Path::new(path::Path::new(c[0], &spans, Tol::RESOLUTION).unwrap(), scale)
}

pub fn add(sheet: &str, id: &str, body: Body) -> Edit {
    Edit::Add { sheet: sid(sheet), id: iid(id), pen: Pen::default(), layer: None, body }
}

pub fn place(sheet: &str, id: &str, place: Place) -> Edit {
    Edit::Place { sheet: sid(sheet), id: iid(id), place }
}

pub fn sheet(id: &str, anchor: Anchor) -> Edit {
    Edit::AddSheet { id: sid(id), name: id.into(), kind: SheetKind::Paper, anchor }
}

fn view(of: &str, scale: f64) -> Body {
    Body::View(View::whole(sid(of), scale))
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

/// A dimension of the opening's width, laid on the page through `view`: it names the opening's lower side in the figure.
fn width(book: &Book, view: &str) -> Body {
    let end = |t: f64| On::End { curve: CurveRef { item: iid("opening"), span: 0 }, t };
    let at = placed::onto(book.sheet(&sid("p")).unwrap().item(&iid(view)).unwrap()).unwrap();
    let (a, b) = (at.apply(p(110.0, 200.0)), at.apply(p(1090.0, 200.0)));
    Body::Dimension(Dimension {
        kind: DimensionKind::Linear((b - a) * (1.0 / (b - a).length())),
        at: Some(a.lerp(b, 0.5) - Vec2::new(0.0, 6.0)),
        on: Box::new([Some(end(0.0)), Some(end(1.0)), None]),
        through: Some(iid(view)),
        number: Number::Plain,
        ..Dimension::new(a, b, String::new(), 2.5, 0.25)
    })
}

/// The scene with the opening's width laid through both views, and a note on the paper.
fn dimensioned() -> (Book, History) {
    let (mut book, mut h) = scene();
    let note = Note {
        text: "Oak".into(),
        at: p(150.0, 20.0),
        em: 3.0,
        extent: Vec2::new(9.0, 4.0),
        sticky: None,
        lettered: false,
        typed: false,
    };
    let edits = vec![
        add("p", "d50", width(&book, "far")),
        add("p", "d10", width(&book, "near")),
        add("p", "note", Body::Note(note)),
    ];
    commit(&mut book, &mut h, edits, st(2)).unwrap();
    (book, h)
}

/// A dimension on the page as it lies there.
fn laid(book: &Book, id: &str) -> Dimension {
    let item = book.sheet(&sid("p")).unwrap().item(&iid(id)).unwrap();
    let Body::Dimension(d) = &item.body else { panic!("{id} is a dimension") };
    d.placed(&item.place)
}

fn read(book: &Book, id: &str) -> (String, f64) {
    let d = laid(book, id);
    (d.text.clone(), (d.a.distance(d.b) * 1e9).round() / 1e9)
}

fn widen(book: &mut Book, h: &mut History, nonce: u32) {
    let path = rectangle(p(100.0, 200.0), p(1100.0, 1380.0), 2.0).path;
    commit(book, h, vec![Edit::Reshape { sheet: sid("plan"), id: iid("opening"), path }], st(nonce)).unwrap();
}

#[test]
fn a_dimension_through_a_view_reads_model_millimetres_and_follows_the_figure() {
    let (mut book, mut h) = dimensioned();
    assert_eq!((read(&book, "d50"), read(&book, "d10")), (("980".into(), 19.6), ("980".into(), 98.0)));
    widen(&mut book, &mut h, 3);
    assert_eq!((read(&book, "d50"), read(&book, "d10")), (("1000".into(), 20.0), ("1000".into(), 100.0)));
    assert!(laid(&book, "d50").on[0].is_some());
    assert!(undo(&mut book, &mut h, st(4)));
    assert_eq!((read(&book, "d50"), read(&book, "d10")), (("980".into(), 19.6), ("980".into(), 98.0)), "one step");
}

#[test]
fn a_dimension_moves_and_turns_with_its_view_and_a_paper_note_stays() {
    let (mut book, mut h) = dimensioned();
    let note = book.sheet(&sid("p")).unwrap().item(&iid("note")).cloned();
    let (was, other) = (laid(&book, "d50"), laid(&book, "d10"));
    let step = Vec2::new(31.0, -4.0);
    commit(&mut book, &mut h, vec![place("p", "far", Place::translate(FAR.to_vec() + step))], st(3)).unwrap();
    let now = laid(&book, "d50");
    assert!(near(now.a, was.a + step) && near(now.b, was.b + step) && near(now.at.unwrap(), was.at.unwrap() + step));
    assert_eq!((now.text.as_str(), now.on[0].is_some(), laid(&book, "d10")), ("980", true, other));
    // A quarter turn about the view's own origin: the line turns too, or the number would read its shadow.
    let turned = Place { a: 0.0, b: 1.0, t: FAR.to_vec() + step };
    commit(&mut book, &mut h, vec![place("p", "far", turned)], st(4)).unwrap();
    let now = laid(&book, "d50");
    assert!((now.b - now.a - Vec2::new(0.0, 19.6)).length() < 1e-9, "{now:?}");
    assert_eq!((now.text.as_str(), now.unresolved, now.on[0].is_some()), ("980", false, true));
    widen(&mut book, &mut h, 5);
    assert_eq!(read(&book, "d50"), ("1000".into(), 20.0), "and still follows the figure");
    assert_eq!(book.sheet(&sid("p")).unwrap().item(&iid("note")).cloned(), note);
}

#[test]
fn a_view_and_its_dimension_moved_together_move_once() {
    let (mut book, mut h) = dimensioned();
    let was = laid(&book, "d50");
    let step = Vec2::new(10.0, 5.0);
    let both =
        vec![place("p", "d50", Place::translate(step)), place("p", "far", Place::translate(FAR.to_vec() + step))];
    commit(&mut book, &mut h, both, st(3)).unwrap();
    let now = laid(&book, "d50");
    assert!(near(now.a, was.a + step) && now.on[0].is_some(), "{now:?}");
}

#[test]
fn a_dimension_moved_alone_lets_go_of_the_curve_and_still_reads_the_view_s_scale() {
    let (mut book, mut h) = dimensioned();
    commit(&mut book, &mut h, vec![place("p", "d50", Place::translate(Vec2::new(0.0, 3.0)))], st(3)).unwrap();
    let d = laid(&book, "d50");
    assert_eq!((d.text.as_str(), d.on[0].is_some(), d.unresolved), ("980", false, false));
    // It is still the view's: it goes where the view goes.
    let step = Vec2::new(7.0, 0.0);
    commit(&mut book, &mut h, vec![place("p", "far", Place::translate(FAR.to_vec() + step))], st(4)).unwrap();
    assert!(near(laid(&book, "d50").a, d.a + step));
    commit(&mut book, &mut h, vec![Edit::Delete { sheet: sid("p"), id: iid("far") }], st(5)).unwrap();
    assert!(laid(&book, "d50").unresolved, "with no view its number has no scale");
}

#[test]
fn a_lost_curve_figure_or_view_leaves_a_dimension_unresolved_until_undone() {
    let bare = rectangle(p(0.0, 0.0), p(9.0, 9.0), 1.0).path;
    let trim =
        Edit::RebuildPath { sheet: sid("plan"), id: iid("opening"), path: bare, kept: vec![None; 4], moved: vec![] };
    let gone = [
        ("the curve", trim, [true, true]),
        ("the path", Edit::Delete { sheet: sid("plan"), id: iid("opening") }, [true, true]),
        ("the figure", Edit::DeleteSheet { sheet: sid("plan") }, [true, true]),
        ("one view", Edit::Delete { sheet: sid("p"), id: iid("far") }, [true, false]),
    ];
    for (what, edit, lost) in gone {
        let (mut book, mut h) = dimensioned();
        let was = [laid(&book, "d50"), laid(&book, "d10")];
        commit(&mut book, &mut h, vec![edit], st(3)).unwrap();
        let now = [laid(&book, "d50"), laid(&book, "d10")];
        assert_eq!([now[0].unresolved, now[1].unresolved], lost, "{what}");
        assert_eq!((now[0].a, now[0].text.as_str()), (was[0].a, "980"), "{what}: it keeps its last place");
        assert!(undo(&mut book, &mut h, st(4)));
        assert_eq!([laid(&book, "d50"), laid(&book, "d10")], was, "{what}");
    }
}

#[test]
fn a_dimension_is_read_through_one_view_on_its_own_sheet() {
    let (book, _) = scene();
    let through = |view: &str| {
        let Body::Dimension(d) = width(&book, "far") else { unreachable!() };
        Body::Dimension(Dimension { through: Some(iid(view)), ..d })
    };
    for (on, view) in [("p", "gone"), ("plan", "far")] {
        assert_eq!(refused(vec![add(on, "d", through(view))]), EditError::NoItem(iid(view)));
    }
    let line = add("p", "line", Body::Path(rectangle(p(0.0, 0.0), p(9.0, 9.0), 1.0)));
    let why = refused(vec![line, add("p", "d", through("line"))]);
    assert!(matches!(why, EditError::Invalid(why) if why.contains("through a view")));
}

#[test]
fn a_dimension_through_a_view_goes_through_the_file_and_is_checked_against_the_figure() {
    let (book, _) = dimensioned();
    let text = book.to_json();
    assert!(text.contains(r#""through":"far""#));
    assert_eq!(Book::from_json(&text).unwrap(), book);
    // A file whose opening is not where the dimension says: the point stays and is not trusted.
    let mut moved = book.clone();
    let plan = moved.sheets.iter_mut().find(|s| s.head.meta.id == "plan").unwrap();
    let opening = plan.items.iter_mut().find(|i| i.meta.id == "opening").unwrap();
    opening.place = Place::translate(Vec2::new(40.0, 0.0));
    let read = Book::from_json(&moved.to_json()).unwrap();
    assert!(laid(&read, "d50").unresolved && laid(&read, "d10").unresolved);
}

#[test]
fn a_sheet_shows_with_those_it_can_lie_on() {
    let section =
        Frame::Plane { origin: Point3::new(0.0, 0.0, 0.0), u: Vec3::new(1.0, 0.0, 0.0), v: Vec3::new(0.0, 0.0, 1.0) };
    let table = |t: &str| Anchor::Table { table: t.into(), cells: "A1".into() };
    let on = [
        Anchor::PAGE,
        Anchor::Page { scale: Some(20.0) },
        Anchor::DrawingSheet { sheet: "a1".into() },
        plan(),
        Anchor::View { view: "another name".into(), frame: Frame::plan(Point3::new(0.0, 0.0, 0.0)) },
        Anchor::View { view: "plan".into(), frame: section },
        table("doors"),
        table("windows"),
    ];
    let kinds = [0, 0, 0, 1, 1, 2, 3, 4];
    for (a, i) in on.iter().zip(kinds) {
        for (b, j) in on.iter().zip(kinds) {
            assert_eq!(a.lies_with(b), i == j, "{a:?} {b:?}");
        }
    }
    let (book, _) = scene();
    let shown = |on: &str| book.shown(&sid(on)).map(|s| s.id().0).collect::<Vec<_>>();
    assert_eq!((shown("p"), shown("plan")), (vec!["p".to_string()], vec!["plan".to_string()]));
}

/// A sketch over a cut names the cut's view. Where another program left its 0,0 elsewhere in the plane, a book puts it on the cut's as it is
/// read, and every mark stays where it was in the model (7.8). In another plane, or with a solid made from it, it stays.
#[test]
fn a_sketch_beside_its_drawing_is_laid_over_it_as_the_book_is_read() {
    let read = |origin: &str| {
        let text = format!(
            r#"{{"format":"ludwig.sketch/1","project":"p","sheets":[
            {{"head":{{"meta":{{"id":"cut","version":1,"nonce":1,"order":"V","at_ms":1}},"name":"Plan","kind":"paper","anchor":{{"on":"view","view":"view:cut","frame":{{"kind":"plane","origin":[0,0,1000],"u":[1,0,0],"v":[0,1,0]}}}},"shows":{{"seen":"plan"}}}},"items":[]}},
            {{"head":{{"meta":{{"id":"over","version":1,"nonce":1,"order":"W","at_ms":1}},"name":"Sketch","kind":"trace","anchor":{{"on":"view","view":"view:cut","frame":{{"kind":"plane","origin":{origin},"u":[1,0,0],"v":[0,1,0]}}}},"rect":[0,0,500,400]}},
            "items":[{{"meta":{{"id":"line","version":1,"nonce":1,"order":"V","at_ms":1}},"medium":"pencil","size":1,"body":{{"kind":"path","scale":1,"start":[100,200],"spans":[{{"to":[300,200]}}]}}}}]}}]}}"#
        );
        Book::from_json(&text).unwrap()
    };
    let at = |book: &Book| {
        let sheet = book.sheet(&sid("over")).unwrap();
        let Anchor::View { frame, .. } = &sheet.head.anchor else { panic!("a view") };
        frame.to_world(sheet.items[0].place.apply(p(100.0, 200.0))).unwrap()
    };
    let book = read("[-4000,2500,1000]");
    let shown = |book: &Book| book.shown(&sid("over")).count();
    assert_eq!(shown(&book), 2, "the drawing shows under it");
    assert_eq!(at(&book), Point3::new(-3900.0, 2700.0, 1000.0), "and the mark stays where it is");
    let rect = book.sheet(&sid("over")).unwrap().head.rect.unwrap();
    assert_eq!((rect.min, rect.max), (p(-4000.0, 2500.0), p(-3500.0, 2900.0)));
    assert!(Book::from_json(&book.to_json()).unwrap() == book, "once is enough");
    assert_eq!(shown(&read("[0,0,1500]")), 1, "one in another plane stays there");
}
