//! Marks that point at one thing (F4): a level mark, whose number is the height of its point in the figure's own
//! coordinates, and a leader, whose words are typed.

use crate::common::p;
use crate::views::{add, iid, place, sheet, sid, st};
use ludwig_book::dimension;
use ludwig_book::dxf::{dxf, read::read};
use ludwig_book::edit::{Edit, History, commit, undo};
use ludwig_book::frame::Frame;
use ludwig_book::model::{Anchor, Body, Book, Dimension, DimensionKind, Number, Path, Place, View};
use ludwig_book::refs::CurveRef;
use ludwig_book::{Point2, Point3, Vec2, scale};
use ludwig_math::tol::Tol;
use ludwig_plane::path::{self, Span};
use ludwig_plane::snap::On;

const UP: Vec2 = Vec2 { x: 0.0, y: 1.0 };

fn line(from: Point2, to: Point2) -> path::Path {
    path::Path::new(from, &[Span::Line { to }], Tol::RESOLUTION).unwrap()
}

fn start(item: &str) -> On<CurveRef> {
    On::End { curve: CurveRef { item: iid(item), span: 0 }, t: 0.0 }
}

/// A figure with one floor line 2,700 above its zero, and a page that shows it at 1:50 with its zero at (20, 30).
fn scene() -> (Book, History) {
    let (mut book, mut h) = (Book::new("Levels"), History::default());
    let plan = Anchor::View { view: "plan".into(), frame: Frame::plan(Point3::new(0.0, 0.0, 0.0)) };
    let floor = Body::Path(Path::new(line(p(0.0, 2700.0), p(4000.0, 2700.0)), 1.0));
    let edits = vec![
        sheet("f", plan),
        add("f", "floor", floor),
        sheet("p", Anchor::PAGE),
        add("p", "v", Body::View(View::whole(sid("f"), 50.0))),
        place("p", "v", Place::translate(Vec2::new(20.0, 30.0))),
    ];
    commit(&mut book, &mut h, edits, st(1)).unwrap();
    (book, h)
}

/// A level mark on the floor's start, through the view or in the figure itself.
fn level(through: bool) -> Body {
    let (a, b, at) = if through {
        (p(20.0, 84.0), p(20.0, 30.0), p(10.0, 84.0))
    } else {
        (p(0.0, 2700.0), p(0.0, 0.0), p(-500.0, 2700.0))
    };
    Body::Dimension(Dimension {
        kind: DimensionKind::Level(UP),
        at: Some(at),
        on: Box::new([Some(start("floor")), None, None]),
        through: through.then(|| iid("v")),
        number: Number::Plain,
        ..Dimension::new(a, b, String::new(), 3.5, 0.25)
    })
}

fn leader(text: &str) -> Dimension {
    Dimension {
        kind: DimensionKind::Leader,
        on: Box::new([Some(start("floor")), None, None]),
        ..Dimension::new(p(0.0, 2700.0), p(-400.0, 3000.0), text.into(), 100.0, 1.0)
    }
}

fn middle(slot: &dimension::Slot) -> Point2 {
    slot.corners[0].midpoint(slot.corners[2])
}

fn laid(book: &Book, on: &str, id: &str) -> Dimension {
    let item = book.sheet(&sid(on)).unwrap().item(&iid(id)).unwrap();
    let Body::Dimension(d) = &item.body else { panic!("{id} is a dimension") };
    d.placed(&item.place)
}

fn lift(book: &mut Book, h: &mut History, y: f64, nonce: u32) {
    let path = line(p(0.0, y), p(4000.0, y));
    commit(book, h, vec![Edit::Reshape { sheet: sid("f"), id: iid("floor"), path }], st(nonce)).unwrap();
}

#[test]
fn a_height_reads_in_metres_with_its_sign() {
    let read = [2700.0, 0.0, -0.2, -150.0, 12_345.6].map(scale::level);
    assert_eq!(read, ["+2.700", "±0.000", "±0.000", "-0.150", "+12.346"]);
}

#[test]
fn a_level_mark_reads_the_figure_s_height_there_and_through_a_view_and_follows_its_line() {
    let (mut book, mut h) = scene();
    commit(&mut book, &mut h, vec![add("f", "own", level(false)), add("p", "seen", level(true))], st(2)).unwrap();
    let read = |book: &Book| [laid(book, "f", "own").text, laid(book, "p", "seen").text];
    assert_eq!(read(&book), ["+2.700", "+2.700"]);
    lift(&mut book, &mut h, -150.0, 3);
    assert_eq!(read(&book), ["-0.150", "-0.150"], "below the zero");
    assert!((laid(&book, "p", "seen").a - p(20.0, 27.0)).length() < 1e-9);
    lift(&mut book, &mut h, 0.0, 4);
    assert_eq!(read(&book), ["±0.000", "±0.000"], "a point on the zero is a height too");
    assert!(undo(&mut book, &mut h, st(5)));
    assert_eq!(read(&book), ["-0.150", "-0.150"], "one step");
}

