//! The folders of the lists (V545): sheets and kept views filed, hidden, locked and deleted together, one step to undo.

use crate::rig::Rig;
use ludwig_sketchbook::pad::Command;

/// A sheet and three sketches over it.
fn four() -> (Rig, Vec<String>) {
    let mut r = Rig::new();
    for name in ["Roof", "Hall", "Garden"] {
        r.cmd(&format!(r#"{{"do":"new_sheet","kind":"trace","name":"{name}"}}"#));
    }
    let ids = r.pad.chrome().sheets.iter().map(|s| s.id.clone()).collect();
    (r, ids)
}

fn folders(r: &Rig) -> Vec<String> {
    r.pad.chrome().sheets.iter().map(|s| format!("{} {}", s.name, s.folder.as_deref().unwrap_or("-"))).collect()
}

fn together(r: &mut Rig, ids: &[&String], change: &str) {
    let ids: Vec<String> = ids.iter().map(|id| format!("\"{id}\"")).collect();
    r.cmd(&format!(r#"{{"do":"together","sheets":[{}],{change}}}"#, ids.join(",")));
}

#[test]
fn a_folder_is_there_while_something_lies_in_it() {
    let (mut r, ids) = four();
    together(&mut r, &[&ids[1], &ids[3]], r#""folder":"  First ideas ""#);
    assert_eq!(folders(&r), ["Sheet 1 -", "Roof First ideas", "Hall -", "Garden First ideas"]);
    let steps = r.pad.revision();
    together(&mut r, &[&ids[1]], r#""folder":"First ideas""#);
    assert_eq!(r.pad.revision(), steps, "one that lies there is not moved");
    together(&mut r, &[&ids[1], &ids[3]], r#""folder":null"#);
    assert_eq!(folders(&r), ["Sheet 1 -", "Roof -", "Hall -", "Garden -"]);
    r.cmd(r#"{"do":"undo"}"#);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(folders(&r), ["Sheet 1 -", "Roof -", "Hall -", "Garden -"], "filed in one step");
}

#[test]
fn a_folder_is_hidden_locked_and_deleted_in_one_step() {
    let (mut r, ids) = four();
    together(&mut r, &[&ids[2], &ids[3]], r#""hidden":true"#);
    together(&mut r, &[&ids[2], &ids[3]], r#""locked":true"#);
    let states = |r: &Rig| r.pad.chrome().sheets.iter().map(|s| (s.hidden, s.locked)).collect::<Vec<_>>();
    assert_eq!(states(&r), [(false, false), (false, false), (true, true), (true, true)]);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(states(&r)[2..], [(true, false), (true, false)]);

    assert_eq!(r.pad.chrome().sheet, ids[3], "the one in hand goes too");
    together(&mut r, &[&ids[2], &ids[3]], r#""delete":true"#);
    assert_eq!(folders(&r), ["Sheet 1 -", "Roof -"]);
    assert_eq!(r.pad.chrome().sheet, ids[1], "the next one below that stays is in hand");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(folders(&r).len(), 4, "both are back in one step");

    let all = ludwig_book::json::from_str::<Command>(&format!(r#"{{"do":"together","sheets":{ids:?},"delete":true}}"#));
    assert!(r.pad.command(all.unwrap()).is_err(), "a book keeps one sheet");
}

#[test]
fn what_is_done_together_is_one_thing() {
    let read = |change: &str| ludwig_book::json::from_str::<Command>(&format!(r#"{{"do":"together"{change}}}"#));
    assert!(read(r#","sheets":["a"],"folder":"A""#).is_ok());
    for odd in
        ["", r#","sheets":["a"]"#, r#","sheets":["a"],"folder":"A","delete":true"#, r#","hidden":true,"delete":true"#]
    {
        assert!(read(odd).is_err(), "{odd}");
    }
}
