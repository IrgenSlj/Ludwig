//! Ludwig's own file, `.mies` (O11): what is saved opens again, all of it, and a file that is not whole says so.

use ludwig_book::file::message::{open, save};
use ludwig_book::file::{File, FileError, Part, digest, read};
use ludwig_book::model::Book;
use proptest::prelude::*;
use std::borrow::Cow;

const GOLDEN: &str = include_str!("../golden/book.json");

fn part(name: &str, kind: &str, bytes: &'static [u8]) -> Part<'static> {
    Part { name: name.into(), kind: kind.into(), bytes: Cow::Borrowed(bytes) }
}

/// The book with two pictures, and a part of a program that is not here yet.
fn full() -> File<'static> {
    let pictures = [&b"\x89PNG one"[..], b"\xff\xd8 two"].map(|b| Part::picture("image/png", Cow::Borrowed(b)));
    let mut parts = Vec::from(pictures);
    parts.push(part("model/energy.bin", "application/octet-stream", &[0, 159, 146, 150]));
    File { book: Cow::Borrowed(GOLDEN), parts, packed: false }
}

fn by_name(mut file: File<'_>) -> File<'_> {
    ludwig_math::sorted::sort_by(&mut file.parts, |a, b| a.name.cmp(&b.name));
    file
}

#[test]
fn what_is_saved_opens_again_with_the_parts_nobody_here_knows() {
    let bytes = full().write().unwrap();
    let back = read(&bytes).unwrap();
    assert_eq!(back, by_name(full()));
    assert_eq!(Book::from_json(&back.book).unwrap(), Book::from_json(GOLDEN).unwrap());
    assert_eq!(back.write().unwrap(), bytes, "and saved again it is the same to the byte");
    let mut turned = full();
    turned.parts.reverse();
    assert_eq!(turned.write().unwrap(), bytes, "in whatever order the parts came");
}

#[test]
fn what_can_be_made_again_is_let_go() {
    let mut file = full();
    file.parts.push(part("cache/view.bin", "application/octet-stream", b"old"));
    assert_eq!(read(&file.write().unwrap()).unwrap(), by_name(full()));
}

#[test]
fn a_picture_is_its_own_name() {
    let mut file = full();
    file.parts[0].bytes = Cow::Borrowed(b"another");
    let name = file.parts[0].name.clone();
    assert_eq!(read(&file.write().unwrap()).unwrap_err(), FileError::Part(name));
}

/// The two forms before: the text alone, and the one with pictures as letters.
#[test]
fn the_forms_before_open() {
    let plain = read(GOLDEN.as_bytes()).unwrap();
    assert!(plain.book == GOLDEN && plain.parts.is_empty());
    let book = Out(GOLDEN).to_string();
    for (letters, bytes) in
        [("", &b""[..]), ("AA==", b"\0"), ("AP8=", b"\0\xff"), ("AP8Q", b"\0\xff\x10"), ("+/+/", b"\xfb\xff\xbf")]
    {
        let name = digest(bytes);
        let old = format!(
            "{{\"format\":\"ludwig.sketch-file/1\",\"book\":{book},\"pictures\":{{\"{name}\":\"data:image/png;base64,{letters}\"}}}}"
        );
        let file = read(old.as_bytes()).unwrap();
        assert_eq!(file.book, GOLDEN);
        assert_eq!(file.parts, [Part::picture("image/png", Cow::Borrowed(bytes))], "{letters}");
        for (from, to) in [(name.as_str(), "00"), ("image/png", "text/html"), (";base64,", ";base64,*")] {
            let e = read(old.replace(from, to).as_bytes()).unwrap_err();
            assert!(matches!(e, FileError::Part(_)), "{to}: {e}");
        }
    }
}

/// A text as JSON writes it.
struct Out<'a>(&'a str);

impl std::fmt::Display for Out<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&ludwig_book::json::to_string(self.0))
    }
}

