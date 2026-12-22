//! The title block by call (D1b): its words are changed one at a time, it answers with all it then says, and it is
//! the same as the hand's in the sheet's settings.

use crate::rig::Rig;
use crate::rig::framed::framed;
use ludwig_book::json;
use ludwig_book::title::Title;
use ludwig_sketchbook::pad::Request;

fn propose(r: &mut Rig, args: &str) -> Result<String, String> {
    let ask = Request { id: "title_block".into(), args: json::parse(args).unwrap(), checks: vec![], layer: None };
    r.pad.propose(ask).map(|p| p.summary("title_block", "sheet-1")).map_err(|e| e.to_string())
}

fn call(r: &mut Rig, args: &str) -> String {
    let said = propose(r, args).unwrap();
    let id = r.pad.proposal().unwrap().id.clone();
    r.pad.commit_proposal(r.pad.revision(), &id).unwrap();
    said
}

fn paper() -> Rig {
    let mut r = framed();
    r.cmd(r#"{"do":"look","sheet":"sheet-1","format":"A3","landscape":true}"#);
    r
}

fn words(r: &Rig) -> Option<Title> {
    r.pad.book().sheet(r.pad.active_sheet()).unwrap().head.title.clone()
}

#[test]
fn a_call_fills_in_the_strip_word_by_word() {
    let mut r = paper();
    let said = call(&mut r, r#"{"project":"House","number":" A-101 ","title":"Ground floor"}"#);
    assert_eq!(
        said,
        "title_block on sheet-1: names the sheet Ground floor, sets the title block; it says Project \"House\", \
         Number \"A-101\", Drawing \"Ground floor\", Scale \"not to scale\", Paper \"A3\"; no checks."
    );
    let name = |r: &Rig| r.pad.book().sheet(r.pad.active_sheet()).unwrap().head.name.clone();
    assert_eq!(name(&r), "Ground floor");
    // The rest is left as it is.
    let said = call(&mut r, r#"{"revision":"B","project":""}"#);
    assert!(said.contains(r#"it says Number "A-101", Revision "B", Drawing"#), "{said}");
    assert!(!said.contains("names the sheet"), "{said}");
    let by_call = words(&r);

    let mut hand = paper();
    hand.cmd(r#"{"do":"title","sheet":"sheet-1","title":{"number":"A-101","revision":"B"}}"#);
    assert_eq!(by_call, words(&hand));

    assert!(call(&mut r, r#"{"remove":true}"#).contains("takes off the title block"));
    assert_eq!(words(&r), None);
    assert_eq!(propose(&mut r, r#"{"remove":true}"#).unwrap_err(), "the call makes nothing");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(words(&r), by_call, "a call is one undo");
    r.cmd(r#"{"do":"undo"}"#);
    r.cmd(r#"{"do":"undo"}"#);
    assert_ne!(name(&r), "Ground floor", "its name goes back with it");
}

#[test]
fn a_call_is_refused_with_what_would_help() {
    let mut r = framed();
    r.cmd(r#"{"do":"look","sheet":"sheet-1","format":"endless"}"#);
    let why = propose(&mut r, r#"{"number":"1"}"#).unwrap_err();
    assert!(why.contains("stands on paper with a size") && why.contains("edit_paper"), "{why}");
    let mut r = paper();
    for (args, part) in [
        (r#"{"project":"one\ntwo"}"#, "one line each"),
        (r#"{"project":"家"}"#, "the lettering has no '家'"),
        (r#"{"title":"  "}"#, "cannot be empty"),
        (r#"{"number":7}"#, "number"),
    ] {
        let why = propose(&mut r, args).unwrap_err();
        assert!(why.contains(part), "{args}: {why}");
    }
    assert_eq!(words(&r), None);
}
