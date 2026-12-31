//! New figure by call: the sheet the key in the sheets makes, and nothing else moved.

use crate::rig::framed::framed;
use ludwig_book::json;
use ludwig_sketchbook::pad::Request;

#[test]
fn a_program_makes_the_figure_a_hand_makes() {
    let (mut hand, mut call) = (framed(), framed());
    hand.cmd(r#"{"do":"new_figure","name":"Frame"}"#);
    let on = call.pad.active_sheet().clone();
    let before = call.pad.book().sheets.len();
    let ask = |name: &str| Request {
        id: "new_figure".into(),
        args: json::parse(&format!(r#"{{"name":"{name}"}}"#)).unwrap(),
        checks: vec![],
        layer: None,
    };
    let proposal = call.pad.propose(ask("Frame")).unwrap();
    assert_eq!(proposal.summary("new_figure", "sheet-1"), "new_figure on sheet-1: makes the drawing Frame; no checks.");
    let id = proposal.id.clone();
    assert_eq!(call.pad.book().sheets.len(), before, "a proposal changes nothing");
    call.pad.commit_proposal(call.pad.revision(), &id).unwrap();
    assert_eq!(
        (call.pad.book().sheets.len(), call.pad.active_sheet()),
        (before + 1, &on),
        "the caller opens it itself"
    );
    let (a, b) = (hand.pad.book().sheets.last().unwrap(), call.pad.book().sheets.last().unwrap());
    assert_eq!((&a.head.name, a.head.kind, &a.head.anchor), (&b.head.name, b.head.kind, &b.head.anchor));
    assert_eq!((a.head.rect, b.head.rect, b.items.len()), (None, None, 0));
    assert!(call.pad.propose(ask("  ")).unwrap_err().to_string().contains("needs a name"));
    // It has no tool: a pick by name leaves the tool in hand and says why.
    let tool = call.pad.chrome().tool;
    call.cmd(r#"{"do":"run","id":"new_figure"}"#);
    let c = call.pad.chrome();
    assert_eq!(c.tool, tool);
    assert!(c.groups.iter().all(|g| g.entries.iter().all(|e| e.id != "new_figure")), "no key on the rail");
}
