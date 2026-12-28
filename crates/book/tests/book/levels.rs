//! Levels (G2, V156): a project names its heights, and a part says which it stands on. Where nobody said, its foot tells.

use crate::common::p;
use crate::parts::{add, frame, iid, line, pid, scene, st};
use ludwig_book::about::{About, Role, Said};
use ludwig_book::edit::{Edit, EditError, History, commit, merge, undo};
use ludwig_book::facts::{Fact, Question};
use ludwig_book::frame::Frame;
use ludwig_book::inspect::Changes;
use ludwig_book::json;
use ludwig_book::level::{LevelDef, LevelId};
use ludwig_book::model::{Book, Definition, How, PlaceId};
use ludwig_book::{Point3, Vec3};

fn lid(id: &str) -> LevelId {
    LevelId(id.into())
}

fn named(name: &str, height: f64) -> LevelDef {
    LevelDef { name: name.into(), height }
}

fn level(id: &str, name: &str, height: f64) -> Edit {
    Edit::AddLevel { id: lid(id), def: named(name, height) }
}

fn at(z: f64) -> Frame {
    Frame::plan(Point3::new(0.0, 0.0, z))
}

/// Said of the part `id` at each of its places.
fn stands(book: &Book, id: &str) -> Vec<Option<String>> {
    let part = book.part(&pid(id)).unwrap();
    let said = |place| match Fact::Level.of(book, part, Some(place)) {
        Some(Said::Text(name)) => Some(name),
        None => None,
        odd => panic!("{odd:?}"),
    };
    part.def.places.iter().map(said).collect()
}

fn some(names: &[&str]) -> Vec<Option<String>> {
    names.iter().map(|n| (!n.is_empty()).then(|| (*n).to_owned())).collect()
}

