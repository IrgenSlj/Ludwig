//! Kept views (W2a): a place to look at the solids from is named, kept in the book, changed and taken back like the rest
//! of it. A book without one keeps its bytes.

use ludwig_book::Point3;
use ludwig_book::dress::{Dress, Style};
use ludwig_book::edit::{Edit, EditError, History, Stamp, commit, merge, undo};
use ludwig_book::eye::{EyeDef, EyeId, LENS, Stand};
use ludwig_book::inspect::Changes;
use ludwig_book::layer::{LayerDef, LayerId};
use ludwig_book::model::Book;

fn st(nonce: u32) -> Stamp {
    Stamp { nonce, at_ms: 1_797_000_000_000 }
}

pub fn eid(id: &str) -> EyeId {
    EyeId(id.into())
}

const STREET: Stand = Stand {
    middle: Point3::new(3000.0, 2000.1, 1600.0),
    turn: 239.9,
    tilt: 0.0,
    height: 6543.21,
    perspective: true,
    lens: LENS,
    upright: false,
    format: None,
};

fn def(name: &str) -> EyeDef {
    EyeDef::new(name, STREET)
}

pub fn add(id: &str, name: &str) -> Edit {
    Edit::AddEye { id: eid(id), def: def(name) }
}

#[test]
fn a_view_is_kept_changed_removed_and_taken_back() {
    let (mut book, mut h) = (Book::new("Eyes"), History::default());
    let bare = book.to_json();
    assert!(!bare.contains("eyes"), "a book without one keeps its bytes");
    commit(&mut book, &mut h, vec![add("a", "From the street")], st(1)).unwrap();
    let text = book.to_json();
    let kept = r#""name":"From the street","stand":{"middle":[3000.0,2000.1,1600.0],"turn":239.9,"tilt":0.0,"height":6543.21,"perspective":true}"#;
    assert!(text.contains(kept), "{text}");
    assert_eq!(Book::from_json(&text).unwrap(), book, "every number comes back as it was");
    assert_eq!(book.eye_named(" from THE street ", None).unwrap().id(), eid("a"));

    let from_above = Stand { tilt: 90.0, perspective: false, ..STREET };
    let white = Dress { style: Style::White, ..Dress::default() };
    let above = EyeDef { dress: white, ..EyeDef::new("Roof", from_above) };
    commit(&mut book, &mut h, vec![Edit::SetEye { id: eid("a"), def: above.clone() }], st(2)).unwrap();
    assert_eq!(book.eye(&eid("a")).unwrap().def, above);
    assert_eq!(Book::from_json(&book.to_json()).unwrap(), book, "and what the solids look like");
    commit(&mut book, &mut h, vec![Edit::DeleteEye { id: eid("a") }], st(3)).unwrap();
    assert_eq!((book.live_eyes().count(), book.eye_named("Roof", None)), (0, None));
    assert!(undo(&mut book, &mut h, st(4)));
    assert_eq!(book.eye_named("Roof", None).unwrap().def, above);
    assert!(undo(&mut book, &mut h, st(5)) && undo(&mut book, &mut h, st(6)));
    assert_eq!(book.live_eyes().count(), 0);
}

/// The order of the kept views is the order they are shown in: it moves, is taken back and comes back from the file.
#[test]
fn kept_views_are_sorted_and_taken_back() {
    let (mut book, mut h) = (Book::new("Eyes"), History::default());
    commit(&mut book, &mut h, vec![add("a", "A"), add("b", "B"), add("c", "C")], st(1)).unwrap();
    let names = |b: &Book| b.live_eyes().map(|e| e.def.name.clone()).collect::<String>();
    let to = |id: &str, after: Option<&str>| vec![Edit::MoveEye { id: eid(id), after: after.map(eid) }];
    commit(&mut book, &mut h, to("c", None), st(2)).unwrap();
    assert_eq!(names(&book), "CAB");
    commit(&mut book, &mut h, to("c", Some("a")), st(3)).unwrap();
    assert_eq!(names(&book), "ACB");
    commit(&mut book, &mut h, to("a", Some("b")), st(4)).unwrap();
    assert_eq!(names(&book), "CBA");
    assert_eq!(Book::from_json(&book.to_json()).unwrap(), book);
    assert!(undo(&mut book, &mut h, st(5)));
    assert_eq!(names(&book), "ACB");
    let refused = commit(&mut book, &mut h, to("a", Some("a")), st(6)).unwrap_err();
    assert_eq!(refused, EditError::Invalid("a kept view cannot come after itself"));
    assert_eq!(commit(&mut book, &mut h, to("a", Some("x")), st(6)).unwrap_err(), EditError::NoEye(eid("x")));

    // Kept apart, two have one key; one put after the first of them comes after both.
    let (mut other, mut theirs) = (book.clone(), History::default());
    commit(&mut book, &mut h, vec![add("d", "D")], st(7)).unwrap();
    commit(&mut other, &mut theirs, vec![add("e", "E")], st(8)).unwrap();
    merge(&mut book, &other);
    assert_eq!(names(&book), "ACBDE");
    commit(&mut book, &mut h, to("a", Some("d")), st(9)).unwrap();
    assert_eq!(names(&book), "CBDEA");
}

