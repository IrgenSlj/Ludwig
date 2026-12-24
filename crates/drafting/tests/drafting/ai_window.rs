//! The AI window as the session keeps it (PLAN T5): open or closed, its tab, and what a program's proposal does to it.

use crate::rig::Rig;
use ludwig_book::json;
use ludwig_drafting::ENTRIES;
use ludwig_sketchbook::pad::{Prefs, Stand, Tab};
use ludwig_sketchbook::tool::catalogue::Catalogue;

fn rig() -> Rig {
    Rig::new(Catalogue::with(&ENTRIES))
}

fn window(r: &Rig) -> (bool, Option<Tab>, bool) {
    let ai = r.pad.chrome().ai;
    (ai.open, ai.tab, ai.waits)
}

/// A program beside the hand proposes a line, as the page passes it on.
fn propose(r: &mut Rig) {
    let at = r.pad.answer(r#"{"ask":"read"}"#).0;
    let at = at.split_once(r#","book":"#).unwrap().0.to_owned();
    let request = r#"{"id":"line","args":{"refs":[[0,0],[30,40]]}}"#;
    let said = r.pad.answer(&format!(r#"{{"at":{at}}},"ask":"propose","request":{request}}}"#)).0;
    assert!(said.contains(r#""ok":true"#), "{said}");
}

#[test]
fn it_starts_closed_with_no_ai_and_is_kept() {
    let mut r = rig();
    assert_eq!(window(&r), (false, None, false));
    r.cmd(r#"{"do":"ai","open":true}"#);
    assert_eq!(window(&r), (true, None, false), "opened, nothing is chosen yet");
    r.cmd(r#"{"do":"ai","tab":"mcp"}"#);
    let prefs = json::to_string(&r.pad.chrome().prefs);
    let mut next = rig();
    next.cmd(&format!(r#"{{"do":"prefs","prefs":{prefs}}}"#));
    assert_eq!(window(&next), (true, Some(Tab::Mcp), false));
    let old: Prefs = json::from_str("{}").unwrap();
    assert_eq!((old.ai.open, old.ai.tab), (false, None), "a record from before it reads as none");
}

#[test]
fn a_proposal_opens_it_until_the_person_shuts_it() {
    let mut r = rig();
    let drawn = r.sheet().live().count();
    propose(&mut r);
    assert_eq!(window(&r), (true, Some(Tab::Mcp), true), "where the proposals are");
    r.cmd(r#"{"do":"ai","open":false}"#);
    assert_eq!(window(&r), (false, Some(Tab::Mcp), true), "shut, its key says that one waits");
    propose(&mut r);
    assert_eq!(window(&r), (false, Some(Tab::Mcp), true), "it stays as the person left it");
    r.cmd(r#"{"do":"ai","open":true}"#);
    r.cmd(r#"{"do":"ai","tab":"none"}"#);
    assert_eq!(window(&r), (true, Some(Tab::None), false));
    assert_eq!(r.pad.chrome().agent.last().unwrap().stand, Stand::Declined, "with No AI what waited is turned down");
    assert_eq!(r.sheet().live().count(), drawn);
}

#[test]
fn a_model_on_this_computer_proposes_in_its_own_tab() {
    let mut r = rig();
    r.cmd(r#"{"do":"ai","open":true,"tab":"local","model":"small:4b"}"#);
    propose(&mut r);
    assert_eq!(window(&r), (true, Some(Tab::Local), true));
    r.cmd(r#"{"do":"ai","open":true,"tab":"local"}"#);
    assert_eq!(window(&r), (true, Some(Tab::Local), true), "the same tab again turns nothing down");
    assert_eq!(r.pad.chrome().prefs.ai.model.as_deref(), Some("small:4b"), "and the model stays");
    r.cmd(r#"{"do":"ai","tab":"mcp"}"#);
    assert_eq!(window(&r), (true, Some(Tab::Mcp), false), "another tab does");
}
