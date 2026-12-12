//! The browser host end to end on the test kernel: open, framed requests, a command, save without a disk.

use ludwig_preview_web::{Host, parse};
use serde_json::Value;

fn call(host: &mut Host, framed: &str) -> (u16, Value) {
    let r = host.request(framed.as_bytes());
    (r.status, r.value())
}

#[test]
fn frames_read_method_path_query_and_body() {
    let r = parse(b"POST /api/undo?x=1\n{\"base_revision\":3}").unwrap();
    assert_eq!((r.method.as_str(), r.path.as_str(), r.query.as_str()), ("POST", "/api/undo", "x=1"));
    assert_eq!(r.body, b"{\"base_revision\":3}");
    assert!(parse(b"GET /api/state").unwrap().body.is_empty());
    assert!(parse(b"GET api/state").is_none());
    assert!(parse(b"nonsense").is_none());
}

#[test]
fn a_session_opens_edits_and_saves_without_a_disk() {
    let mut host = Host::default();
    assert_eq!(call(&mut host, "GET /api/state").0, 409, "nothing open yet");
    let opened = host.open(b"");
    assert_eq!(opened.status, 200);
    assert_eq!(opened.value()["revision"], 1);

    let (status, saved) = call(&mut host, "POST /api/save");
    assert_eq!(status, 200);
    let file = saved["file"].as_str().unwrap();
    assert_eq!(Host::default().open(file.as_bytes()).status, 200, "the saved text opens again");

    let (status, _) = call(&mut host, "GET /api/step?part=1&unit=mm");
    assert_eq!(status, 501);
    let (status, _) = call(&mut host, "POST /api/undo\n{\"base_revision\":1}");
    assert_eq!(status, 422, "nothing to undo");
    let (status, _) = call(&mut host, "POST /api/undo\n{\"base_revision\":7}");
    assert_eq!(status, 409, "stale revision");
}