#[test]
fn a_view_that_cannot_be_looked_from_is_refused() {
    let (mut book, mut h) = (Book::new("Eyes"), History::default());
    commit(&mut book, &mut h, vec![add("a", "Street")], st(1)).unwrap();
    let was = book.clone();
    let mut refused = |edit: Edit| {
        let said = commit(&mut book, &mut h, vec![edit], st(2)).unwrap_err();
        assert_eq!(book, was);
        said
    };
    assert_eq!(refused(add("a", "Other")), EditError::Exists("a".into()));
    let named = EditError::Invalid("another kept view has that name");
    assert_eq!(refused(add("b", "street")), named);
    assert_eq!(refused(add("b", "  ")), EditError::Invalid("a kept view needs a name"));
    assert_eq!(refused(Edit::SetEye { id: eid("b"), def: def("B") }), EditError::NoEye(eid("b")));
    assert_eq!(refused(Edit::DeleteEye { id: eid("b") }), EditError::NoEye(eid("b")));
    for stand in [
        Stand { height: 0.0, ..STREET },
        Stand { height: f64::INFINITY, ..STREET },
        Stand { tilt: 90.5, ..STREET },
        Stand { turn: f64::NAN, ..STREET },
        Stand { middle: Point3::new(f64::NAN, 0.0, 0.0), ..STREET },
        Stand { lens: 7.9, ..STREET },
        Stand { lens: f64::NAN, ..STREET },
        Stand { tilt: -60.5, upright: true, ..STREET },
        Stand { format: Some([3.0, 0.0]), ..STREET },
        Stand { format: Some([-3.0, -2.0]), ..STREET },
        Stand { format: Some([1.0, 10.5]), ..STREET },
    ] {
        let def = EyeDef::new("B", stand);
        assert!(matches!(refused(Edit::AddEye { id: eid("b"), def }), EditError::Invalid(_)), "{stand:?}");
    }
}

#[test]
fn views_kept_apart_are_both_there_after_a_merge_and_a_change_names_them() {
    let (mut one, mut h) = (Book::new("Eyes"), History::default());
    commit(&mut one, &mut h, vec![add("a", "Street")], st(1)).unwrap();
    let (before, mut other, mut theirs) = (one.clone(), one.clone(), History::default());
    commit(&mut one, &mut h, vec![add("b", "Garden")], st(2)).unwrap();
    commit(&mut other, &mut theirs, vec![add("c", "Roof")], st(3)).unwrap();
    let mut joined = one.clone();
    assert_eq!(merge(&mut joined, &other), 1);
    let mut back = other.clone();
    merge(&mut back, &one);
    let names = |b: &Book| b.live_eyes().map(|e| e.def.name.clone()).collect::<Vec<_>>();
    assert_eq!(names(&joined).len(), 3);
    assert_eq!(joined, back, "in whatever order they are joined");
    assert_eq!(Changes::between(&before, &one, "none").views, ["Garden"]);
    assert_eq!(one.of_parts().eyes, one.eyes, "3D gets them with the parts");
}

/// A kept view is a camera (CAM2): what it says beside where it stands is in the file only where it is not the usual.
#[test]
fn a_kept_view_keeps_its_lens_its_format_and_the_layers_it_leaves_out() {
    let (mut book, mut h) = (Book::new("Eyes"), History::default());
    let layer = |id: &str| LayerId(id.into());
    let new = |id: &str, name: &str| Edit::AddLayer { id: layer(id), def: LayerDef::new(name.into()) };
    commit(&mut book, &mut h, vec![new("l1", "Trees"), new("l2", "Cars"), add("a", "Street")], st(1)).unwrap();
    let plain = book.to_json();
    assert!(!["\"lens", "\"upright", "\"format\":[", "\"without"].iter().any(|f| plain.contains(f)), "{plain}");

    let stand = Stand { lens: 24.0, upright: true, tilt: 20.0, format: Some([3.0, 2.0]), ..STREET };
    let camera = EyeDef { without: vec![layer("l1")], ..EyeDef::new("Street", stand) };
    commit(&mut book, &mut h, vec![Edit::SetEye { id: eid("a"), def: camera.clone() }], st(2)).unwrap();
    let text = book.to_json();
    assert!(text.contains(r#""perspective":true,"lens":24.0,"upright":true,"format":[3.0,2.0]}"#), "{text}");
    assert!(text.contains(r#""without":["l1"]"#), "{text}");
    assert_eq!(Book::from_json(&text).unwrap(), book);

    // A layer it leaves out may go; one that is not there can't be left out anew.
    commit(&mut book, &mut h, vec![Edit::DeleteLayer { id: layer("l1") }], st(3)).unwrap();
    let renamed = EyeDef { name: "Lane".into(), ..camera.clone() };
    commit(&mut book, &mut h, vec![Edit::SetEye { id: eid("a"), def: renamed }], st(4)).unwrap();
    let gone = EyeDef { without: vec![layer("l1")], ..def("B") };
    let said = commit(&mut book, &mut h, vec![Edit::AddEye { id: eid("b"), def: gone }], st(5)).unwrap_err();
    assert!(matches!(said, EditError::NoLayer(_)), "{said:?}");
    // From straight above no line is upright: such a view is parallel.
    let above = Stand { tilt: 90.0, upright: true, perspective: false, ..STREET };
    commit(&mut book, &mut h, vec![Edit::AddEye { id: eid("b"), def: EyeDef::new("Roof", above) }], st(6)).unwrap();
}
