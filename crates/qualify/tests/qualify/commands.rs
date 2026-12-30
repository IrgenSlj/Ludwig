//! A command is said once (G4, V155): its row in the table, and one module that has all it needs, does and answers. The line,
//! the rail, the agent's tools and the help are made from those two, so none of them names a command.

use super::facts::sources;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The rows that the session names beside a drafting module, in order, each with the reason. A new one is a command that has
/// begun to spread.
const TWICE: [(&str, &str); 9] = [
    ("ludwig::MATERIAL", "typed, it opens the window of the materials as its key does"),
    ("ludwig::MOVE", "Enter, an arrow key or a drag on a chosen line of the grid begins it"),
    ("ludwig::NEW_FIGURE", "typed, it runs as its key in the sheets does"),
    ("ludwig::NEW_SHEET", "typed, it runs as its key in the sheets does"),
    ("ludwig::VIEW", "typed, it opens the window of the scenes as its key does"),
    ("shared::DIMENSION", "the pad has a dimension of its own"),
    ("shared::HATCH", "the pad has a hatch of its own"),
    ("shared::LINE", "the pad has a line of its own"),
    ("shared::TEXT", "the pad has a text of its own"),
];
/// The tables, and what a file calls each of them.
const TABLES: [(&str, [&str; 2]); 3] =
    [("ludwig", ["ludwig", "l"]), ("shared", ["shared", "s"]), ("pad", ["pad", "p"])];

/// The names of a table's rows.
fn rows(table: &str) -> Vec<&str> {
    table.lines().filter_map(|l| l.strip_prefix("pub static ")?.split_once(": C").map(|(name, _)| name)).collect()
}

/// Every `a::B` of a text.
fn paths(text: &str) -> impl Iterator<Item = (&str, &str)> {
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    text.match_indices("::").map(move |(i, sep)| {
        let (before, after) = (&text[..i], &text[i + sep.len()..]);
        let from = before.rfind(|c| !word(c)).map_or(0, |at| at + 1);
        (&before[from..], after.split(|c| !word(c)).next().unwrap_or_default())
    })
}

#[test]
fn a_command_of_the_drafting_crate_is_named_in_one_module() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files: Vec<PathBuf> = Vec::new();
    for entry in std::fs::read_dir(&crates).unwrap() {
        let folder = entry.unwrap().path();
        if folder.join("src").is_dir() && !folder.ends_with("ops") {
            sources(&folder.join("src"), &mut files);
        }
    }
    let texts: Vec<(String, String)> = files
        .iter()
        .map(|f| (f.strip_prefix(&crates).unwrap().display().to_string(), std::fs::read_to_string(f).unwrap()))
        .collect();
    let mut named: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for (table, calls) in TABLES {
        let source = std::fs::read_to_string(crates.join(format!("ops/src/table/{table}.rs"))).unwrap();
        for row in rows(&source) {
            let names = |text: &str| paths(text).any(|(of, what)| what == row && calls.contains(&of));
            let at: Vec<&str> = texts.iter().filter(|(_, text)| names(text)).map(|(file, _)| file.as_str()).collect();
            if at.iter().any(|f| f.starts_with("drafting/")) {
                named.insert(format!("{table}::{row}"), at);
            }
        }
    }
    assert!(named.len() > 60, "only {} rows found: how a row is written has changed", named.len());
    let spread: Vec<_> = named.iter().filter(|(_, at)| at.len() > 1).collect();
    let known: Vec<_> = spread.iter().map(|(row, _)| row.as_str()).collect();
    assert_eq!(known, TWICE.map(|(row, _)| row), "{spread:#?}");
    assert!(spread.iter().all(|(_, at)| at.len() == 2), "{spread:#?}");
}
