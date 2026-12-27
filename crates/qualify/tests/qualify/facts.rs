//! What is known of a part is read in one place (G2, V156): the book's `facts` knows that a place answers before its part. Read
//! straight from the record elsewhere, a place that says something of its own would be passed over.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Who may name a field of the record: the record itself, the one reader, and the row that changes it.
const KNOWS: [&str; 3] = ["book/src/about.rs", "book/src/facts.rs", "drafting/src/describe.rs"];
const FIELDS: [&str; 7] = ["number", "role", "material", "layer", "level", "colour", "props"];

pub(super) fn sources(folder: &Path, out: &mut Vec<PathBuf>) {
    for path in std::fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().path()) {
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// The lines that read `about.role` and the like.
fn direct(text: &str) -> Vec<&str> {
    let reads = |line: &&str| {
        line.match_indices("about.").any(|(i, about)| {
            let field = line[i + about.len()..].split(|c: char| !c.is_alphanumeric() && c != '_').next();
            field.is_some_and(|f| FIELDS.contains(&f))
        })
    };
    text.lines().filter(reads).collect()
}

#[test]
fn a_part_s_record_is_read_through_its_facts() {
    assert_eq!(direct("let a = part.def.about.role;\nabout.clone()\nabout.levels").len(), 1);
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut all = Vec::new();
    for entry in std::fs::read_dir(&crates).unwrap() {
        let folder = entry.unwrap().path().join("src");
        if folder.is_dir() {
            sources(&folder, &mut all);
        }
    }
    let mut knew = 0;
    for path in all {
        let text = std::fs::read_to_string(&path).unwrap();
        let found = direct(&text);
        if KNOWS.iter().any(|known| path.ends_with(known)) {
            knew += 1;
        } else {
            assert!(found.is_empty(), "{path:?} reads a part's record itself; ask `Fact::of`, or `facts`: {found:?}");
        }
    }
    assert_eq!(knew, KNOWS.len(), "a file of the list is gone");
}

/// Every source file of a crate by its path in `src`, with its text.
pub fn texts(krate: &str) -> BTreeMap<String, String> {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(krate).join("src");
    let mut files: Vec<PathBuf> = Vec::new();
    sources(&src, &mut files);
    let name = |f: &Path| f.strip_prefix(&src).unwrap().display().to_string();
    files.iter().map(|f| (name(f), std::fs::read_to_string(f).unwrap())).collect()
}