#[test]
fn moving_or_turning_the_view_or_moving_the_mark_leaves_the_height_the_figure_s() {
    let (mut book, mut h) = scene();
    commit(&mut book, &mut h, vec![add("p", "seen", level(true))], st(2)).unwrap();
    let turned = Place { a: 0.0, b: 1.0, t: Vec2::new(120.0, 40.0) };
    commit(&mut book, &mut h, vec![place("p", "v", turned)], st(3)).unwrap();
    let d = laid(&book, "p", "seen");
    let DimensionKind::Level(up) = d.kind else { panic!("{:?}", d.kind) };
    assert!((up - Vec2::new(-1.0, 0.0)).length() < 1e-9 && (d.b - p(120.0, 40.0)).length() < 1e-9, "{d:?}");
    assert_eq!((d.text.as_str(), d.unresolved), ("+2.700", false));

    // Moved by itself it lets go of the line and reads where its point now is: 10 mm of paper are 500 mm.
    let (mut book, mut h) = scene();
    commit(&mut book, &mut h, vec![add("p", "seen", level(true))], st(2)).unwrap();
    commit(&mut book, &mut h, vec![place("p", "seen", Place::translate(Vec2::new(0.0, 10.0)))], st(3)).unwrap();
    let d = laid(&book, "p", "seen");
    assert_eq!((d.text.as_str(), d.on[0].is_some(), d.unresolved), ("+3.200", false, false));
}

#[test]
fn a_leader_keeps_its_words_and_its_point_follows() {
    let (mut book, mut h) = scene();
    commit(&mut book, &mut h, vec![add("f", "says", Body::Dimension(leader("Oak, oiled")))], st(2)).unwrap();
    lift(&mut book, &mut h, 2400.0, 3);
    let d = laid(&book, "f", "says");
    assert_eq!((d.text.as_str(), d.a, d.b), ("Oak, oiled", p(0.0, 2400.0), p(-400.0, 3000.0)));
    commit(&mut book, &mut h, vec![Edit::Delete { sheet: sid("f"), id: iid("floor") }], st(4)).unwrap();
    let d = laid(&book, "f", "says");
    assert_eq!((dimension::shown(&d).as_str(), d.unresolved), ("Oak, oiled", true), "its words are still true");
}

#[test]
fn both_go_through_the_file_and_a_mark_without_a_place_is_refused() {
    let (mut book, mut h) = scene();
    let edits = vec![
        add("p", "seen", level(true)),
        add("f", "own", level(false)),
        add("f", "says", Body::Dimension(leader("Oak"))),
    ];
    commit(&mut book, &mut h, edits, st(2)).unwrap();
    assert_eq!(Book::from_json(&book.to_json()).unwrap(), book);
    let Body::Dimension(d) = level(false) else { panic!() };
    let bare = Body::Dimension(Dimension { at: None, ..d });
    assert!(commit(&mut book, &mut h, vec![add("f", "bare", bare)], st(3)).is_err());
}

#[test]
fn a_leader_s_words_and_a_level_s_number_stand_on_the_side_away_from_the_point_and_read_upright() {
    let say = |b: Point2| Dimension { b, ..leader("Oak") };
    for (b, side) in [(p(-400.0, 3000.0), -1.0), (p(400.0, 3000.0), 1.0)] {
        let d = say(b);
        let slot = dimension::slot(&d);
        let mid = middle(&slot);
        assert!((mid.x - b.x) * side > 0.0 && mid.y > b.y, "{mid:?}");
        assert!((slot.along.vec() - Vec2::new(1.0, 0.0)).length() < 1e-12);
        let marks = dimension::marks(&d);
        assert_eq!((marks.lines.len(), marks.heads.len()), (2, 1));
        assert_eq!(marks.heads[0][0], d.a, "the arrow touches what is meant");
    }
    let Body::Dimension(d) = level(false) else { panic!() };
    let d = Dimension { text: "+2.700".into(), em: 100.0, ..d };
    let mid = middle(&dimension::slot(&d));
    assert!(mid.x < -500.0 && mid.y > 2700.0, "{mid:?}");
    assert!(dimension::marks(&d).lines.iter().any(|l| l.contains(&p(-500.0, 2700.0))), "its tip is level with it");
}

/// Another program has their lines, their arrow and their words, and so have we when the file comes back.
#[test]
fn both_leave_as_dxf_and_come_in_again_as_they_are_drawn() {
    let (mut book, mut h) = scene();
    let edits = vec![add("f", "own", level(false)), add("f", "says", Body::Dimension(leader("Oak")))];
    commit(&mut book, &mut h, edits, st(2)).unwrap();
    let out = dxf(&book, book.sheet(&sid("f")).unwrap()).unwrap();
    let told: Vec<_> = out.lost.iter().map(|l| l.1).collect();
    assert_eq!(told, ["a level mark, kept as its lines and its number", "a leader, kept as its lines and its words"]);
    let back = read(std::str::from_utf8(&out.bytes).unwrap(), None).unwrap();
    let words: Vec<_> =
        back.items.iter().filter_map(|i| if let Body::Note(n) = &i.body { Some(&*n.text) } else { None }).collect();
    assert_eq!(words, ["+2.700", "Oak"]);
    let of = |kind: fn(&Body) -> bool| back.items.iter().filter(|i| kind(&i.body)).count();
    // The floor, the mark's four lines and the leader's two; its arrow.
    assert_eq!((of(|b| matches!(b, Body::Path(_))), of(|b| matches!(b, Body::Hatch(_)))), (7, 1));
    assert!(back.unread.is_empty());
}
