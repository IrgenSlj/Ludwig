//! A line of one drawing stands in every view that all projects have (2.36, V413, V436): made by the book, never saved, and changed where
//! it is drawn.

use crate::common::p;
use crate::views::{iid, sid, st};
use ludwig_book::across::line_of;
use ludwig_book::edit::{Edit, EditError, History, commit, merge, redo, undo};
use ludwig_book::frame::Frame;
use ludwig_book::model::{Anchor, Body, Book, Item, Path, SheetKind};
use ludwig_book::part::{Definition, PartId};
use ludwig_book::pen::Pen;
use ludwig_book::placed::Seen;
use ludwig_book::section::{Shows, Side, standing};
use ludwig_book::{Point2, Point3};
use ludwig_math::tol::Tol;
use ludwig_plane::curve::Curve;
use ludwig_plane::path::{self, Span};

/// The eight, each by its side and what it shows; a section cuts at 0,0,0 here, as the book has no solids.
const SIDES: [(&str, Side); 4] =
    [("front", Side::Front), ("back", Side::Back), ("left", Side::Left), ("right", Side::Right)];

fn new() -> (Book, History) {
    let (mut book, mut h) = (Book::new("One model"), History::default());
    let plan = Anchor::View { view: "plan".into(), frame: Frame::plan(Point3::default()) };
    let mut edits = vec![Edit::AddSheet { id: sid("top"), name: "top".into(), kind: SheetKind::Paper, anchor: plan }];
    for (seen, kind) in [(Seen::Elevation, ""), (Seen::Section, "cut-")] {
        for (name, side) in SIDES {
            let (id, frame) = (sid(&format!("{kind}{name}")), side.plane(seen, [Point3::default(); 2]));
            edits.push(Edit::AddView { id: id.clone(), name: id.0.clone(), frame, shows: Shows::new(seen) });
            edits.push(Edit::StandView { sheet: id, side });
        }
    }
    commit(&mut book, &mut h, edits, st(1)).unwrap();
    (book, h)
}

fn drawn(sheet: &str, id: &str, from: Point2, spans: &[Span]) -> Edit {
    let body = Body::Path(Path::new(path::Path::new(from, spans, Tol::RESOLUTION).unwrap(), 1.0));
    Edit::Add { sheet: sid(sheet), id: iid(id), pen: Pen::default(), layer: None, body }
}

fn line(sheet: &str, id: &str, a: [f64; 2], b: [f64; 2]) -> Edit {
    drawn(sheet, id, p(a[0], a[1]), &[Span::Line { to: p(b[0], b[1]) }])
}

fn lift(sheet: &str, id: &str, high: f64) -> Edit {
    Edit::Lift { sheet: sid(sheet), id: iid(id), high: Some(high) }
}

/// What stands on `on` of the line `id` of `of`, in order.
fn stands<'a>(book: &'a Book, on: &str, of: &str, id: &str) -> Vec<&'a Item> {
    let sheet = book.sheet(&sid(on)).unwrap();
    sheet.live().filter(|i| line_of(sheet, &i.meta.id) == Some((of, id))).collect()
}

/// The ends of a follower on its view, and how high it says it lies.
fn ends(item: &Item) -> ([Point2; 2], Option<f64>) {
    let Body::Path(path) = &item.body else { panic!("a line follows as a path: {:?}", item.body) };
    ([path.path.start(), path.path.end()].map(|p| item.place.apply(p)), item.high)
}

fn one(book: &Book, on: &str, of: &str, id: &str) -> ([Point2; 2], Option<f64>) {
    let all = stands(book, on, of, id);
    assert_eq!(all.len(), 1, "{of} on {on}");
    ends(all[0])
}

/// Nothing of what follows is in the file, and what is read back has it all again.
fn holds(book: &Book) {
    let text = book.to_json();
    assert!(!text.contains("\"line/"), "a saved file has each line once");
    assert_eq!(Book::from_json(&text).unwrap(), *book, "what follows is told by the lines alone");
}