#[test]
fn a_level_is_kept_changed_removed_and_taken_back() {
    let (mut book, mut h) = (Book::new("Levels"), History::default());
    assert!(!book.to_json().contains("levels"), "a book without one keeps its bytes");
    let bare = book.clone();
    commit(&mut book, &mut h, vec![level("a", "Ground", 0.0), level("b", "First", 2800.5)], st(1)).unwrap();
    let text = book.to_json();
    assert!(text.contains(r#""name":"First","height":2800.5}"#), "{text}");
    assert_eq!(Book::from_json(&text).unwrap(), book);
    assert_eq!(book.level_named(" FIRST ", None).unwrap().id(), lid("b"));
    let shown = Changes::between(&bare, &book, "none").levels;
    assert_eq!(shown, ["Ground", "First"]);

    commit(&mut book, &mut h, vec![Edit::SetLevel { id: lid("b"), def: named("Upper", 3000.0) }], st(2)).unwrap();
    commit(&mut book, &mut h, vec![Edit::DeleteLevel { id: lid("a") }], st(3)).unwrap();
    let names = |book: &Book| book.live_levels().map(|l| l.def.name.clone()).collect::<Vec<_>>();
    assert_eq!(names(&book), ["Upper"]);
    assert!(undo(&mut book, &mut h, st(4)) && undo(&mut book, &mut h, st(5)));
    assert_eq!(names(&book), ["Ground", "First"]);

    // Another copy of the book takes the levels made here.
    let mut other = bare;
    assert!(merge(&mut other, &book) >= 2);
    assert_eq!(names(&other), ["Ground", "First"]);
}

#[test]
fn a_level_that_cannot_be_is_refused() {
    let (mut book, mut h) = (Book::new("Levels"), History::default());
    commit(&mut book, &mut h, vec![level("a", "Ground", 0.0), level("b", "First", 2800.0)], st(1)).unwrap();
    let was = book.clone();
    for edit in [
        level("c", " ", 100.0),
        level("c", "ground", 100.0),
        level("c", "Terrace", f64::NAN),
        // Two at one height, and nobody could tell which a part stands on.
        level("c", "Terrace", 2800.0),
        Edit::SetLevel { id: lid("a"), def: named("First", 0.0) },
    ] {
        let said = commit(&mut book, &mut h, vec![edit.clone()], st(2)).unwrap_err();
        assert!(matches!(said, EditError::Invalid(_)), "{edit:?}: {said:?}");
    }
    for edit in [Edit::DeleteLevel { id: lid("c") }, Edit::SetLevel { id: lid("c"), def: named("Roof", 1.0) }] {
        assert_eq!(commit(&mut book, &mut h, vec![edit], st(2)).unwrap_err(), EditError::NoLevel(lid("c")));
    }
    assert_eq!(
        commit(&mut book, &mut h, vec![level("a", "Roof", 1.0)], st(2)).unwrap_err(),
        EditError::Exists("a".into())
    );
    assert_eq!(book, was);
}

#[test]
fn a_part_stands_on_the_level_under_its_foot_until_another_is_said() {
    let (mut book, mut h) = scene();
    let role = |role| About { role: Some(role), ..About::default() };
    // The outline is a wall's face, drawn upright: its foot is the lowest point of the outline, which lies at y 0.
    let upright = |z: f64| Frame::Plane {
        origin: Point3::new(0.0, 0.0, z),
        u: Vec3::new(1.0, 0.0, 0.0),
        v: Vec3::new(0.0, 0.0, 1.0),
    };
    // Seen from below, a depth goes down.
    let down = |z: f64| Frame::Plane {
        origin: Point3::new(0.0, 0.0, z),
        u: Vec3::new(0.0, 1.0, 0.0),
        v: Vec3::new(1.0, 0.0, 0.0),
    };
    let made = |id: &str, depth: f64, places: Vec<Frame>, about: About| {
        let def = Definition { name: id.into(), how: How::Depth(depth), places: places.into(), about, ..frame() };
        Edit::AddPart { id: pid(id), def }
    };
    let edits = vec![
        level("g", "Ground", 0.0),
        level("t", "Terrace", 900.0),
        level("f", "First", 2800.0),
        made("columns", 2600.0, vec![at(0.0), at(900.0), at(1500.0), at(2800.0), at(-300.0)], role(Role::Column)),
        made("walls", 100.0, vec![upright(2800.0), upright(2799.0)], role(Role::Wall)),
        // A slab is walked on: it carries the level at its top.
        made("slabs", 300.0, vec![at(2500.0), at(600.0), at(700.0)], role(Role::Slab)),
        made("hung", 300.0, vec![down(3000.0), down(3100.0)], role(Role::Beam)),
    ];
    commit(&mut book, &mut h, edits, st(2)).unwrap();
    assert_eq!(stands(&book, "columns"), some(&["Ground", "Terrace", "Terrace", "First", ""]));
    assert_eq!(stands(&book, "walls"), some(&["First", "Terrace"]));
    assert_eq!(stands(&book, "slabs"), some(&["First", "Terrace", "Terrace"]));
    assert_eq!(stands(&book, "hung"), some(&["Terrace", "First"]));

    // Said of the part, then of one place of it; a level that is gone since says nothing, and the foot tells again.
    let mut def = book.part(&pid("columns")).unwrap().def.clone();
    def.about.level = Some(lid("g"));
    def.places.about(PlaceId(1)).unwrap().level = Some(lid("f"));
    commit(&mut book, &mut h, vec![Edit::SetPart { id: pid("columns"), def }], st(3)).unwrap();
    assert_eq!(stands(&book, "columns"), some(&["Ground", "First", "Ground", "Ground", "Ground"]));
    let written = book.to_json();
    assert!(written.contains(r#""level":"f""#) && written.contains(r#""level":"g""#), "{written}");
    assert_eq!(Book::from_json(&written).unwrap(), book);
    let asked = |book: &Book, question: &str| -> Vec<(String, Vec<u32>)> {
        let found = book.asked(&json::from_str::<Question>(question).unwrap());
        found.into_iter().map(|(id, at)| (id.0, at.into_iter().map(|p| p.0).collect())).collect()
    };
    let one = vec![("columns".to_owned(), vec![1])];
    assert_eq!(asked(&book, r#"{"role":"column","level":"First"}"#), one);
    assert_eq!(asked(&book, r#"{"role":"column","level":"f"}"#), one, "a program knows it by its id");
    commit(&mut book, &mut h, vec![Edit::DeleteLevel { id: lid("g") }], st(4)).unwrap();
    assert_eq!(stands(&book, "columns"), some(&["", "First", "Terrace", "First", ""]));
    assert_eq!(asked(&book, r#"{"role":"column","level":null}"#), [("columns".to_owned(), vec![0, 4])]);

    let mut def = book.part(&pid("walls")).unwrap().def.clone();
    def.about.level = Some(lid("none"));
    let said = commit(&mut book, &mut h, vec![Edit::SetPart { id: pid("walls"), def }], st(5)).unwrap_err();
    assert_eq!(said, EditError::NoLevel(lid("none")));
}

#[test]
fn a_part_split_by_a_line_stands_on_what_is_left_of_it() {
    let (mut book, mut h) = scene();
    let upright = Frame::Plane { origin: Point3::ORIGIN, u: Vec3::new(1.0, 0.0, 0.0), v: Vec3::new(0.0, 0.0, 1.0) };
    let half = ludwig_book::model::Half { line: iid("split"), left: true };
    let def = Definition { places: vec![upright].into(), halves: vec![half], ..frame() };
    let edits = vec![
        level("g", "Ground", 0.0),
        level("s", "Sill", 500.0),
        add("split", line(&[p(-100.0, 600.0), p(5000.0, 600.0)])),
        Edit::AddPart { id: pid("wall"), def },
    ];
    commit(&mut book, &mut h, edits, st(2)).unwrap();
    assert_eq!(stands(&book, "wall"), some(&["Sill"]));
}
