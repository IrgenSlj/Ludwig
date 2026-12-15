//! The port over a pad session with Ludwig's drafting rows: what an agent can call, a checked proposal, its commit
//! on its base, and each way the session says no.

use ludwig_agent::port::Document;
use ludwig_sketchbook::pad::{Command, Config, Pad};
use ludwig_sketchbook::tool::catalogue::Catalogue;
use serde_json::{Value, json};

fn pad() -> Pad {
    let catalogue = Catalogue::with(&ludwig_drafting::ENTRIES);
    let mut pad = Pad::new(Config { project: "test".into(), seed: 7, epoch_ms: 1.0e12, catalogue });
    pad.command(Command::Resize { width: 800.0, height: 600.0 }).unwrap();
    pad
}

fn line(length: f64, check: f64) -> Value {
    json!({"id": "line", "args": {"refs": [[0, 0], [length, 0]]}, "checks": [{"item": 0, "length": check}]})
}

fn items(pad: &Pad) -> usize {
    pad.book().sheet(pad.active_sheet()).map_or(0, |s| s.live().count())
}

#[test]
fn the_rows_are_those_with_a_call() {
    let mut pad = pad();
    let rows = pad.rows();
    let ids: Vec<_> = rows.iter().map(|r| r.id).collect();
    assert_eq!(ids, ["line", "polyline", "circle", "arc", "move", "copy", "rotate", "mirror", "scale"]);
    let args: Value = serde_json::from_str(rows[0].example).unwrap();
    let p = pad.propose(&json!({"id": rows[0].id, "args": args})).unwrap();
    assert_eq!(p.record["made"][0]["length"], 3000.0);
    assert_eq!(items(&pad), 0);
}

#[test]
fn a_checked_line_commits_on_its_base() {
    let mut pad = pad();
    let p = pad.propose(&line(3000.0, 3000.0)).unwrap();
    assert!(p.ok);
    assert_eq!(p.base, pad.revision());
    assert_eq!(p.record["made"][0]["length"], 3000.0);
    assert_eq!(p.record["checks"][0]["ok"], true);
    assert_eq!(items(&pad), 0, "a proposal is dry");
    let revision = pad.commit(p.base, &p.id).unwrap();
    assert_eq!(revision, p.base + 1);
    assert_eq!(items(&pad), 1);
}

#[test]
fn a_change_after_the_proposal_makes_its_commit_stale() {
    let mut pad = pad();
    let first = pad.propose(&line(3000.0, 3000.0)).unwrap();
    let second = pad.propose(&line(1000.0, 1000.0)).unwrap();
    pad.commit(second.base, &second.id).unwrap();
    let refused = pad.commit(first.base, &first.id).unwrap_err();
    assert_eq!(refused.code, "stale");
    assert!(refused.message.contains("stale"), "{refused:?}");
    assert_eq!(items(&pad), 1);
}

#[test]
fn a_failed_check_blocks_the_commit() {
    let mut pad = pad();
    let p = pad.propose(&line(3000.0, 2999.0)).unwrap();
    assert!(!p.ok);
    assert_eq!(p.record["checks"][0]["is"], 3000.0);
    let refused = pad.commit(p.base, &p.id).unwrap_err();
    assert_eq!(refused.code, "check_failed");
    assert!(refused.message.contains("check failed"), "{refused:?}");
    assert_eq!(pad.revision(), p.base);
}

#[test]
fn each_refusal_names_its_kind() {
    let mut pad = pad();
    let code = |pad: &mut Pad, request: Value| pad.propose(&request).unwrap_err().code;
    assert_eq!(code(&mut pad, json!({"args": {}})), "bad_request");
    assert_eq!(code(&mut pad, json!({"id": "wall"})), "unknown_row");
    assert_eq!(code(&mut pad, json!({"id": "line", "args": {"refs": [[0, 0]]}})), "refused");
    assert_eq!(code(&mut pad, json!({"id": "pencil"})), "row_not_callable");
    assert_eq!(pad.commit(pad.revision(), "none").unwrap_err().code, "nothing_proposed");
}

#[test]
fn a_superseded_proposal_leaves_the_new_proposal_usable() {
    let mut pad = pad();
    let first = pad.propose(&line(3000.0, 3000.0)).unwrap();
    let replacement = pad.propose(&line(2000.0, 2000.0)).unwrap();
    assert_eq!(first.base, replacement.base);
    let refused = pad.commit(first.base, &first.id).unwrap_err();
    assert_eq!(refused.code, "superseded");
    assert_eq!(pad.revision(), first.base);
    assert_eq!(items(&pad), 0);
    assert_eq!(pad.commit(replacement.base, &replacement.id).unwrap(), first.base + 1);
    assert_eq!(items(&pad), 1);
}