#[test]
fn a_line_of_the_plan_stands_in_all_eight() {
    let (mut book, mut h) = new();
    let edits = vec![line("top", "a", [1000.0, 200.0], [3000.0, 700.0]), lift("top", "a", 2500.0)];
    commit(&mut book, &mut h, edits, st(2)).unwrap();
    let seen = |x0: f64, x1: f64| [p(x0, 2500.0), p(x1, 2500.0)];
    // From the front x runs to the right, from the back to the left; from the right y does, from the left it runs back.
    assert_eq!(one(&book, "front", "top", "a"), (seen(1000.0, 3000.0), None), "it goes away from the eye");
    assert_eq!(one(&book, "back", "top", "a"), (seen(-3000.0, -1000.0), None));
    assert_eq!(one(&book, "right", "top", "a"), (seen(200.0, 700.0), None));
    assert_eq!(one(&book, "left", "top", "a"), (seen(-700.0, -200.0), None));
    // A section through 0,0,0 shows what lies beyond it.
    assert_eq!(one(&book, "cut-front", "top", "a").0, seen(1000.0, 3000.0));
    assert!(stands(&book, "cut-back", "top", "a").is_empty(), "it lies before that cut");
    assert!(stands(&book, "cut-right", "top", "a").is_empty());
    assert_eq!(one(&book, "cut-left", "top", "a").0, seen(-700.0, -200.0));
    assert!(stands(&book, "top", "top", "a").is_empty(), "where it is drawn it stands once");
    holds(&book);
}

#[test]
fn a_level_line_says_how_high_it_lies_over_a_view_and_one_seen_end_on_is_not_there() {
    let (mut book, mut h) = new();
    commit(&mut book, &mut h, vec![line("top", "a", [0.0, 400.0], [900.0, 400.0])], st(2)).unwrap();
    assert_eq!(one(&book, "front", "top", "a"), ([p(0.0, 0.0), p(900.0, 0.0)], Some(-400.0)), "400 behind 0,0,0");
    assert_eq!(one(&book, "back", "top", "a"), ([p(-900.0, 0.0), p(0.0, 0.0)], Some(400.0)));
    assert!(stands(&book, "left", "top", "a").is_empty());
    let on = |s: &str| book.sheet(&sid(s)).unwrap();
    assert!(
        SIDES.iter().all(|(s, side)| standing(&book, on(s)) == Some(*side)),
        "the views still go with the solids, and no line keeps them where they are"
    );
}

/// On a view that looks along it an arc is an arc; from its other side it is mirrored, and from the side a line, as far as it bulges.
#[test]
fn an_arc_stays_itself_or_becomes_as_wide_a_line() {
    let (mut book, mut h) = new();
    // Half a circle over 0,1000 of 1000 across, drawn on the front 300 before 0,0,0.
    let half = Span::Arc { center: p(2000.0, 1000.0), to: p(1500.0, 1000.0), ccw: true };
    let edits = vec![drawn("front", "a", p(2500.0, 1000.0), &[half]), lift("front", "a", 300.0)];
    commit(&mut book, &mut h, edits, st(2)).unwrap();
    let arc = |on: &str| {
        let all = stands(&book, on, "front", "a");
        let Body::Path(path) = &all[0].body else { panic!() };
        let [Curve::Arc(arc)] = path.path.curves() else { panic!("{on}: {path:?}") };
        let place = all[0].place;
        (place.apply(arc.center()), arc.radius(), place.apply(arc.at(0.5)), all[0].high)
    };
    assert_eq!(arc("back"), (p(-2000.0, 1000.0), 500.0, p(-2000.0, 1500.0), Some(-300.0)));
    assert_eq!(arc("cut-back").3, Some(-300.0), "behind the cut, seen from the back");
    assert!(stands(&book, "cut-front", "front", "a").is_empty(), "300 before the cut");
    assert_eq!(one(&book, "right", "front", "a").0, [p(-300.0, 1000.0), p(-300.0, 1500.0)]);
    assert_eq!(one(&book, "left", "front", "a").0, [p(300.0, 1000.0), p(300.0, 1500.0)]);
    holds(&book);
}

/// A curve that a section goes through shows there as far as it lies beyond the cut, in two lines where that is in two pieces.
#[test]
fn a_section_shows_what_of_a_line_lies_beyond_its_cut() {
    let (mut book, mut h) = new();
    let corner = [p(4000.0, -1000.0), p(4000.0, 3000.0), p(0.0, 3000.0), p(0.0, -1000.0)].map(|to| Span::Line { to });
    let ring = drawn("top", "room", p(0.0, -1000.0), &corner);
    let bow = Span::Arc { center: p(1000.0, 600.0), to: p(1800.0, 1200.0), ccw: true };
    let bow = drawn("top", "bow", p(200.0, 1200.0), &[bow]);
    commit(&mut book, &mut h, vec![ring, bow], st(2)).unwrap();
    assert_eq!(one(&book, "cut-front", "top", "room").0, [p(0.0, 0.0), p(4000.0, 0.0)]);
    assert_eq!(one(&book, "cut-right", "top", "room").0, [p(-1000.0, 0.0), p(3000.0, 0.0)], "its side on the cut");
    // A circle of 1000 about 1000,600 from up left by way of below to up right: y is under 0 from x 200 to 1800.
    let parts: Vec<_> = stands(&book, "cut-front", "top", "bow").into_iter().map(|i| ends(i).0).collect();
    assert_eq!(parts.len(), 2, "{parts:?}");
    let near = |[a, b]: [Point2; 2], x: [f64; 2]| a.distance(p(x[0], 0.0)) < 1e-6 && b.distance(p(x[1], 0.0)) < 1e-6;
    assert!(near(parts[0], [0.0, 200.0]) && near(parts[1], [1800.0, 2000.0]), "{parts:?}");
    assert_eq!(one(&book, "front", "top", "bow").0, [p(0.0, 0.0), p(2000.0, 0.0)], "an elevation shows all of it");
    holds(&book);
}

