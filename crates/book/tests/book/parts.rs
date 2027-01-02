//! Parts (L4): a solid is a record in the book that names a figure's closed paths, a depth and where it stands. The
//! book keeps it as it keeps a sheet: versioned, undone, merged and written the same way.

use crate::common::p;
use ludwig_book::edit::{Edit, EditError, History, Stamp, commit, merge, redo, undo};
use ludwig_book::frame::Frame;
use ludwig_book::model::{
    Anchor, Body, Book, By, Definition, End, Finish, How, ItemId, PartId, Path, Pen, PlaceId, Rim, SheetId, SheetKind,
    Shell, Turn, WHOLE_TURN, With,
};
use ludwig_book::refs::CurveRef;
use ludwig_book::{Point2, Point3, Vec3};
use ludwig_math::tol::Tol;
use ludwig_plane::path::{self, Span};

fn sid(id: &str) -> SheetId {
    SheetId(id.into())
}

pub fn iid(id: &str) -> ItemId {
    ItemId(id.into())
}

pub fn pid(id: &str) -> PartId {
    PartId(id.into())
}

pub fn st(nonce: u32) -> Stamp {
    Stamp { nonce, at_ms: 1_797_000_000_000 }
}

pub fn line(points: &[Point2]) -> Body {
    let spans: Vec<Span> = points[1..].iter().map(|&to| Span::Line { to }).collect();
    Body::Path(Path::new(path::Path::new(points[0], &spans, Tol::RESOLUTION).unwrap(), 1.0))
}

fn rectangle(a: Point2, b: Point2) -> Body {
    line(&[a, p(b.x, a.y), b, p(a.x, b.y), a])
}

pub fn add(id: &str, body: Body) -> Edit {
    Edit::Add { sheet: sid("plan"), id: iid(id), pen: Pen::default(), layer: None, body }
}

/// Six places, three across and two up.
fn places() -> Vec<Frame> {
    (0..6).map(|i| Frame::plan(Point3::new(1350.0 * f64::from(i % 3), 1750.0 * f64::from(i / 3), 0.0))).collect()
}

pub fn frame() -> Definition {
    Definition {
        name: "Frame".into(),
        of: sid("plan"),
        outline: iid("outline"),
        holes: vec![iid("opening")],
        how: How::Depth(90.0),
        places: places().into(),
        with: vec![],
        finish: Default::default(),
        halves: vec![],
        about: Default::default(),
    }
}

pub fn scene() -> (Book, History) {
    let (mut book, mut h) = (Book::new("Frame"), History::default());
    let sheet = |id: &str, anchor| Edit::AddSheet { id: sid(id), name: id.into(), kind: SheetKind::Paper, anchor };
    let edits = vec![
        sheet("plan", Anchor::View { view: "plan".into(), frame: Frame::plan(Default::default()) }),
        add("outline", rectangle(p(0.0, 0.0), p(1200.0, 1450.0))),
        add("opening", rectangle(p(110.0, 200.0), p(1090.0, 1380.0))),
        add("open", line(&[p(0.0, 0.0), p(5.0, 0.0), p(5.0, 5.0)])),
        sheet("page", Anchor::PAGE),
    ];
    commit(&mut book, &mut h, edits, st(1)).unwrap();
    (book, h)
}

