//! Houses of our own, built through the command table alone, in chapters as a person would: what the page plays, what an agent is
//! asked, and what every view of them holds. Every size in them is a round number of ours, so each answer is known.

mod build;
mod concrete;
mod leaning;
mod small;
mod tasks;

use build::House;
use ludwig_book::file::File;
use ludwig_book::model::Book;
use ludwig_book::placed::listed;
use ludwig_sketchbook::pad::{Command, Play};

/// A chapter's title, and what builds it.
type Chapter = (&'static str, fn(&mut House));

/// A project built in its chapters. Its drawings are filled as they are made, as in the page.
fn built(mut h: House, chapters: &[Chapter]) -> House {
    h.cut();
    for (title, build) in chapters {
        h.chapter(title);
        build(&mut h);
    }
    h
}

/// ON1: a drawing is the model looked at. Every one of them goes, and all solids stand, the same to the bit, in the file too.
#[test]
fn every_drawing_goes_and_the_house_stands() {
    let mut h = concrete::house();
    let was = h.solids_to_the_bit(None);
    assert!(was.len() > 10, "{} solids", was.len());
    h.figure("Another");
    let all: Vec<_> =
        h.book().sheets.iter().filter(|s| listed(s) && s.head.name != "Another").map(|s| s.id()).collect();
    assert!(all.len() > 9, "the nine views, the plan and their page: {}", all.len());
    for sheet in all {
        h.pad.command(Command::DeleteSheet { sheet: sheet.0 }).expect("it goes");
    }
    assert_eq!(h.book().sheets.iter().filter(|s| listed(s)).map(|s| &*s.head.name).collect::<Vec<_>>(), ["Another"]);
    let read = Book::from_json(&h.file()).expect("it reads");
    for (book, how) in [(None, "in the session"), (Some(&read), "read from its file")] {
        let now = h.solids_to_the_bit(book);
        let other = was.iter().zip(&now).find(|(a, b)| a != b).map(|(a, _)| a.0.clone());
        assert!(now.len() == was.len() && other.is_none(), "{how}: {other:?}, {} of {}", now.len(), was.len());
    }
}

/// A file that the chapters write: `BLESS=1 cargo test -p ludwig-cli --test house` writes it again.
fn holds(name: &str, built: &[u8]) {
    let path = format!("{}/../../fixtures/play/{name}", env!("CARGO_MANIFEST_DIR"));
    if std::env::var_os("BLESS").is_some() {
        std::fs::write(&path, built).expect("written");
    }
    let kept = std::fs::read(path).unwrap_or_default();
    assert!(kept == built, "fixtures/play/{name} is not the project as its chapters build it: BLESS=1 writes it");
}

/// The page's checks open it from Ludwig's own file and play its chapters from another (`tools/pad-check/page.mjs`).
#[test]
fn the_pages_checks_have_the_house_as_it_is_built() {
    let mut h = concrete::house();
    let file = File { book: h.file().into(), parts: Vec::new(), packed: false };
    holds("concrete-house.mies", &file.write().expect("a file"));
    holds("concrete-house-steps.json", h.script().as_bytes());
}

/// A book's text without what differs from one session to the next: how its ids begin, and the draw that settles two edits
/// made at once.
fn plain(book: &str, ids: &str) -> String {
    let mut parts = book.split("\"nonce\":");
    let first = parts.next().unwrap_or_default().to_owned();
    let rest = parts.map(|p| p.trim_start_matches(|c: char| c.is_ascii_digit()));
    std::iter::once(&*first).chain(rest).collect::<String>().replace(ids, "")
}

/// Played in a session of its own, with ids of its own, the chapters make the same house, a step at a time.
#[test]
fn the_chapters_play_to_the_same_concrete_house() {
    plays_to_the_same(concrete::house(), &concrete::CHAPTERS);
}

fn plays_to_the_same(mut h: House, chapters: &[Chapter]) {
    let mut other = House::with("Another", 7);
    let mut play = Play::read(&h.script()).expect("it reads");
    other.pad.command(Command::Program { program: "ludwig".into() }).expect("as the page plays it");
    other.pad.stage(&play).expect("an empty drawing");
    let start = other.pad.revision();
    other.cut();
    let mut titles = Vec::new();
    let mut last = 0;
    while let Some((_, played)) = other.pad.play(&mut play).unwrap_or_else(|e| panic!("after step {last}: {e}")) {
        assert_eq!(played.step, last + 1);
        assert!(!played.said.is_empty() && played.step <= played.of);
        if titles.last() != Some(&played.title) {
            titles.push(played.title);
        }
        last = played.step;
    }
    assert_eq!(titles, chapters.iter().map(|(title, _)| *title).collect::<Vec<_>>());
    assert_eq!(other.pad.revision(), start + last as u64, "a step is a revision, so one undo takes it back");
    let (want, got) = (plain(&h.file(), "79f-"), plain(&other.file(), "7-"));
    let at = want.bytes().zip(got.bytes()).position(|(a, b)| a != b);
    let near = |s: &str| at.map(|at| s[at.saturating_sub(80)..(at + 80).min(s.len())].to_owned());
    assert!(want == got, "at {at:?}: {:?} but {:?}", near(&want), near(&got));
}