/// A packed file is small and has the same in it, one that came packed is saved so, and a Ludwig of before is told of its version.
#[test]
fn a_packed_file_stays_packed() {
    let small = File { packed: true, ..full() };
    let bytes = small.write().unwrap();
    assert!(bytes.len() * 2 < full().write().unwrap().len(), "{} bytes", bytes.len());
    let back = read(&bytes).unwrap();
    assert_eq!(back, by_name(small));
    assert_eq!(back.write().unwrap(), bytes);
    assert!(has(&bytes, r#""kind":"ludwig.file","version":2,"reader":2"#));
    assert!(back.clean().unwrap().file.packed);
    // The list says it, and nothing in the file says another thing.
    let plain = full().write().unwrap();
    for (from, to) in [(&bytes, 1), (&plain, 3)] {
        let list = [2, 1].map(|is| format!("\"reader\":{is}")).into_iter().find(|is| has(from, is)).unwrap();
        assert!(read(&replaced(from, &list, &format!("\"reader\":{to}"))).is_err());
    }
}

/// The page passes on what the file was, and may ask for the other.
#[test]
fn the_page_is_told_that_a_file_is_packed_and_says_so_to_save_it() {
    let bytes = File { packed: true, ..full() }.write().unwrap();
    let message = open(&bytes).unwrap();
    assert!(has(&message, r#""packed":true"#));
    assert_eq!(save(&message).unwrap().0, bytes);
    assert_eq!(save(&replaced(&message, r#","packed":true"#, "")).unwrap().0, full().write().unwrap());
}

fn has(bytes: &[u8], what: &str) -> bool {
    bytes.windows(what.len()).any(|w| w == what.as_bytes())
}

fn replaced(bytes: &[u8], what: &str, with: &str) -> Vec<u8> {
    let at = bytes.windows(what.len()).position(|w| w == what.as_bytes()).unwrap();
    [&bytes[..at], with.as_bytes(), &bytes[at + what.len()..]].concat()
}

proptest! {
    /// Any bytes changed, cut or put in: refused, or the same file. Never a panic, never another book.
    #[test]
    fn a_damaged_file_never_opens_as_another(at in any::<prop::sample::Index>(), with in prop::collection::vec(any::<u8>(), 0..6), gone in 0_usize..6, packed in any::<bool>()) {
        let bytes = File { packed, ..full() }.write().unwrap();
        let i = at.index(bytes.len());
        let mut odd = bytes.clone();
        odd.splice(i..(i + gone).min(bytes.len()), with);
        if let Ok(file) = read(&odd) {
            // Without the mark of a zip it is taken for a text, and the book's own reader refuses that.
            prop_assert!(odd == bytes || Book::from_json(&file.book).is_err());
        }
    }
}

/// A picture that only a deleted thing shows goes with it; what nobody here knows stays, as it may be the drawing's.
#[test]
fn a_file_to_hand_on_has_no_talks_and_no_picture_that_nothing_shows() {
    let [shown, idle] = [&b"shown"[..], b"idle"].map(|b| Part::picture("image/png", Cow::Borrowed(b)));
    let item = |id: &str, picture: &Part<'_>, gone: &str| {
        let hash = picture.name.strip_prefix("media/").unwrap().to_owned();
        format!(r#"{{"meta":{{"id":"{id}"{gone}}},"body":{{"picture":"{hash}"}}}}"#)
    };
    let (a, b) = (item("a", &shown, ""), item("b", &idle, r#","deleted":true"#));
    let book = format!(r#"{{"sheets":[{{"head":{{"meta":{{"id":"s"}}}},"items":[{a},{b}]}}]}}"#);
    let parts = vec![
        shown.clone(),
        idle,
        part("talks.json", "application/json", b"{}"),
        part("host/saves.json", "application/json", b"[]"),
        part("model/energy.bin", "application/octet-stream", b"x"),
    ];
    let handed = File { book: Cow::Owned(book), parts, packed: false }.clean().unwrap();
    let names: Vec<_> = handed.file.parts.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, [shown.name.as_str(), "model/energy.bin"]);
    assert_eq!(handed.told, "Left out: 1 deleted thing and the talks");
    assert!(!handed.file.book.contains(r#""id":"b""#));
    let again = handed.file.clean().unwrap();
    assert_eq!(again.told, "Nothing had to be left out");
}
