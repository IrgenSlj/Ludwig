//! What travels between the session and the solids' module: only what changed of the book, put together there as the book that would have been sent
//! whole; and back the lines of the views, bit for bit.

use crate::common::p;
use crate::parts::{add, frame, line, pid, scene, st};
use ludwig_book::edit::{Edit, History, commit, redo, undo};
use ludwig_book::json;
use ludwig_book::layer::{LayerDef, LayerId};
use ludwig_book::least::MadeFrom;
use ludwig_book::least::travel::{lines, sign, tried};
use ludwig_book::model::{Book, Definition, PlaceId, SheetId, SheetKind};
use ludwig_book::section::{Built, Cut, Line, Loop};
use ludwig_math::tol::Tol;
use ludwig_plane::curve::{Circle, Way};
use ludwig_plane::path::{Path, Span};

/// What the other side has: the least of a book, and its sign.
fn sent(book: &Book) -> (Book, MadeFrom) {
    let (empty, none) = (Book::new(""), MadeFrom::default());
    empty.arrived(&none, &book.travels(&none, false)).unwrap().expect("all of it was sent")
}

fn two() -> (Book, History) {
    let (mut book, mut h) = scene();
    let on = ["a", "b"].map(|id| Edit::AddPart { id: pid(id), def: frame() }).to_vec();
    commit(&mut book, &mut h, on, st(2)).unwrap();
    (book, h)
}

#[test]
fn after_any_changes_it_is_the_book_sent_whole() {
    let (mut book, mut h) = two();
    let mut has = sent(&book);
    // Numbers that look random and are the same each time.
    let mut seed = 7_u64;
    let mut dice = |sides: u64| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) % sides
    };
    for n in 0..1000_u32 {
        let stamp = st(10 + n);
        let id = pid(["a", "b", "c", "d", "e"][dice(5) as usize]);
        let named = Definition { name: format!("Part {n}"), ..frame() };
        let edit = match dice(6) {
            0 => add(&format!("line {n}"), line(&[p(0.0, 0.0), p(f64::from(n), 5.0)])),
            1 => Edit::AddPart { id, def: named },
            2 => Edit::DeletePart { id },
            _ => Edit::SetPart { id, def: named },
        };
        // One that is refused changes nothing, and that travels as well.
        match dice(5) {
            0 => drop(undo(&mut book, &mut h, stamp)),
            1 => drop(redo(&mut book, &mut h, stamp)),
            _ => drop(commit(&mut book, &mut h, vec![edit], stamp)),
        }
        let message = book.travels(&has.1, false);
        assert_eq!(sign(&message), Some(book.made_from().bytes()));
        has = has.0.arrived(&has.1, &message).unwrap().unwrap_or_else(|| panic!("change {n} lacks something"));
        assert_eq!(has.0.to_json(), book.of_parts().to_json(), "change {n}");
        assert!(has.1 == book.made_from(), "change {n}");
    }
}

