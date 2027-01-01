//! Files and links that hang on a sketch (2.7): each call is one step, and what the page shows and keeps follows.

use crate::rig::Rig;
use ludwig_book::json;
use ludwig_drafting::ENTRIES;
use ludwig_sketchbook::pad::{Command, Config, Pad};
use ludwig_sketchbook::tool::catalogue::Catalogue;

fn sketched() -> Rig {
    let mut r = Rig::new(Catalogue::with(&ENTRIES));
    r.pad =
        Pad::new(Config { project: "test".into(), seed: 7, epoch_ms: 1.0e12, catalogue: Catalogue::with(&ENTRIES) });
    r.cmd(r#"{"do":"resize","width":800,"height":600}"#);
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    r.cmd(r#"{"do":"mode","mode":"sketch"}"#);
    let at = |r: &Rig, x: f64| r.pad.viewport().to_sheet(ludwig_sketchbook::Point2::new(x, 300.0));
    let (a, b) = (at(&r, 300.0), at(&r, 500.0));
    r.drag(a, b);
    r
}

/// The names that hang on the sketch in hand.
fn names(r: &Rig) -> String {
    let chrome = r.pad.chrome();
    let sheet = chrome.sheets.iter().find(|s| s.id == chrome.sheet).unwrap();
    sheet.hung.iter().map(|h| h.name.as_str()).collect::<Vec<_>>().join(", ")
}

/// Whether a call is read and done.
fn taken(r: &mut Rig, text: &str) -> bool {
    json::from_str(text).is_ok_and(|cmd: Command| r.pad.command(cmd).is_ok())
}

fn hang(r: &mut Rig, thing: &str) -> bool {
    let sheet = r.pad.chrome().sheet;
    taken(r, &format!(r#"{{"do":"hang","sheet":"{sheet}","thing":{thing}}}"#))
}

fn file(digit: &str) -> String {
    format!(r#"{{"name":"{digit}.pdf","file":"{}","bytes":12}}"#, digit.repeat(64))
}

#[test]
fn each_is_hung_and_taken_off_in_one_step() {
    let mut r = sketched();
    assert!(hang(&mut r, &file("a")) && hang(&mut r, r#"{"name":"site","link":"https://example.org"}"#));
    assert_eq!(names(&r), "a.pdf, site");
    assert_eq!(r.pad.chrome().pictures, ["a".repeat(64)], "the page keeps the bytes of the file");
    assert!(hang(&mut r, &file("a")));
    assert_eq!(names(&r), "a.pdf, site", "the same once more changes nothing");

    let sheet = r.pad.chrome().sheet;
    r.cmd(&format!(r#"{{"do":"unhang","sheet":"{sheet}","at":0}}"#));
    assert_eq!(names(&r), "site");
    assert!(!taken(&mut r, &format!(r#"{{"do":"unhang","sheet":"{sheet}","at":1}}"#)));
    for left in ["a.pdf, site", "a.pdf", ""] {
        r.cmd(r#"{"do":"undo"}"#);
        assert_eq!(names(&r), left);
    }
}

#[test]
fn a_copy_of_the_sketch_has_them_too() {
    let mut r = sketched();
    assert!(hang(&mut r, &file("a")));
    let sheet = r.pad.chrome().sheet;
    r.cmd(&format!(r#"{{"do":"copy_sketch","sheet":"{sheet}"}}"#));
    assert_ne!(r.pad.chrome().sheet, sheet, "the copy is in hand");
    assert_eq!(names(&r), "a.pdf");
}

#[test]
fn a_link_that_would_run_is_refused() {
    let mut r = sketched();
    for bad in
        [r#"{"name":"x","link":"javascript:alert(1)"}"#, r#"{"name":"x"}"#, r#"{"name":"","link":"https://a.b"}"#]
    {
        assert!(!hang(&mut r, bad), "{bad}");
    }
    assert_eq!(names(&r), "");
}