#[test]
fn a_part_is_undone_and_changed_as_a_new_version() {
    let (mut book, mut h) = scene();
    commit(&mut book, &mut h, vec![Edit::AddPart { id: pid("a"), def: frame() }], st(2)).unwrap();
    assert_eq!(book.part(&pid("a")).unwrap().def, frame());

    // The drawing and the part change in one step, and one undo takes both back.
    let deeper = Definition { how: How::Depth(120.0), holes: vec![], ..frame() };
    let step = vec![
        Edit::Delete { sheet: sid("plan"), id: iid("opening") },
        Edit::SetPart { id: pid("a"), def: deeper.clone() },
    ];
    commit(&mut book, &mut h, step, st(3)).unwrap();
    assert_eq!(book.part(&pid("a")).unwrap().def, deeper);
    assert!(undo(&mut book, &mut h, st(4)));
    let part = book.part(&pid("a")).unwrap();
    assert_eq!((&part.def, part.meta.version, part.meta.nonce), (&frame(), 3, 4));
    assert!(!book.sheet(&sid("plan")).unwrap().item(&iid("opening")).unwrap().meta.deleted);
    assert!(redo(&mut book, &mut h, st(5)) && undo(&mut book, &mut h, st(6)));

    commit(&mut book, &mut h, vec![Edit::DeletePart { id: pid("a") }], st(7)).unwrap();
    assert!(book.part(&pid("a")).unwrap().meta.deleted);
    let gone = commit(&mut book, &mut h, vec![Edit::DeletePart { id: pid("a") }], st(8));
    assert_eq!(gone, Err(EditError::NoPart(pid("a"))));
    assert!(undo(&mut book, &mut h, st(9)) && !book.part(&pid("a")).unwrap().meta.deleted);
}

