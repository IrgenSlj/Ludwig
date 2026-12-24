//! The native agent uses the same book, proposal and retained receipt as the MCP host. Each drawing task runs three times:
//! its script read by the program, the same turns streamed by a chat server on this machine, and again by a scripted
//! HTTPS client in place of the system's.

#[cfg(unix)]
mod hosted;
mod loopback;

use ludwig_book::model::{Body, Book};
use serde_json::{Value, json};
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

const EMPTY: &str = r#"{"format":"ludwig.sketch/1","project":"p","sheets":[]}"#;
const DRAW_LINE: &str = include_str!("../../../../../fixtures/agent/draw-line.json");

/// A new directory. The count tells apart tests that start within one tick of the clock.
fn fixture_dir() -> PathBuf {
    static COUNT: AtomicU32 = AtomicU32::new(0);
    let count = COUNT.fetch_add(1, Ordering::Relaxed);
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let dir = std::env::temp_dir().join(format!("ludwig-draft-agent-{}-{now}-{count}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    dir
}

/// The saved book, the record's events and whether the run succeeded.
type Ran = (String, Vec<Value>, bool);

/// Each way to run a script on an empty book.
const ROUTES: &[fn(&str) -> Ran] = &[
    replay,
    loopback::replay,
    #[cfg(unix)]
    hosted::replay,
];

fn replay(script: &str) -> Ran {
    let dir = fixture_dir();
    let book = dir.join("book.json");
    let script_path = dir.join("task.json");
    fs::write(&book, EMPTY).unwrap();
    fs::write(&script_path, script).unwrap();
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
    for &replay in ROUTES {
        let (saved, events, ok) = replay(DRAW_LINE);
        assert!(ok);
        let approval = events.iter().find(|event| event["event"] == "approval").unwrap();
        assert!(approval["summary"].as_str().unwrap().contains("3000"));
        let drawn = events.iter().find(|event| event["name"] == "draw").unwrap();
        let inspected = events.iter().find(|event| event["name"] == "inspect").unwrap();
        assert_eq!(
            drawn["answer"]["revision"].as_u64().unwrap(),
            inspected["answer"]["revision"].as_u64().unwrap() + 1
        );
        assert_eq!(events.last().unwrap()["outcome"], "answered");
        let disk: Value = serde_json::from_str(&saved).unwrap();
        let receipt = json!({"proposal": approval["proposal"], "revision": drawn["answer"]["revision"]});
        assert_eq!(disk["ludwig_saved_commits"][0], receipt);
        let reopened = Book::from_json(&saved).unwrap();
        let items = &reopened.sheets[0].items;
        assert_eq!(items.len(), 1);
        let Body::Path(body) = &items[0].body else { panic!("expected one analytic line") };
        assert_eq!(body.path.start().x, 0.0);
        assert_eq!(body.path.end().x, 3000.0);
        assert_eq!(body.path.end().y, 0.0);
    }
}

#[test]
fn cancelling_the_approval_leaves_the_original_file_bytes() {
    let mut script: Value = serde_json::from_str(DRAW_LINE).unwrap();
    script["approvals"] = json!(["cancel"]);
    for &replay in ROUTES {
        let (saved, events, ok) = replay(&script.to_string());
        assert!(!ok);
        assert_eq!(saved, EMPTY);
        assert!(events.iter().any(|event| event["event"] == "approval"));
        assert!(!events.iter().any(|event| event["name"] == "draw"));
        assert_eq!(events.last().unwrap()["outcome"], "cancelled");
    }
}

fn reopened(replay: fn(&str) -> Ran, script: &str, writes: usize) -> Book {
    let (saved, events, ok) = replay(script);
    assert!(ok, "{events:#?}");
    let drawn: Vec<_> = events.iter().filter(|event| event["name"] == "draw").collect();
    assert_eq!(drawn.len(), writes);
    assert!(drawn.iter().all(|step| step["error"] == false), "{drawn:#?}");
    let disk: Value = serde_json::from_str(&saved).unwrap();
    let receipts = disk["ludwig_saved_commits"].as_array().unwrap();
    assert!(receipts.iter().map(|r| &r["revision"]).eq(drawn.into_iter().map(|step| &step["answer"]["revision"])));
    Book::from_json(&saved).unwrap()
}

#[test]
fn a_rectangle_reopens_as_one_closed_polyline() {
    for &replay in ROUTES {
        let book = reopened(replay, include_str!("../../../../../fixtures/agent/draw-rectangle.json"), 1);
        let items = &book.sheets[0].items;
        assert_eq!(items.len(), 1);
        let Body::Path(body) = &items[0].body else { panic!("expected an analytic path") };
        assert!(body.path.closed());
        let ends: Vec<_> = body
            .path
            .curves()
            .iter()
            .map(|curve| {
                let (_, end) = curve.ends().unwrap();
                [end.x, end.y]
            })
            .collect();
        assert_eq!(ends, [[4000.0, 0.0], [4000.0, 3000.0], [0.0, 3000.0], [0.0, 0.0]]);
    }
}

#[test]
fn a_circle_reopens_at_the_line_endpoint_with_the_exact_radius() {
    for &replay in ROUTES {
        let book = reopened(replay, include_str!("../../../../../fixtures/agent/draw-snapped-circle.json"), 2);
        let items = &book.sheets[0].items;
        assert_eq!(items.len(), 2);
        let (Body::Path(line), Body::Path(ring)) = (&items[0].body, &items[1].body) else {
            panic!("expected two paths")
        };
        let circle = ring.path.circle().expect("the circle stays analytic");
        assert_eq!(circle.center(), line.path.end());
        assert_eq!(circle.center().x, 3000.0);
        assert_eq!(circle.radius(), 500.0);
    }
}

#[test]
fn a_copy_reopens_one_metre_up_from_the_original() {
    for &replay in ROUTES {
        let book = reopened(replay, include_str!("../../../../../fixtures/agent/copy-line.json"), 2);
        let items = &book.sheets[0].items;
        assert_eq!(items.len(), 2);
        for (item, y) in items.iter().zip([0.0, 1000.0]) {
            let Body::Path(line) = &item.body else { panic!("expected an analytic line") };
            assert_eq!([line.path.start().x, line.path.start().y], [0.0, y]);
            assert_eq!([line.path.end().x, line.path.end().y], [3000.0, y]);
        }
    }
}

#[test]
fn a_declined_proposal_leaves_the_original_file_bytes_and_the_model_hears_no() {
    let mut script: Value = serde_json::from_str(DRAW_LINE).unwrap();
    script["approvals"] = json!(["no"]);
    for &replay in ROUTES {
        let (saved, events, ok) = replay(&script.to_string());
        assert!(ok);
        assert_eq!(saved, EMPTY);
        let step = events.iter().find(|event| event["name"] == "draw").unwrap();
        assert_eq!(step["answer"]["refused"]["code"], "declined");
    }
}
