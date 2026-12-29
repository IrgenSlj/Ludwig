//! The command table against what Ludwig binds: a command is there when a tool or the session runs it, and no typed word
//! says so.

use ludwig_ops::table;
use ludwig_sketchbook::pad::hosted;
use ludwig_sketchbook::tool::catalogue::Catalogue;

/// Rows that nothing runs by id, each with the reason. Building one, or losing one, fails until this list says so.
const WAITING: [(&str, &str); 16] = [
    ("import", "the page's own: it reads the file"),
    ("export", "the page's own: it saves the file"),
    ("print", "the page's own: it opens the browser's print"),
    ("ask", "not built"),
    ("work_plane", "not built"),
    ("loft", "not built"),
    ("site", "not built"),
    ("setback", "not built"),
    ("envelope", "not built"),
    ("floors", "not built"),
    ("measure", "not built"),
    ("check", "not built"),
    ("compare", "not built"),
    ("option", "not built"),
    ("watercolour", "not built"),
    ("tape", "not built"),
];

#[test]
fn every_row_is_bound_or_waits_with_a_reason() {
    let mut bound: Vec<_> = hosted(&Catalogue::pad()).map(|c| c.id).collect();
    bound.extend(hosted(&Catalogue::with(&ludwig_drafting::ENTRIES)).map(|c| c.id));
    for id in &bound {
        assert!(table::find(id).is_some(), "{id} runs, and is not in the table");
    }
    let waiting: Vec<_> = table::all().map(|c| c.id).filter(|id| !bound.contains(id)).collect();
    assert_eq!(waiting, WAITING.map(|(id, _)| id));
}

#[test]
fn unbuilt_rows_have_no_shortcut() {
    for (id, why) in WAITING {
        if why == "not built" {
            assert!(table::find(id).unwrap().keys.is_empty(), "{id}");
        }
    }
}