#[test]
fn it_goes_where_the_line_goes_back_and_forth() {
    let (mut book, mut h) = new();
    commit(&mut book, &mut h, vec![line("front", "a", [0.0, 0.0], [1000.0, 500.0])], st(2)).unwrap();
    let back = |book: &Book| one(book, "back", "front", "a").0;
    assert_eq!(back(&book), [p(0.0, 0.0), p(-1000.0, 500.0)]);
    let was = book.clone();
    commit(&mut book, &mut h, vec![lift("front", "a", 50.0)], st(3)).unwrap();
    assert_eq!(one(&book, "back", "front", "a").1, Some(-50.0));
    holds(&book);
    assert!(undo(&mut book, &mut h, st(4)));
    assert_eq!((back(&book), one(&book, "back", "front", "a").1), (back(&was), Some(0.0)));
    holds(&book);
    assert!(redo(&mut book, &mut h, st(5)));
    assert_eq!(one(&book, "back", "front", "a").1, Some(-50.0));
    commit(&mut book, &mut h, vec![Edit::Delete { sheet: sid("front"), id: iid("a") }], st(6)).unwrap();
    assert!(stands(&book, "back", "front", "a").is_empty());
    holds(&book);
    assert!(undo(&mut book, &mut h, st(7)));
    assert_eq!(back(&book), [p(0.0, 0.0), p(-1000.0, 500.0)]);
    // A drawing that is put away shows in no view, as in 3D.
    let hide = |hidden| Edit::SheetState { sheet: sid("front"), hidden, locked: false, opacity: 1.0 };
    commit(&mut book, &mut h, vec![hide(true)], st(8)).unwrap();
    assert!(stands(&book, "back", "front", "a").is_empty());
    commit(&mut book, &mut h, vec![hide(false)], st(9)).unwrap();
    assert_eq!(back(&book).len(), 2);
    holds(&book);
}

/// The outline of a solid is no line of the model: the solid's own lines stand for it, as in 3D.
#[test]
fn a_line_that_makes_a_solid_leaves_the_views_to_the_solid() {
    let (mut book, mut h) = new();
    let corner = [p(4000.0, 0.0), p(4000.0, 3000.0), p(0.0, 3000.0), p(0.0, 0.0)].map(|to| Span::Line { to });
    commit(&mut book, &mut h, vec![drawn("top", "ring", p(0.0, 0.0), &corner)], st(2)).unwrap();
    assert_eq!(stands(&book, "front", "top", "ring").len(), 1);
    let def = Definition {
        name: "Box".into(),
        of: sid("top"),
        outline: iid("ring"),
        places: vec![Frame::plan(Point3::default())].into(),
        holes: vec![],
        ..crate::parts::frame()
    };
    commit(&mut book, &mut h, vec![Edit::AddPart { id: PartId("box".into()), def }], st(3)).unwrap();
    assert!(stands(&book, "front", "top", "ring").is_empty());
    holds(&book);
    commit(&mut book, &mut h, vec![Edit::DeletePart { id: PartId("box".into()) }], st(4)).unwrap();
    assert_eq!(stands(&book, "front", "top", "ring").len(), 1);
}

#[test]
fn it_is_changed_where_it_is_drawn_and_nowhere_else() {
    let (mut book, mut h) = new();
    commit(&mut book, &mut h, vec![line("top", "a", [0.0, 0.0], [1000.0, 0.0])], st(2)).unwrap();
    let id = iid(&stands(&book, "front", "top", "a")[0].meta.id);
    let was = book.clone();
    for edit in [Edit::Delete { sheet: sid("front"), id: id.clone() }, lift("front", &id.0, 20.0)] {
        let why = commit(&mut book, &mut h, vec![edit], st(3)).unwrap_err();
        assert_eq!(why, EditError::Elsewhere("top".into()));
    }
    assert_eq!(book, was);
}