#[test]
fn a_book_without_parts_keeps_its_bytes_and_one_with_them_reads_back() {
    let (mut book, mut h) = scene();
    assert!(!book.to_json().contains("parts"));
    let edits = ["b", "a"].map(|id| Edit::AddPart { id: pid(id), def: frame() }).to_vec();
    commit(&mut book, &mut h, edits, st(2)).unwrap();
    let text = book.to_json();
    let back = Book::from_json(&text).unwrap();
    assert_eq!((&back, back.to_json()), (&book, text.clone()));
    assert_eq!(back.parts.iter().map(|p| p.meta.id.as_str()).collect::<Vec<_>>(), ["b", "a"], "in the order made");
    let twice = text.replace(r#""id":"a""#, r#""id":"b""#);
    assert!(Book::from_json(&twice).unwrap_err().to_string().contains("`b` appears twice"));
}

/// A place keeps its number when others go, also in the file, which says a number only where the order does not tell it. No
/// number is given twice, whichever place went last.
#[test]
fn a_place_keeps_its_number_and_no_other_gets_it() {
    let numbers = |def: &Definition| def.places.iter().map(|s| s.id.0).collect::<Vec<_>>();
    let written = |def: Definition| {
        let (mut book, mut h) = scene();
        commit(&mut book, &mut h, vec![Edit::AddPart { id: pid("a"), def }], st(2)).unwrap();
        let text = book.to_json();
        let back = Book::from_json(&text).unwrap();
        assert_eq!((&back, back.to_json()), (&book, text.clone()));
        (text, back.part(&pid("a")).unwrap().def.clone())
    };
    let (as_ever, mut def) = written(frame());
    assert_eq!(numbers(&def), [0, 1, 2, 3, 4, 5]);
    let stood = def.places.find(PlaceId(3)).unwrap().frame;
    def.places.take(PlaceId(1)).unwrap();
    assert!(def.places.take(PlaceId(1)).is_none());
    let (text, mut def) = written(def);
    assert_eq!((numbers(&def), def.places.find(PlaceId(3)).unwrap().frame), (vec![0, 2, 3, 4, 5], stood));
    def.places.take(PlaceId(5)).unwrap();
    let (_, mut def) = written(def);
    assert_eq!(def.places.add(stood), PlaceId(6), "5 was given before");
    assert_eq!(numbers(&written(def).1), [0, 2, 3, 4, 6]);

    assert!(!as_ever.contains("next_place") && !as_ever.contains(r#""id":0"#), "written as it was before: {as_ever}");
    let twice = text.replace(r#"{"id":2,"#, r#"{"id":3,"#);
    assert!(twice != text && Book::from_json(&twice).unwrap_err().to_string().contains("a number of its own"));
}

#[test]
fn copies_of_a_part_join_the_same_way_round_either_way() {
    let (base, _) = scene();
    let change = |edits: Vec<Edit>, nonce| {
        let mut book = base.clone();
        commit(&mut book, &mut History::default(), edits, st(nonce)).unwrap();
        book
    };
    let a = change(vec![Edit::AddPart { id: pid("a"), def: frame() }, Edit::AddPart { id: pid("x"), def: frame() }], 9);
    let deep = Definition { how: How::Depth(30.0), ..frame() };
    let b = change(vec![Edit::AddPart { id: pid("b"), def: frame() }, Edit::AddPart { id: pid("x"), def: deep }], 7);
    let (mut ab, mut ba) = (a.clone(), b.clone());
    assert_eq!((merge(&mut ab, &b), merge(&mut ba, &a)), (2, 1), "the lower nonce of `x` stays");
    assert_eq!(ab.parts, ba.parts);
    assert_eq!(ab.part(&pid("x")).unwrap().def.how, How::Depth(30.0));
    assert_eq!((merge(&mut ab, &a), merge(&mut ab, &b)), (0, 0));
}

#[test]
fn what_cannot_be_a_part_is_refused_by_reason_and_changes_nothing() {
    let (mut book, mut h) = scene();
    let edge_on = Frame::Plane { origin: Point3::default(), u: Vec3::new(1.0, 0.0, 0.0), v: Vec3::new(1.0, 0.0, 0.0) };
    let eye = Frame::Camera {
        eye: Point3::default(),
        forward: Vec3::new(1.0, 0.0, 0.0),
        up: Vec3::new(0.0, 0.0, 1.0),
        half_height: 1.0,
        shift: 0.0,
    };
    let before = book.clone();
    let mut try_ = |def: Definition| {
        let why = commit(&mut book, &mut h, vec![Edit::AddPart { id: pid("a"), def }], st(2)).unwrap_err();
        assert_eq!(book, before);
        why.to_string()
    };
    for (def, why) in [
        (Definition { name: " ".into(), ..frame() }, "needs a name"),
        (Definition { how: How::Depth(0.0), ..frame() }, "depth must be positive"),
        (Definition { how: How::Depth(f64::NAN), ..frame() }, "depth must be positive"),
        (Definition { places: vec![edge_on].into(), ..frame() }, "square axes"),
        (Definition { places: vec![eye].into(), ..frame() }, "stands on planes"),
        (Definition { of: sid("none"), ..frame() }, "no sheet `none`"),
        (Definition { of: sid("page"), ..frame() }, "a sheet on a plane"),
        (Definition { outline: iid("none"), ..frame() }, "no item `none`"),
        (Definition { outline: iid("open"), ..frame() }, "closed drafted paths"),
        (Definition { holes: vec![iid("outline")], ..frame() }, "different paths"),
        (Definition { holes: vec![iid("opening"), iid("opening")], ..frame() }, "different paths"),
    ] {
        let said = try_(def);
        assert!(said.contains(why), "{said}");
    }
    commit(&mut book, &mut h, vec![Edit::AddPart { id: pid("a"), def: frame() }], st(3)).unwrap();
    let again = commit(&mut book, &mut h, vec![Edit::AddPart { id: pid("a"), def: frame() }], st(4));
    assert_eq!(again, Err(EditError::Exists("a".into())));
    // A change is checked as a new part is.
    let flat = Edit::SetPart { id: pid("a"), def: Definition { how: How::Depth(-1.0), ..frame() } };
    assert!(matches!(commit(&mut book, &mut h, vec![flat], st(5)), Err(EditError::Invalid(_))));
    let none = commit(&mut book, &mut h, vec![Edit::SetPart { id: pid("b"), def: frame() }], st(6));
    assert_eq!(none, Err(EditError::NoPart(pid("b"))));
    assert_eq!(book.part(&pid("a")).unwrap().def, frame());
}

fn made_with(parts: &[(By, &str)]) -> Definition {
    Definition { with: parts.iter().map(|(by, id)| With { by: *by, part: pid(id), kept: false }).collect(), ..frame() }
}

#[test]
fn a_part_made_with_others_is_kept_undone_and_read_back() {
    let (mut book, mut h) = scene();
    let new = ["wall", "door", "pier"].map(|id| Edit::AddPart { id: pid(id), def: frame() }).to_vec();
    commit(&mut book, &mut h, new, st(2)).unwrap();
    assert!(!book.to_json().contains("with"), "a part alone keeps its bytes");
    let def = made_with(&[(By::Cut, "door"), (By::Join, "pier")]);
    commit(&mut book, &mut h, vec![Edit::SetPart { id: pid("wall"), def: def.clone() }], st(3)).unwrap();
    let text = book.to_json();
    assert!(text.contains(r#""with":[{"by":"cut","part":"door"},{"by":"join","part":"pier"}]"#), "{text}");
    assert_eq!(Book::from_json(&text).unwrap(), book);
    assert_eq!(Book::from_json(&book.of_parts().to_json()).unwrap().part(&pid("wall")).unwrap().def, def);
    assert!(undo(&mut book, &mut h, st(4)));
    assert_eq!(book.part(&pid("wall")).unwrap().def, frame());
    assert!(redo(&mut book, &mut h, st(5)));
    assert_eq!(book.part(&pid("wall")).unwrap().def, def);
}

#[test]
fn a_part_is_not_made_with_itself_one_that_is_gone_or_the_same_one_twice() {
    let (mut book, mut h) = scene();
    let new = ["wall", "door", "slot", "gone"].map(|id| Edit::AddPart { id: pid(id), def: frame() }).to_vec();
    commit(&mut book, &mut h, new, st(2)).unwrap();
    let step = vec![
        Edit::DeletePart { id: pid("gone") },
        Edit::SetPart { id: pid("wall"), def: made_with(&[(By::Cut, "door")]) },
        Edit::SetPart { id: pid("door"), def: made_with(&[(By::Cut, "slot")]) },
    ];
    commit(&mut book, &mut h, step, st(3)).unwrap();
    let before = book.clone();
    for (id, with, why) in [
        ("wall", vec![(By::Cut, "wall")], "with itself"),
        ("slot", vec![(By::Join, "wall")], "with itself"),
        ("slot", vec![(By::Join, "gone")], "gone"),
        ("slot", vec![(By::Join, "none")], "none"),
        ("wall", vec![(By::Cut, "door"), (By::Join, "door")], "once"),
    ] {
        let set = Edit::SetPart { id: pid(id), def: made_with(&with) };
        let said = commit(&mut book, &mut h, vec![set], st(4)).unwrap_err().to_string();
        assert!(said.contains(why), "{said}");
        assert_eq!(book, before);
    }
}

#[test]
fn a_hollow_part_with_eased_rims_is_kept_and_read_back_and_an_odd_size_is_refused() {
    let (mut book, mut h) = scene();
    commit(&mut book, &mut h, vec![Edit::AddPart { id: pid("a"), def: frame() }], st(2)).unwrap();
    assert!(!book.to_json().contains("finish"), "a plain part keeps its bytes");
    let shell = |thick, open: &[End]| Some(Shell { thick, open: open.to_vec() });
    let before = book.clone();
    for (finish, why) in [
        (Finish { shell: shell(0.0, &[]), ..Finish::default() }, "thickness must be positive"),
        (Finish { shell: shell(f64::NAN, &[]), ..Finish::default() }, "thickness must be positive"),
        (Finish { shell: shell(9.0, &[End::Back, End::Back]), ..Finish::default() }, "open at an end once"),
        (Finish { front: Some(Rim::Round(-1.0)), ..Finish::default() }, "size must be positive"),
        (Finish { back: Some(Rim::Cut(0.0)), ..Finish::default() }, "size must be positive"),
    ] {
        let set = Edit::SetPart { id: pid("a"), def: Definition { finish, ..frame() } };
        let said = commit(&mut book, &mut h, vec![set], st(3)).unwrap_err().to_string();
        assert!(said.contains(why), "{said}");
        assert_eq!(book, before);
    }
    let finish = Finish { shell: shell(10.0, &[End::Front]), front: Some(Rim::Round(5.0)), back: Some(Rim::Cut(3.0)) };
    let def = Definition { finish, ..frame() };
    commit(&mut book, &mut h, vec![Edit::SetPart { id: pid("a"), def: def.clone() }], st(3)).unwrap();
    let text = book.to_json();
    assert!(
        text.contains(r#""finish":{"shell":{"thick":10.0,"open":["front"]},"front":{"round":5.0},"back":{"cut":3.0}}"#)
    );
    let read = Book::from_json(&text).unwrap();
    assert_eq!((&read.part(&pid("a")).unwrap().def, read.to_json()), (&def, text));
    assert!(undo(&mut book, &mut h, st(4)));
    assert_eq!(book.part(&pid("a")).unwrap().def, frame());
}

#[test]
fn a_part_split_by_lines_is_kept_and_read_back_and_a_line_that_is_none_is_refused() {
    let (mut book, mut h) = scene();
    let joint = add("joint", line(&[p(600.0, 0.0), p(600.0, 1450.0)]));
    commit(&mut book, &mut h, vec![joint, Edit::AddPart { id: pid("a"), def: frame() }], st(2)).unwrap();
    assert!(!book.to_json().contains("halves"), "a whole part keeps its bytes");
    let half = |lines: &[&str]| Definition {
        halves: lines.iter().map(|id| ludwig_book::model::Half { line: iid(id), left: true }).collect(),
        ..frame()
    };
    let before = book.clone();
    for (lines, why) in [
        (&["outline"][..], "straight line"),
        (&["open"], "straight line"),
        (&["none"], "none"),
        (&["joint", "joint"], "once"),
    ] {
        let set = Edit::SetPart { id: pid("a"), def: half(lines) };
        let said = commit(&mut book, &mut h, vec![set], st(3)).unwrap_err().to_string();
        assert!(said.contains(why), "{said}");
        assert_eq!(book, before);
    }
    commit(&mut book, &mut h, vec![Edit::SetPart { id: pid("a"), def: half(&["joint"]) }], st(4)).unwrap();
    let text = book.to_json();
    assert!(text.contains(r#""halves":[{"line":"joint","left":true}]"#), "{text}");
    assert_eq!(Book::from_json(&text).unwrap(), book);
    // The solids are made from the least of the book, and the line is of it.
    assert!(book.of_parts().sheet(&sid("plan")).unwrap().item(&iid("joint")).is_some());
    let gone = vec![Edit::Delete { sheet: sid("plan"), id: iid("joint") }];
    let mut next = book.clone();
    commit(&mut next, &mut h, gone, st(5)).unwrap();
    let reach = ludwig_book::reach::Reach::between(&book, &next, &sid("plan"));
    assert_eq!(reach.parts.iter().map(|p| &p.id).collect::<Vec<_>>(), [&pid("a")]);
}

/// Turned about a side of a path of its figure, by its name.
fn turned(item: &str, span: usize, degrees: f64) -> Definition {
    rising(item, span, degrees, 0.0)
}

fn rising(item: &str, span: usize, degrees: f64, rise: f64) -> Definition {
    let turn = Turn { about: CurveRef { item: iid(item), span }, degrees, rise };
    Definition { how: How::Turn(turn), ..frame() }
}

/// The sign of what the solids are made from goes with [`Book::of_parts`]: another one where that is another, the same where it is the same.
#[test]
fn what_the_solids_are_made_from_is_known_by_its_sign() {
    let (mut book, mut h) = scene();
    let on = |id: &str, def| Edit::AddPart { id: pid(id), def };
    commit(&mut book, &mut h, vec![on("a", frame()), on("b", turned("open", 1, 90.0))], st(2)).unwrap();
    let mut was = (book.made_from(), book.of_parts().to_json());
    let mut alike = Vec::new();
    for (n, step) in ["line", "undo", "part", "undo", "redo", "named", "gone", "undo"].into_iter().enumerate() {
        let stamp = st(10 + n as u32);
        let edit = match step {
            "line" => add("beside", rectangle(p(50.0, 50.0), p(60.0, 60.0))),
            "part" => on("c", frame()),
            "named" => Edit::SetPart { id: pid("a"), def: Definition { name: "Another".into(), ..frame() } },
            _ => Edit::DeletePart { id: pid("b") },
        };
        match step {
            "undo" => assert!(undo(&mut book, &mut h, stamp)),
            "redo" => assert!(redo(&mut book, &mut h, stamp)),
            _ => commit(&mut book, &mut h, vec![edit], stamp).unwrap(),
        }
        let now = (book.made_from(), book.of_parts().to_json());
        assert_eq!(now.0 == was.0, now.1 == was.1, "{step}");
        alike.push(now.0 == was.0);
        was = now;
    }
    assert_eq!(alike, [true, true, false, false, false, false, false, false], "a line beside them makes no solid");
}

#[test]
fn a_turned_part_reads_back_and_takes_its_line_along() {
    let (mut book, mut h) = scene();
    let all = [turned("open", 1, WHOLE_TURN), turned("open", 0, -90.0), frame(), rising("open", 0, 900.0, -3000.0)];
    let edits = all.iter().zip(["a", "b", "c", "d"]).map(|(def, id)| Edit::AddPart { id: pid(id), def: def.clone() });
    commit(&mut book, &mut h, edits.collect(), st(2)).unwrap();
    let text = book.to_json();
    assert!(text.contains(r#""turn":{"about":{"item":"open","span":1}}"#), "{text}");
    assert!(text.contains(r#""turn":{"about":{"item":"open"},"degrees":-90.0}"#), "{text}");
    assert!(text.contains(r#""turn":{"about":{"item":"open"},"degrees":900.0,"rise":-3000.0}"#), "{text}");
    assert!(text.contains(r#""holes":["opening"],"depth":90.0,"places""#), "{text}");
    let back = Book::from_json(&text).unwrap();
    assert_eq!(back.parts.iter().map(|p| p.def.clone()).collect::<Vec<_>>(), all);
    // The least of the book that makes the parts holds the line too.
    let least = book.of_parts();
    assert!(least.sheet(&sid("plan")).unwrap().item(&iid("open")).is_some());
    let neither = text.replace(r#""depth":90.0,"#, "");
    assert!(Book::from_json(&neither).unwrap_err().to_string().contains("depth"));
}

#[test]
fn a_part_is_turned_about_a_straight_line_of_its_figure_alone() {
    let (mut book, mut h) = scene();
    let round = ludwig_plane::curve::Circle::new(p(9.0, 9.0), 3.0, Tol::RESOLUTION).unwrap();
    let round = add("round", Body::Path(Path::new(path::Path::from_circle(round, Tol::RESOLUTION).unwrap(), 1.0)));
    commit(&mut book, &mut h, vec![round], st(2)).unwrap();
    for (def, why) in [
        (turned("open", 0, 0.0), "up to 360 degrees"),
        (turned("open", 0, 361.0), "up to 360 degrees"),
        (turned("open", 0, f64::NAN), "up to 360 degrees"),
        (rising("open", 0, 0.0, 5.0), "up to 100 times"),
        (rising("open", 0, -36_001.0, 5.0), "up to 100 times"),
        (rising("open", 0, 90.0, f64::INFINITY), "up to 100 times"),
        (turned("open", 7, 90.0), "a straight line of its figure"),
        (turned("round", 0, 90.0), "a straight line of its figure"),
        (turned("none", 0, 90.0), "no item `none`"),
    ] {
        let edit = Edit::AddPart { id: pid("a"), def };
        let said = commit(&mut book, &mut h, vec![edit], st(3)).unwrap_err().to_string();
        assert!(said.contains(why), "{said}");
    }
}
