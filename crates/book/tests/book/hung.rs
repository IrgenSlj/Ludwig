//! Files and links that hang on a sketch (2.7).

use ludwig_book::edit::{Edit, History, Stamp, commit, undo};
use ludwig_book::hung::{Hung, Thing};
use ludwig_book::layer::{LayerDef, LayerId};
use ludwig_book::model::{Anchor, Book, SheetId, SheetKind};
use ludwig_book::{json, twin};

fn st(nonce: u32) -> Stamp {
    Stamp { nonce, at_ms: 1_797_000_000_000 }
}

fn sid(id: &str) -> SheetId {
    SheetId(id.into())
}

fn file(name: &str, digit: &str) -> Hung {
    Hung { name: name.into(), what: Thing::File { hash: digit.repeat(64), bytes: 1200 } }
}

fn link(to: &str) -> Hung {
    Hung { name: "a link".into(), what: Thing::Link(to.into()) }
}

fn scene(hung: Vec<Hung>) -> (Book, History) {
    let (mut book, mut h) = (Book::new("Sketches"), History::default());
    let sheet = |id: &str, kind| Edit::AddSheet { id: sid(id), name: id.into(), kind, anchor: Anchor::PAGE };
    let edits =
        vec![sheet("plan", SheetKind::Paper), sheet("one", SheetKind::Trace), Edit::Hang { sheet: sid("one"), hung }];
    commit(&mut book, &mut h, edits, st(1)).unwrap();
    (book, h)
}

fn on<'a>(book: &'a Book, id: &str) -> &'a [Hung] {
    &book.sheet(&sid(id)).unwrap().head.hung
}

#[test]
fn they_are_saved_with_the_sketch_and_their_bytes_are_asked_for() {
    let all = vec![file("brief.pdf", "b"), link("https://example.org/a"), file("plan.dwg", "a")];
    let (book, _) = scene(all.clone());
    let read = Book::from_json(&book.to_json()).unwrap();
    assert_eq!(on(&read, "one"), all);
    assert_eq!(read.media(), ["a".repeat(64), "b".repeat(64)]);
}

/// A project from before 2.7 names no `hung` and no `of` of a layer: it opens with neither, and is written as it was.
#[test]
fn a_file_from_before_opens_and_is_written_as_it_was() {
    let (mut book, mut h) = scene(vec![]);
    let walls = Edit::AddLayer { id: LayerId("walls".into()), def: LayerDef::new("Walls".into()) };
    commit(&mut book, &mut h, vec![walls], st(2)).unwrap();
    let old = book.to_json();
    assert!(!old.contains(r#""hung""#) && !old.contains(r#""of""#), "{old}");
    let read = Book::from_json(&old).unwrap();
    assert!(on(&read, "one").is_empty());
    assert_eq!(read.live_layers().map(|l| l.def.of.clone()).collect::<Vec<_>>(), [None]);
    assert_eq!(read.to_json(), old);
}

#[test]
fn a_copy_of_the_sketch_has_them_and_a_sketch_that_goes_takes_them_along() {
    let (mut book, mut h) = scene(vec![file("brief.pdf", "b")]);
    let edits = twin::sketch(&book, &sid("one"), &sid("two"), "two", || LayerId("new".into())).unwrap();
    commit(&mut book, &mut h, edits, st(2)).unwrap();
    assert_eq!(on(&book, "two"), on(&book, "one"));
    for (sheet, left) in [("one", 1), ("two", 0)] {
        commit(&mut book, &mut h, vec![Edit::DeleteSheet { sheet: sid(sheet) }], st(3)).unwrap();
        assert_eq!(book.media().len(), left);
    }
    assert!(undo(&mut book, &mut h, st(4)));
    assert_eq!(book.media().len(), 1);
}

#[test]
fn a_link_leads_to_a_page_or_a_letter_and_nowhere_else() {
    for good in ["https://example.org/a?b=1#c", "HTTP://example.org", "mailto:a@example.org"] {
        assert_eq!(link(good).check(), Ok(()), "{good}");
    }
    let long = format!("https://example.org/{}", "a".repeat(2000));
    for bad in [
        "javascript:alert(1)",
        " javascript:alert(1)",
        "data:text/html,x",
        "file:///etc",
        "https://",
        "https://a b",
        "é",
        "",
        &long,
    ] {
        assert!(link(bad).check().is_err(), "{bad}");
        let text = json::to_string(&link(bad));
        assert!(json::from_str::<Hung>(&text).is_err(), "and a file that says so is not read: {bad}");
    }
}

#[test]
fn only_a_sketch_has_them_and_one_made_a_drawing_keeps_its_own() {
    let (mut book, mut h) = scene(vec![file("a.pdf", "a"), file("b.pdf", "b")]);
    let mut hang = |book: &mut Book, sheet: &str, hung: Vec<Hung>| {
        commit(book, &mut h, vec![Edit::Hang { sheet: sid(sheet), hung }], st(2)).is_ok()
    };
    assert!(!hang(&mut book, "plan", vec![file("a.pdf", "a")]));
    assert!(!hang(&mut book, "one", vec![file("a.pdf", "A")]), "a hash is in lower case");
    assert!(!hang(&mut book, "one", vec![file(" ", "a")]), "a file has a name");
    assert!(!hang(&mut book, "one", vec![file("a.pdf", "a"); 101]));
    let turn = Edit::TurnSheet { sheet: sid("one"), kind: SheetKind::Paper };
    commit(&mut book, &mut History::default(), vec![turn], st(3)).unwrap();
    assert_eq!(on(&book, "one").len(), 2);
    assert!(!hang(&mut book, "one", vec![file("c.pdf", "c"); 2]));
    assert!(hang(&mut book, "one", vec![file("b.pdf", "b")]), "one is taken off");
}
