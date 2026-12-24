//! The showpiece (FH1): a steel house as surveyed, built through the command table alone,
//! in chapters. Each chapter is a test of its own: it names the commands it proves, and compares what they made with the
//! survey (`fixtures/modeling/steel-house.md`).

mod build;
mod concrete;
mod core;
mod drawings;
mod floors;
mod glass;
mod leaning;
mod stairs;
mod steel;
mod survey;
mod tasks;
mod views;

use build::House;
use ludwig_book::file::File;
use ludwig_sketchbook::pad::{Command, Play};

/// A chapter's title, and what builds it.
type Chapter = (&'static str, fn(&mut House));

/// The chapters in their order.
const CHAPTERS: [Chapter; 7] = [
    ("Where it is looked at from", views::build),
    ("The steel", steel::build),
    ("The floors and the roof", floors::build),
    ("The glass", glass::build),
    ("The core and the wardrobe", core::build),
    ("The stairs", stairs::build),
    ("The drawings", drawings::build),
];

fn whole() -> House {
    built(House::new(), &CHAPTERS)
}

/// A project built in its chapters. Its drawings are filled as they are made, as in the page.
fn built(mut h: House, chapters: &[Chapter]) -> House {
    h.cut();
    for (title, build) in chapters {
        h.chapter(title);
        build(&mut h);
    }
    h
}

#[test]
fn nothing_in_the_house_runs_into_another() {
    let mut h = whole();
    assert_eq!(h.clashes(), Vec::<String>::new());
}

/// A file of the page that the chapters write: `BLESS=1 cargo test -p ludwig-cli --test house` writes it again.
fn holds(name: &str, built: &[u8]) {
    let path = format!("{}/../../apps/pad/{name}", env!("CARGO_MANIFEST_DIR"));
    if std::env::var_os("BLESS").is_some() {
        std::fs::write(&path, built).expect("written");
    }
    let kept = std::fs::read(path).unwrap_or_default();
    assert!(kept == built, "apps/pad/{name} is not the project as its chapters build it: BLESS=1 writes it");
}

/// The page opens a project from Ludwig's own file and plays its chapters from another.
fn the_page_has(name: &str, mut h: House) {
    let file = File { book: h.file().into(), parts: Vec::new() };
    holds(&format!("{name}.mies"), &file.write().expect("a file"));
    holds(&format!("{name}-steps.json"), h.script().as_bytes());
}

#[test]
fn the_page_has_the_house_as_it_is_built() {
    the_page_has("steel-house", whole());
}

/// A book's text without what differs from one session to the next: how its ids begin, and the draw that settles two edits
/// made at once.
fn plain(book: &str, ids: &str) -> String {
    let mut parts = book.split("\"nonce\":");
    let first = parts.next().unwrap_or_default().to_owned();
    let rest = parts.map(|p| p.trim_start_matches(|c: char| c.is_ascii_digit()));
    std::iter::once(&*first).chain(rest).collect::<String>().replace(ids, "")
}

/// FH6: played in a session of its own, with ids of its own, the chapters make the same house, a step at a time.
#[test]
fn the_chapters_play_to_the_same_house() {
    plays_to_the_same(whole(), &CHAPTERS);
}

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
