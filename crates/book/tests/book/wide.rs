//! How wide a change is (V256): the things and the storeys it touches, each counted once.

use crate::common::p;
use crate::parts::{add, frame, iid, line, pid, scene, st};
use ludwig_book::Point3;
use ludwig_book::edit::{Edit, History, commit};
use ludwig_book::frame::Frame;
use ludwig_book::level::{LevelDef, LevelId};
use ludwig_book::model::{Body, Book, Definition, How, SheetId};
use ludwig_book::reach::Reach;
use ludwig_book::wide::Wide;

fn step(book: &Book, edits: Vec<Edit>) -> Book {
    let mut after = book.clone();
    commit(&mut after, &mut History::default(), edits, st(9)).unwrap();
    after
}

fn level(id: &str, height: f64) -> Edit {
    Edit::AddLevel { id: LevelId(id.into()), def: LevelDef { name: id.into(), height } }
}

/// Posts at these heights, a metre apart.
fn posts(heights: &[f64]) -> Definition {
    let at = |(i, &z): (usize, &f64)| Frame::plan(Point3::new(1000.0 * i as f64, 0.0, z));
    Definition { name: "Post".into(), places: heights.iter().enumerate().map(at).collect(), ..frame() }
}

/// Two storeys; three posts on the ground and one on the first floor.
fn house() -> Book {
    let part = Edit::AddPart { id: pid("post"), def: posts(&[0.0, 0.0, 0.0, 2800.0]) };
    step(&scene().0, vec![level("ground", 0.0), level("first", 2800.0), part])
}

/// The things, the storeys, and whether they matter.
fn wide(book: &Book, edits: Vec<Edit>) -> (usize, Vec<String>, bool) {
    let after = step(book, edits);
    let wide = Wide::between(book, &after, &Reach::between(book, &after, &SheetId("plan".into())));
    (wide.things, wide.storeys.iter().map(|l| l.0.clone()).collect(), wide.matters())
}

fn on(storeys: &[&str]) -> Vec<String> {
    storeys.iter().map(|s| (*s).to_owned()).collect()
}

#[test]
fn only_the_places_that_move_are_counted() {
    let book = house();
    let set = |heights: &[f64]| vec![Edit::SetPart { id: pid("post"), def: posts(heights) }];
    assert_eq!(wide(&book, set(&[100.0, 0.0, 0.0, 2800.0])), (1, on(&["ground"]), false));
    assert_eq!(wide(&book, set(&[0.0, 0.0, 0.0, 2900.0])), (1, on(&["first"]), false));
    assert_eq!(
        wide(&book, set(&[2800.0, 0.0, 0.0, 2800.0])),
        (1, on(&["ground", "first"]), true),
        "from one to the other"
    );
}

#[test]
fn another_shape_touches_every_place() {
    let book = house();
    let def = Definition { how: How::Depth(120.0), ..posts(&[0.0, 0.0, 0.0, 2800.0]) };
    assert_eq!(wide(&book, vec![Edit::SetPart { id: pid("post"), def }]), (4, on(&["ground", "first"]), true));
    // Through its outline: the outline is not a thing beside the posts.
    let round = line(&[p(0.0, 0.0), p(900.0, 0.0), p(900.0, 1450.0), p(0.0, 1450.0), p(0.0, 0.0)]);
    let Body::Path(path) = round else { unreachable!() };
    let redrawn = Edit::Reshape { sheet: SheetId("plan".into()), id: iid("outline"), path: path.path };
    assert_eq!(wide(&book, vec![redrawn.clone()]), (4, on(&["ground", "first"]), true));
    let moved = Edit::SetPart { id: pid("post"), def: posts(&[100.0, 0.0, 0.0, 2800.0]) };
    assert_eq!(wide(&book, vec![redrawn, moved]).0, 4, "one of them moved as well");
}

#[test]
fn more_than_twenty_things_are_many() {
    let book = house();
    let part = |n: usize| vec![Edit::AddPart { id: pid("more"), def: posts(&vec![0.0; n]) }];
    assert_eq!(wide(&book, part(20)), (20, on(&["ground"]), false));
    assert_eq!(wide(&book, part(21)), (21, on(&["ground"]), true));
    let lines =
        |n: usize| (0..n).map(|i| add(&format!("l{i}"), line(&[p(0.0, 0.0), p(1.0 + i as f64, 0.0)]))).collect();
    assert_eq!(wide(&book, lines(20)), (20, on(&[]), false));
    assert_eq!(wide(&book, lines(21)), (21, on(&[]), true));
}

#[test]
fn a_level_that_moves_is_a_storey_touched() {
    let book = house();
    let set = |id: &str, height| Edit::SetLevel { id: LevelId(id.into()), def: LevelDef { name: id.into(), height } };
    assert_eq!(wide(&book, vec![set("first", 2700.0)]), (0, on(&["first"]), false));
    assert_eq!(wide(&book, vec![set("ground", -100.0), set("first", 2700.0)]), (0, on(&["ground", "first"]), true));
}