/// What stands there has the place in the order that its line has on its own drawing, which one of the view's own may have too.
#[test]
fn what_is_drawn_on_a_view_goes_above_one_that_stands_there_or_below() {
    let (mut book, mut h) = new();
    let on_front = |id: &str, y: f64| line("front", id, [0.0, y], [500.0, y]);
    commit(&mut book, &mut h, vec![line("top", "a", [0.0, 0.0], [1000.0, 0.0]), on_front("b", 10.0)], st(2)).unwrap();
    commit(&mut book, &mut h, vec![on_front("c", 20.0)], st(3)).unwrap();
    let id = iid(&stands(&book, "front", "top", "a")[0].meta.id);
    let order =
        |book: &Book| -> Vec<String> { book.sheet(&sid("front")).unwrap().live().map(|i| i.meta.id.clone()).collect() };
    assert_eq!(book.sheet(&sid("front")).unwrap().item(&id).unwrap().meta.order, {
        book.sheet(&sid("front")).unwrap().item(&iid("b")).unwrap().meta.order.clone()
    });
    let above = |of: &str| Edit::Above { sheet: sid("front"), id: iid("c"), of: iid(of) };
    commit(&mut book, &mut h, vec![above("b")], st(4)).unwrap();
    let at = |book: &Book, id: &str| order(book).iter().position(|i| i == id).unwrap();
    assert!(at(&book, "c") > at(&book, "b"));
    commit(&mut book, &mut h, vec![Edit::Lower { sheet: sid("front"), id: iid("c") }], st(5)).unwrap();
    assert_eq!(at(&book, "c"), 0);
    holds(&book);
}

#[test]
fn a_view_that_is_opened_later_and_a_copy_of_a_peer_have_them_too() {
    let (mut book, mut h) = new();
    let peer = book.clone();
    let (late, frame) = (sid("late"), Side::Front.plane(Seen::Elevation, [Point3::default(); 2]));
    let made = Edit::AddView { id: late.clone(), name: "late".into(), frame, shows: Shows::new(Seen::Elevation) };
    commit(&mut book, &mut h, vec![line("top", "a", [0.0, 0.0], [1000.0, 0.0])], st(2)).unwrap();
    commit(&mut book, &mut h, vec![made, Edit::StandView { sheet: late, side: Side::Front }], st(3)).unwrap();
    assert_eq!(one(&book, "late", "top", "a"), one(&book, "front", "top", "a"));
    assert!(undo(&mut book, &mut h, st(4)) && undo(&mut book, &mut h, st(5)) && redo(&mut book, &mut h, st(6)));
    assert!(redo(&mut book, &mut h, st(7)));
    assert_eq!(one(&book, "late", "top", "a"), one(&book, "front", "top", "a"));
    assert!(undo(&mut book, &mut h, st(8)));
    assert!(undo(&mut book, &mut h, st(9)), "the line goes");
    assert!(stands(&book, "back", "top", "a").is_empty());
    assert!(redo(&mut book, &mut h, st(10)));
    let mut theirs = peer;
    let mut own = History::default();
    commit(&mut theirs, &mut own, vec![line("back", "b", [0.0, 100.0], [700.0, 100.0])], st(20)).unwrap();
    assert!(merge(&mut theirs, &book) > 0);
    assert_eq!(one(&theirs, "back", "top", "a").0, [p(-1000.0, 0.0), p(0.0, 0.0)]);
    assert_eq!(one(&theirs, "cut-front", "back", "b").0, [p(0.0, 100.0), p(-700.0, 100.0)]);
    assert!(stands(&theirs, "left", "back", "b").is_empty(), "seen from its end it is a point");
    assert_eq!(merge(&mut theirs, &book), 0, "what follows is nobody's news");
    holds(&theirs);
}

/// A solid is made from what is drawn on its own drawing, and the refusal names that one.
#[test]
fn a_solid_is_made_of_the_line_itself_and_not_of_what_stands_for_it() {
    let (mut book, mut h) = new();
    let square = [p(2.0, 0.0), p(2.0, 2.0), p(0.0, 2.0), p(0.0, 0.0)].map(|to| Span::Line { to });
    commit(&mut book, &mut h, vec![drawn("back", "a", p(0.0, 0.0), &square)], st(2)).unwrap();
    let front = book.sheet(&sid("front")).unwrap();
    let stood = front.live().next().unwrap().meta.id.clone();
    let of = |sheet: &str, outline: &str| {
        let (name, of, places) = ("Box".into(), sid(sheet), vec![Frame::plan(Point3::default())].into());
        let def = Definition { name, of, outline: iid(outline), places, holes: vec![], ..crate::parts::frame() };
        vec![Edit::AddPart { id: PartId("box".into()), def }]
    };
    let why = commit(&mut book, &mut h, of("front", &stood), st(3)).unwrap_err();
    assert_eq!(why.to_string(), "this line is drawn on back: change it there");
    commit(&mut book, &mut h, of("back", "a"), st(4)).unwrap();
}
