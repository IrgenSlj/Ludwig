//! The look a page prints in by call (P1): made, given lines, kept for other pages and taken back, and its proposal
//! says all of it. The drawing is never recoloured.

use crate::rig::Rig;
use crate::rig::framed::framed;
use ludwig_book::json;
use ludwig_book::layer::Kind;
use ludwig_book::pen::Colour;
use ludwig_book::prints::{Base, But, Of, PrintDef};
use ludwig_sketchbook::pad::Request;

fn propose(r: &mut Rig, id: &str, args: &str) -> Result<String, String> {
    let ask = Request { id: id.into(), args: json::parse(args).unwrap(), checks: vec![], layer: None };
    let sheet = r.pad.active_sheet().0.clone();
    r.pad.propose(ask).map(|p| p.summary(id, &sheet)).map_err(|e| e.to_string())
}

fn call(r: &mut Rig, id: &str, args: &str) -> String {
    let said = propose(r, id, args).unwrap();
    let id = r.pad.proposal().unwrap().id.clone();
    r.pad.commit_proposal(r.pad.revision(), &id).unwrap();
    said
}

fn print(r: &mut Rig, args: &str) -> String {
    call(r, "print_look", args)
}

/// What the page prints in.
fn look(r: &Rig) -> Option<PrintDef> {
    r.pad.book().print_on(r.pad.active_sheet()).map(|p| p.def.clone())
}

fn page() -> Rig {
    let mut r = framed();
    call(&mut r, "layer", r#"{"layer":"Fire"}"#);
    r
}

#[test]
fn a_page_is_given_a_look_line_by_line() {
    let mut r = page();
    assert_eq!(look(&r), None);
    let said = print(&mut r, r#"{"look":"Fire plan"}"#);
    assert_eq!(
        said,
        "print_look on sheet-1: makes the print look Fire plan, prints the page in that look; Fire plan prints in black; no checks."
    );
    // Without a name it is the page's own.
    let but = r##"{"but":[{"layer":"fire","colour":"#c02020"},{"kind":"window","colour":"drawn"}]}"##;
    let said = print(&mut r, but);
    assert!(said.contains("Fire plan prints in black, but Fire in #c02020, the kind window as drawn; no"), "{said}");
    assert_eq!(propose(&mut r, "print_look", but), Err("the call makes nothing".into()));
    let said = print(&mut r, r#"{"but":[{"layer":"Fire","colour":null}],"rest":"grey","name":"Plan"}"#);
    assert!(said.contains("changes the print look Plan"), "{said}");
    let but = vec![But { of: Of::Kind(Kind::Window), colour: None }];
    assert_eq!(look(&r), Some(PrintDef { name: "Plan".into(), base: Base::Grey, but }));
    print(&mut r, r##"{"but":[{"kind":"window","colour":"#00a0c0"}]}"##);
    assert_eq!(look(&r).unwrap().but[0].colour, Some(Colour(0x00_a0c0)), "one line a kind");
}

#[test]
fn a_look_serves_many_pages_and_goes_when_none_has_it() {
    let mut r = page();
    print(&mut r, r#"{"look":"Plan"}"#);
    r.cmd(r#"{"do":"new_sheet","kind":"paper","name":"Two"}"#);
    let said = print(&mut r, r#"{"look":"plan"}"#);
    assert!(said.contains("prints the page in that look; Plan prints in black"), "{said}");
    assert_eq!(r.pad.book().live_prints().filter(|p| p.def.name == "Plan").count(), 1);
    let said = propose(&mut r, "print_look", r#"{"rest":"grey"}"#).unwrap();
    assert!(said.contains("shows on 1 other sheet"), "{said}");
    let why = propose(&mut r, "print_look", r#"{"look":"Plan","remove":true}"#).unwrap_err();
    assert!(why.contains("a page prints in this look"), "{why}");
    let said = print(&mut r, r#"{"look":null}"#);
    assert!(said.contains("prints the page as drawn"), "{said}");
    assert_eq!(look(&r), None);
}

#[test]
fn a_new_page_of_ludwigs_prints_in_black() {
    let mut r = page();
    r.cmd(r#"{"do":"program","program":"ludwig"}"#);
    for name in ["Two", "Three"] {
        r.cmd(&format!(r#"{{"do":"new_sheet","kind":"paper","name":"{name}"}}"#));
        let black = PrintDef { name: "Black".into(), base: Base::Black, but: vec![] };
        assert_eq!(look(&r), Some(black));
    }
    assert_eq!(r.pad.book().prints.len(), 1, "one look for both");
    r.cmd(r#"{"do":"undo"}"#);
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(r.pad.book().live_prints().count(), 0, "it goes back with the page it came with");
    r.cmd(r#"{"do":"new_sheet","kind":"trace","name":"Trace"}"#);
    assert_eq!(look(&r), None, "a trace is to draw on");
}

#[test]
fn a_call_is_refused_with_what_would_help() {
    let mut r = page();
    print(&mut r, r#"{"look":"Other"}"#);
    print(&mut r, r#"{"look":"Plan"}"#);
    for (args, part) in [
        (r#"{"but":[{"layer":"Roof","colour":null}]}"#, "no layer is called Roof"),
        (r#"{"but":[{"layer":"Fire"}]}"#, "colour"),
        (r#"{"but":[{"layer":"Fire","kind":"wall","colour":null}]}"#, "names a `layer` or a `kind`"),
        (r#"{"but":[{"layer":"Fire","colour":"red"}]}"#, "#rrggbb, drawn, or null"),
        (r#"{"name":"other"}"#, "another print look has that name"),
        (r#"{"look":null,"rest":"grey"}"#, "given alone"),
        (r#"{"look":"None","remove":true}"#, "no print look is called None"),
        (r#"{"rest":"blue"}"#, "rest"),
    ] {
        let why = propose(&mut r, "print_look", args).unwrap_err();
        assert!(why.contains(part), "{args}: {why}");
    }
    print(&mut r, r#"{"look":null}"#);
    let why = propose(&mut r, "print_look", r#"{"rest":"grey"}"#).unwrap_err();
    assert!(why.contains("the name of the look"), "{why}");
}