#[test]
fn only_the_part_that_changed_is_in_it() {
    let (mut book, mut h) = two();
    let has = book.made_from();
    let named = Definition { name: "Another".into(), ..frame() };
    commit(&mut book, &mut h, vec![Edit::SetPart { id: pid("a"), def: named }], st(3)).unwrap();
    let message = book.travels(&has, true);
    assert!(tried(&message) && !tried(&book.travels(&has, false)));
    let at = 5 + sign(&message).unwrap().len();
    let text = std::str::from_utf8(&message[at..]).unwrap();
    assert!(text.contains("Another") && !text.contains(r#""id":"b""#) && text.contains(r#""sheets":[]"#), "{text}");
}

#[test]
fn a_change_of_another_book_is_told_to_lack_something() {
    let (mut book, mut h) = two();
    let old = sent(&book);
    commit(&mut book, &mut h, vec![Edit::AddPart { id: pid("c"), def: frame() }], st(3)).unwrap();
    let between = book.made_from();
    let named = Definition { name: "Another".into(), ..frame() };
    commit(&mut book, &mut h, vec![Edit::SetPart { id: pid("a"), def: named }], st(4)).unwrap();
    assert!(old.0.arrived(&old.1, &book.travels(&between, false)).unwrap().is_none());
}

/// The sign may hold any byte, so the lines are looked for after it.
#[test]
fn the_lines_after_a_message_are_found() {
    let (book, _) = two();
    for mut message in [book.travels(&MadeFrom::default(), false), book.of_parts().to_json().into_bytes()] {
        let long = message.len();
        assert_eq!(lines(&message), long);
        message.extend_from_slice(b"\n[]\n{}");
        assert_eq!(lines(&message), long);
    }
}

#[test]
fn a_message_cut_short_is_refused() {
    let (book, _) = two();
    let none = MadeFrom::default();
    let message = book.travels(&none, false);
    for end in (0..message.len()).step_by(7) {
        let read = Book::new("").arrived(&none, &message[..end]);
        assert!(!matches!(read, Ok(Some(_))), "{end} bytes");
    }
}

/// The background of a sketch has a layer of its own, made as the sketch is left. No solid is another by it.
#[test]
fn a_layer_of_a_sketch_is_not_among_what_the_solids_are_made_from() {
    let (mut book, mut h) = two();
    let (plan, over) = (SheetId("plan".into()), SheetId("over".into()));
    let on = book.sheet(&plan).unwrap().head.anchor.clone();
    let trace = Edit::AddSheet { id: over.clone(), name: "Over".into(), kind: SheetKind::Trace, anchor: on };
    commit(&mut book, &mut h, vec![trace], st(3)).unwrap();
    let (was, sent) = (book.made_from(), book.of_parts().to_json());
    let layer = |id: &str, of: Option<&SheetId>| Edit::AddLayer {
        id: LayerId(id.into()),
        def: LayerDef { of: of.cloned(), ..LayerDef::new(id.into()) },
    };
    commit(&mut book, &mut h, vec![layer("behind", Some(&over))], st(4)).unwrap();
    assert!(book.made_from() == was && book.of_parts().to_json() == sent);
    commit(&mut book, &mut h, vec![layer("walls", None)], st(5)).unwrap();
    assert!(book.made_from() != was && book.of_parts().to_json() != sent, "a part may lie on this one");
}

#[test]
fn the_lines_of_a_view_go_over_bit_for_bit() {
    let new = |spans: &[Span]| Path::new(p(0.1, 1.0 / 3.0), spans, Tol::RESOLUTION).unwrap();
    let straight = Span::Line { to: p(1e6 / 7.0, -0.2) };
    let way = Way::Cubic { a: p(10.0, 20.0), b: p(30.0, -20.0) };
    let paths = [
        new(&[straight]),
        new(&[
            straight,
            Span::Line { to: p(5.0, 5.0) },
            Span::Arc { center: p(7.5, 5.0), to: p(10.0, 5.0), ccw: false },
        ]),
        new(&[Span::Arc { center: p(5.1, 1.0 / 3.0), to: p(10.1, 1.0 / 3.0), ccw: true }]),
        new(&[Span::Free { way, to: p(40.0, 0.0) }]),
        Path::from_circle(Circle::new(p(3.0, 4.0), 5.5, Tol::RESOLUTION).unwrap(), Tol::RESOLUTION).unwrap(),
    ];
    let line = |(n, path): (usize, &Path)| Line {
        part: pid("wall/é"),
        place: PlaceId(n as u32),
        faces: ["top", "side \"a\""][..n % 3 % 2 + n % 2].iter().map(|f| (*f).to_owned()).collect(),
        hidden: n % 2 == 1,
        depth: (n > 1).then_some(-0.1 * n as f64),
        path: path.clone(),
    };
    let cut = Cut {
        sheet: SheetId("front".into()),
        frame: None,
        loops: paths.iter().map(|path| Loop { part: pid("a"), place: PlaceId(7), path: path.clone() }).collect(),
        lines: paths.iter().enumerate().map(line).collect(),
        why: None,
    };
    let empty = Cut {
        sheet: SheetId("side".into()),
        loops: vec![],
        lines: vec![],
        why: Some("no solid".into()),
        ..cut.clone()
    };
    let built = Built { looks: vec![(SheetId("front".into()), 9)], ..Built::from(vec![cut, empty]) };
    let bytes = built.to_bytes();
    assert_eq!(Built::of_bytes(&bytes).unwrap(), built);
    assert_eq!(Built::of_bytes(json::to_string(&built).as_bytes()).unwrap(), built, "or as text");
    for end in 0..bytes.len() {
        assert!(Built::of_bytes(&bytes[..end]).is_err(), "{end} bytes");
    }
}
