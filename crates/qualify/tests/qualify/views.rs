//! What a view is called and which way it looks is said once (V425): a second list falls out of step with the first one.

use crate::facts::sources;
use std::path::{Path, PathBuf};

const TABLE: &str = "book/src/views.rs";

/// What stands between two quotes in this order: a view's id and its name.
fn named(table: &str) -> Vec<&str> {
    let list = table.split_once("pub const VIEWS").expect("the table").1;
    let rows = list.split("View::").skip(1).filter_map(|row| row.split_once('('));
    rows.filter(|(how, _)| ["new", "drawn"].contains(how))
        .flat_map(|(_, row)| row.split('"').skip(1).step_by(2).take(2))
        .collect()
}

/// The lines that give a view's name, or an id no other thing has, between quotes of any kind.
fn says<'a>(text: &'a str, names: &[&str]) -> Vec<&'a str> {
    let quoted =
        |line: &str| names.iter().any(|name| ['"', '\'', '`'].iter().any(|q| line.contains(&format!("{q}{name}{q}"))));
    text.lines().filter(|line| quoted(line)).collect()
}

#[test]
fn no_other_source_names_a_view() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let table = std::fs::read_to_string(crates.join(TABLE)).unwrap();
    let all = named(&table);
    assert!(all.len() == 20 && all.contains(&"section_front") && all.contains(&"Eye level"), "{all:?}");
    // `front` is an end of a solid too, and Back a key: those are words of others.
    let names: Vec<&str> =
        all.into_iter().filter(|n| *n != "Back" && (n.contains('_') || n.starts_with(char::is_uppercase))).collect();
    assert_eq!(says("let side = 'Front';\nlet end = \"front\";\nthe Front of it", &names).len(), 1);

    let mut files: Vec<PathBuf> = Vec::new();
    for entry in std::fs::read_dir(&crates).unwrap() {
        let folder = entry.unwrap().path().join("src");
        if folder.is_dir() {
            sources(&folder, &mut files);
        }
    }
    let page = std::fs::read_dir(crates.join("../apps/pad")).unwrap().map(|entry| entry.unwrap().path());
    files.extend(page.filter(|p| p.extension().is_some_and(|e| e == "js")));
    assert!(files.len() > 200, "{} files", files.len());
    for path in files {
        // The call's text lists the ids; a test beside the call holds it to the table.
        if [TABLE, "drafting/src/kept_view.rs"].iter().any(|knows| path.ends_with(knows)) {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        let found = says(&text, &names);
        assert!(found.is_empty(), "{path:?} names a view itself; ask `ludwig_book::views`: {found:?}");
    }
}

/// The blue of what is picked (V433): the page's tokens, its shader and the drawing module each need it in a form of their own.
#[test]
fn what_is_picked_has_one_blue() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let read = |path: &str| std::fs::read_to_string(root.join(path)).unwrap().to_lowercase().replace([' ', '_'], "");
    let after = |path: &str, mark: &str| {
        let text = read(path);
        text.split_once(mark).unwrap_or_else(|| panic!("{path} has no {mark}")).1.to_string()
    };
    let token = after("apps/pad/tokens.css", "--pad-focus:#")[..6].to_string();
    let shader = after("apps/pad/blue.js", "picked=[");
    let shader = shader.split_once(']').unwrap().0.replace("0x", "").replace(',', "");
    let drawing = after("crates/book/src/paint.rs", "pubconstselect:rgba=rgba(0x");
    assert_eq!(shader, token, "blue.js");
    assert_eq!(drawing[..6], token, "paint.rs");
}
