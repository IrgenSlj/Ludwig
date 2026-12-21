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

fn replay(script: &str) -> (String, Vec<Value>, bool) {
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
    let (saved, events, ok) = replay(DRAW_LINE);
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
    let mut script: Value = serde_json::from_str(DRAW_LINE).unwrap();
    script["approvals"] = json!(["cancel"]);
    let (saved, events, ok) = replay(&script.to_string());
    assert!(!ok);
    assert_eq!(saved, EMPTY);
    assert!(events.iter().any(|event| event["event"] == "approval"));
    assert!(!events.iter().any(|event| event["name"] == "commit"));
    assert_eq!(events.last().unwrap()["outcome"], "cancelled");
}

fn reopened(script: &str, writes: usize) -> Book {
    let (saved, events, ok) = replay(script);
    assert!(ok, "{events:#?}");
    let commits: Vec<_> = events.iter().filter(|event| event["name"] == "commit").collect();
    assert_eq!(commits.len(), writes);
    assert!(commits.iter().all(|commit| commit["error"] == false), "{commits:#?}");
    let disk: Value = serde_json::from_str(&saved).unwrap();
    let receipts = disk["ludwig_saved_commits"].as_array().unwrap();
    assert!(receipts.iter().eq(commits.into_iter().map(|commit| &commit["answer"])));
    Book::from_json(&saved).unwrap()
}

#[test]
fn a_rectangle_reopens_as_one_closed_polyline() {
    let book = reopened(include_str!("../../../fixtures/agent/draw-rectangle.json"), 1);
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

#[test]
fn a_circle_reopens_at_the_line_endpoint_with_the_exact_radius() {
    let book = reopened(include_str!("../../../fixtures/agent/draw-snapped-circle.json"), 2);
    let items = &book.sheets[0].items;
    assert_eq!(items.len(), 2);
    let (Body::Path(line), Body::Path(ring)) = (&items[0].body, &items[1].body) else { panic!("expected two paths") };
    let circle = ring.path.circle().expect("the circle stays analytic");
    assert_eq!(circle.center(), line.path.end());
    assert_eq!(circle.center().x, 3000.0);
    assert_eq!(circle.radius(), 500.0);
}

#[test]
fn a_copy_reopens_one_metre_up_from_the_original() {
    let book = reopened(include_str!("../../../fixtures/agent/copy-line.json"), 2);
    let items = &book.sheets[0].items;
    assert_eq!(items.len(), 2);
    for (item, y) in items.iter().zip([0.0, 1000.0]) {
        let Body::Path(line) = &item.body else { panic!("expected an analytic line") };
        assert_eq!([line.path.start().x, line.path.start().y], [0.0, y]);
        assert_eq!([line.path.end().x, line.path.end().y], [3000.0, y]);
    }
}

#[test]
fn a_loopback_chat_stream_saves_only_after_terminal_approval() {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;
    use std::process::Stdio;
    use std::thread;
    use std::time::Duration;

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    let server = thread::spawn(move || {
        for turn in 0..4 {
            let (mut socket, _) = listener.accept().unwrap();
            socket.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            let mut reader = BufReader::new(&mut socket);
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            assert_eq!(line, "POST /v1/chat/completions HTTP/1.1\r\n");
            let mut length = 0;
            loop {
                line.clear();
                assert_ne!(reader.read_line(&mut line).unwrap(), 0);
                if line == "\r\n" {
                    break;
                }
                if let Some(value) = line.strip_prefix("Content-Length: ") {
                    length = value.trim().parse().unwrap();
                }
            }
            let mut body = vec![0; length];
            reader.read_exact(&mut body).unwrap();
            let body: Value = serde_json::from_slice(&body).unwrap();
            assert_eq!(body["model"], "fixture");
            assert_eq!(body["stream"], true);
            assert_eq!(body["tools"].as_array().unwrap().len(), 5);
            assert_eq!(body["max_tokens"], 4096);
            assert_eq!(body["messages"][0]["role"], "system");
            assert_eq!(body["messages"][1]["content"], "Draw a 3000 mm line");
            let answer: Value = if turn == 0 {
                Value::Null
            } else {
                let content = body["messages"].as_array().unwrap().last().unwrap()["content"].as_str().unwrap();
                serde_json::from_str(content).unwrap()
            };
            let (delta, stop) = if turn == 3 {
                assert!(answer["revision"].as_u64().unwrap() > 0);
                (json!({"content":"The line was saved."}), "stop")
            } else {
                let (name, args) = match turn {
                    0 => ("inspect", json!({"what":"items"})),
                    1 => (
                        "propose",
                        json!({"revision":answer["revision"],"sheet":answer["sheet"],"row":"line",
                        "args":{"refs":[[0,0],[3000,0]]},"checks":[{"item":0,"length":3000}]}),
                    ),
                    _ => ("commit", json!({"proposal":answer["proposal"]})),
                };
                (
                    json!({"tool_calls":[{"index":0,"id":format!("turn-{turn}"),"function":{"name":name,"arguments":args.to_string()}}]}),
                    "tool_calls",
                )
            };
            let event = json!({"choices":[{"index":0,"delta":delta,"finish_reason":stop}]});
            let stream = format!("data: {event}\r\n\r\ndata: [DONE]\r\n\r\n");
            write!(socket, "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nContent-Type: text/event-stream\r\n\r\n")
                .unwrap();
            for block in stream.as_bytes().chunks(17) {
                write!(socket, "{:X};step=test\r\n", block.len()).unwrap();
                socket.write_all(block).unwrap();
                socket.write_all(b"\r\n").unwrap();
            }
            socket.write_all(b"0\r\nX-Test: done\r\n\r\n").unwrap();
        }
    });
    let dir = fixture_dir();
    let book = dir.join("book.json");
    fs::write(&book, EMPTY).unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_ludwig"))
        .args(["draft", "agent"])
        .arg(&book)
        .args(["--model", "fixture", "--url", &url, "--task", "Draw a 3000 mm line"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(b"yes\n").unwrap();
    let output = child.wait_with_output().unwrap();
    let saved = fs::read_to_string(&book).unwrap();
    fs::remove_dir_all(dir).unwrap();
    assert!(
        output.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    server.join().unwrap();
    let reopened = Book::from_json(&saved).unwrap();
    let items = &reopened.sheets[0].items;
    assert_eq!(items.len(), 1);
    let Body::Path(body) = &items[0].body else { panic!("expected a line") };
    assert_eq!(body.path.end().x, 3000.0);
    let log = String::from_utf8(output.stdout).unwrap();
    assert!(log.contains("\"event\":\"approval\""));
    assert!(log.contains("The line was saved."));
}
