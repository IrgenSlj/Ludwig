//! The scripted native agent uses the same book, proposal and retained receipt as the MCP host.

use ludwig_sketchbook::model::{Body, Book};
use serde_json::{Value, json};
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

const EMPTY: &str = r#"{"format":"ludwig.sketch/1","project":"p","sheets":[]}"#;
const DRAW_LINE: &str = include_str!("../../../fixtures/agent/draw-line.json");

fn fixture_dir() -> PathBuf {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let dir = std::env::temp_dir().join(format!("ludwig-draft-agent-{}-{now}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    dir
}

fn replay(approval: &str) -> (String, Vec<Value>, bool) {
    let dir = fixture_dir();
    let book = dir.join("book.json");
    let script_path = dir.join("task.json");
    let mut script: Value = serde_json::from_str(DRAW_LINE).unwrap();
    script["approvals"] = json!([approval]);
    fs::write(&book, EMPTY).unwrap();
    fs::write(&script_path, script.to_string()).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_ludwig"))
        .args(["draft", "agent"])
        .arg(&book)
        .arg("--script")
        .arg(script_path)
        .output()
        .unwrap();
    let saved = fs::read_to_string(&book).unwrap();
    fs::remove_dir_all(dir).unwrap();
    assert!(output.stderr.is_empty(), "{}", String::from_utf8_lossy(&output.stderr));
    let events =
        String::from_utf8(output.stdout).unwrap().lines().map(|line| serde_json::from_str(line).unwrap()).collect();
    (saved, events, output.status.success())
}

#[test]
fn a_script_draws_a_checked_line_and_reopens_the_saved_book() {
    let (saved, events, ok) = replay("yes");
    assert!(ok);
    let approval = events.iter().find(|event| event["event"] == "approval").unwrap();
    assert!(approval["summary"].as_str().unwrap().contains("3000"));
    let commit = events.iter().find(|event| event["name"] == "commit").unwrap();
    assert_eq!(commit["answer"]["proposal"], approval["proposal"]);
    let inspected = events.iter().find(|event| event["name"] == "inspect").unwrap();
    assert_eq!(commit["answer"]["revision"].as_u64().unwrap(), inspected["answer"]["revision"].as_u64().unwrap() + 1);
    assert_eq!(events.last().unwrap()["outcome"], "answered");
    let disk: Value = serde_json::from_str(&saved).unwrap();
    assert_eq!(disk["ludwig_saved_commits"][0], commit["answer"]);
    let reopened = Book::from_json(&saved).unwrap();
    let items = &reopened.sheets[0].items;
    assert_eq!(items.len(), 1);
    let Body::Path(body) = &items[0].body else { panic!("expected one analytic line") };
    assert_eq!(body.path.start().x, 0.0);
    assert_eq!(body.path.end().x, 3000.0);
    assert_eq!(body.path.end().y, 0.0);
}

#[test]
fn cancelling_the_approval_leaves_the_original_file_bytes() {
    let (saved, events, ok) = replay("cancel");
    assert!(!ok);
    assert_eq!(saved, EMPTY);
    assert!(events.iter().any(|event| event["event"] == "approval"));
    assert!(!events.iter().any(|event| event["name"] == "commit"));
    assert_eq!(events.last().unwrap()["outcome"], "cancelled");
}
