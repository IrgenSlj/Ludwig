//! Only what changed travels to the solids: put together there, it is the book that would have been sent whole.

use crate::common::p;
use crate::parts::{add, frame, line, pid, scene, st};
use ludwig_book::edit::{Edit, History, commit, redo, undo};
use ludwig_book::least::MadeFrom;
use ludwig_book::least::travel::{lines, sign, tried};
use ludwig_book::model::{Book, Definition};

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
