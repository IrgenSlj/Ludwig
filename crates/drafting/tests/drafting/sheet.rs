//! The sheet by call (X9): hidden, locked, moved and deleted; and its home view by hand.

use crate::rig::Rig;
use crate::rig::framed::{framed, sid};
use ludwig_book::json;
use ludwig_book::model::SheetHead;
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::pad::Request;

fn call(r: &mut Rig, args: &str) -> Result<(String, bool), String> {
    let ask = Request { id: "sheet".into(), args: json::parse(args).unwrap(), checks: vec![], layer: None };
    let p = r.pad.propose(ask).map_err(|e| e.to_string())?;
    let (id, said) = (p.id.clone(), (p.summary("sheet", "sheet"), p.deletes()));
    r.pad.commit_proposal(r.pad.revision(), &id).unwrap();
    Ok(said)
}

fn head(r: &Rig, id: &str) -> SheetHead {
    r.pad.book().sheet(&sid(id)).unwrap().head.clone()
}

fn stack(r: &Rig) -> Vec<String> {
    r.pad.book().sheets.iter().filter(|s| !s.head.meta.deleted).map(|s| s.head.meta.id.clone()).collect()
}

#[test]
fn a_sheet_is_hidden_locked_and_moved_by_call() {
    let mut r = framed();
    r.cmd(r#"{"do":"select","sheet":"sill"}"#);
    let (said, deletes) = call(&mut r, r#"{"hidden":true,"locked":true}"#).unwrap();
    assert!(said.contains("hides the sheet") && said.contains("locks the sheet") && !deletes, "{said}");
    assert!(head(&r, "sill").hidden && head(&r, "sill").locked);
    call(&mut r, r#"{"locked":false}"#).unwrap();
    assert!(head(&r, "sill").hidden && !head(&r, "sill").locked, "what is left out stays");
    let other = stack(&r).into_iter().rfind(|id| id != "sill").unwrap();
    call(&mut r, r#"{"over":""}"#).unwrap();
    assert_eq!(stack(&r)[0], "sill");
    call(&mut r, &format!(r#"{{"over":"{other}"}}"#)).unwrap();
    assert_eq!(stack(&r).last().unwrap(), "sill");
    assert!(call(&mut r, r#"{"over":"sill"}"#).unwrap_err().contains("no other sheet"));
    assert!(call(&mut r, r#"{"hidden":true}"#).unwrap_err().contains("makes nothing"));
}

#[test]
fn a_deleted_sheet_leaves_another_open_and_undo_has_it_back() {
    let mut r = framed();
    r.cmd(r#"{"do":"select","sheet":"sill"}"#);
    let all = stack(&r);
    assert!(call(&mut r, r#"{"remove":true,"hidden":true}"#).unwrap_err().contains("alone"));
    let (said, deletes) = call(&mut r, r#"{"remove":true}"#).unwrap();
    assert!(said.contains("deletes the sheet") && deletes, "{said}");
    assert!(!stack(&r).contains(&"sill".into()));
    assert!(stack(&r).contains(&r.pad.active_sheet().0), "the pad works on a sheet there is");
    r.cmd(r#"{"do":"undo"}"#);
    assert_eq!(stack(&r), all);
}

#[test]
fn the_home_view_is_kept_and_let_go_by_the_same_command() {
    let mut r = framed();
    r.cmd(r#"{"do":"select","sheet":"sill"}"#);
    r.cmd(r#"{"do":"run","id":"zoom_in"}"#);
    let kept = *r.pad.viewport();
    r.cmd(r#"{"do":"run","id":"set_home"}"#);
    assert!(head(&r, "sill").home.is_some());
    r.cmd(r#"{"do":"run","id":"zoom_in"}"#);
    r.cmd(r#"{"do":"run","id":"zoom_fit"}"#);
    let (now, middle) = (r.pad.viewport(), Point2::new(400.0, 300.0));
    assert!(
        (now.px_per_unit - kept.px_per_unit).abs() < 1e-9
            && now.to_sheet(middle).distance(kept.to_sheet(middle)) < 1e-6
    );
    r.cmd(r#"{"do":"run","id":"set_home"}"#);
    assert!(head(&r, "sill").home.is_none(), "at home already: it is let go");
}
