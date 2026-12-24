//! The HTTP transport's rules: statuses, sessions and headers, for both kinds of version.

use ludwig_agent::pad::PadDocument;
use ludwig_mcp::http::{Answer, Http, Post};
use ludwig_mcp::{
    Approval, HEADER_MISMATCH, INVALID_PARAMS, INVALID_REQUEST, METHOD_NOT_FOUND, MISSING_CAPABILITY, PARSE_ERROR,
    UNSUPPORTED_VERSION,
};
use ludwig_sketchbook::pad::{Command, Config, Pad};
use ludwig_sketchbook::tool::catalogue::Catalogue;
use serde_json::{Value, json};
use std::sync::atomic::{AtomicU32, Ordering};

const NEW: &str = "2026-07-28";
const OLD: &str = "2025-11-25";

fn pad() -> Pad {
    let catalogue = Catalogue::with(&ludwig_drafting::ENTRIES);
    let mut pad = Pad::new(Config { project: "test".into(), seed: 7, epoch_ms: 1.0e12, catalogue });
    pad.command(Command::Resize { width: 800.0, height: 600.0, from: None }).unwrap();
    pad
}

fn name() -> String {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    format!("session-{}", NEXT.fetch_add(1, Ordering::Relaxed))
}

fn http(approval: Approval) -> Http {
    Http::new(&ludwig_drafting::ARGUMENTS, approval, name)
}

fn body(answer: &Answer) -> Value {
    serde_json::from_str(answer.body.as_deref().unwrap()).unwrap()
}

/// The status and the error's code.
fn fault(answer: &Answer) -> (u16, i64) {
    (answer.status, body(answer)["error"]["code"].as_i64().unwrap())
}

fn old(method: &str, params: Value) -> String {
    json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string()
}

fn new(version: &str, method: &str, mut params: Value) -> String {
    params["_meta"] = json!({"io.modelcontextprotocol/protocolVersion": version,
        "io.modelcontextprotocol/clientCapabilities": {}});
    old(method, params)
}

const INITIALIZED: &str = r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#;

fn begin(http: &mut Http, doc: &mut PadDocument<'_>, capabilities: Value) -> String {
    let hello = old("initialize", json!({"protocolVersion": OLD, "capabilities": capabilities}));
    let answer = http.post(doc, &Post { body: &hello, ..Post::default() });
    assert_eq!(answer.status, 200);
    assert_eq!(body(&answer)["result"]["protocolVersion"], OLD);
    answer.session.expect("a session begins")
}

/// Whether an agent that connects may set the window's views, and is told of them and of undo.
fn told(mut http: Http) -> (bool, bool, bool) {
    let mut pad = pad();
    let mut doc = PadDocument::new(&mut pad);
    let hello = old("initialize", json!({"protocolVersion": OLD, "capabilities": {}}));
    let hello = http.post(&mut doc, &Post { body: &hello, ..Post::default() });
    let said = body(&hello)["result"]["instructions"].as_str().unwrap().to_owned();
    let post = Post { version: Some(OLD), session: hello.session.as_deref(), ..Post::default() };
    http.post(&mut doc, &Post { body: INITIALIZED, ..post });
    let listed = body(&http.post(&mut doc, &Post { body: &old("tools/list", json!({})), ..post }));
    let views = listed["result"]["tools"].as_array().unwrap().iter().any(|tool| tool["name"] == "views");
    (views, said.contains("views sets"), said.contains("undo"))
}

#[test]
fn beside_a_window_its_views_are_served_where_steps_are_taken_at_once_too() {
    assert_eq!(told(http(Approval::Checked)), (false, false, false), "a book with no window");
    assert_eq!(told(http(Approval::Checked).beside_window()), (true, true, true));
    assert_eq!(told(http(Approval::Window).beside_window()), (true, true, false), "a step waits for the person");
}

#[test]
fn a_session_begins_with_initialize_and_ends_with_the_next() {
    let mut pad = pad();
    let mut doc = PadDocument::new(&mut pad);
    let mut http = http(Approval::Checked);
    let list = old("tools/list", json!({}));
    let post = Post { version: Some(OLD), body: &list, ..Post::default() };
    assert_eq!(fault(&http.post(&mut doc, &post)), (400, INVALID_REQUEST), "no session named");
    let early = Post { session: Some("session-x"), ..post };
    assert_eq!(fault(&http.post(&mut doc, &early)), (404, INVALID_REQUEST), "none has begun");

    let first = begin(&mut http, &mut doc, json!({}));
    let mine = Post { session: Some(&first), ..post };
    let taken = http.post(&mut doc, &Post { body: INITIALIZED, ..mine });
    assert_eq!(taken, Answer { status: 202, session: None, body: None });
    let listed = http.post(&mut doc, &mine);
    assert_eq!((listed.status, &listed.session), (200, &None));
    assert_eq!(body(&listed)["result"]["tools"].as_array().unwrap().len(), 5);
    assert_eq!(http.post(&mut doc, &Post { version: None, ..mine }).status, 200, "the header may be missing");
    let unknown = old("tools/x", json!({}));
    assert_eq!(fault(&http.post(&mut doc, &Post { body: &unknown, ..mine })), (200, METHOD_NOT_FOUND));

    let bad = old("initialize", json!({}));
    assert_eq!(fault(&http.post(&mut doc, &Post { body: &bad, ..Post::default() })), (200, INVALID_PARAMS));
    assert_eq!(http.post(&mut doc, &mine).status, 200, "a failed initialize ends nothing");

    let second = begin(&mut http, &mut doc, json!({}));
    assert_ne!(first, second);
    assert_eq!(fault(&http.post(&mut doc, &mine)), (404, INVALID_REQUEST), "the first agent is told");
    assert_eq!(http.post(&mut doc, &Post { body: INITIALIZED, ..mine }).status, 404);
    assert_eq!(http.post(&mut doc, &Post { session: Some(&second), ..post }).status, 200);
}

#[test]
fn a_stateless_request_says_the_same_in_headers_and_body() {
    let mut pad = pad();
    let mut doc = PadDocument::new(&mut pad);
    let mut http = http(Approval::Checked);
    let call = new(NEW, "tools/call", json!({"name": "inspect", "arguments": {"what": "sheets"}}));
    let post = Post {
        version: Some(NEW),
        method: Some("tools/call"),
        name: Some("inspect"),
        session: Some("an old one is ignored"),
        body: &call,
    };
    let answer = http.post(&mut doc, &post);
    assert_eq!((answer.status, &answer.session), (200, &None));
    assert_eq!(body(&answer)["result"]["isError"], false);
    assert_eq!(http.post(&mut doc, &Post { name: Some("=?base64?aW5zcGVjdA==?="), ..post }).status, 200);

    let wrong = [
        Post { version: None, ..post },
        Post { version: Some(OLD), ..post },
        Post { method: None, ..post },
        Post { method: Some("tools/list"), ..post },
        Post { name: None, ..post },
        Post { name: Some("commit"), ..post },
        Post { name: Some("=?base64?aW5z?="), ..post },
        Post { name: Some("=?base64?a!?="), ..post },
        Post { body: &old("tools/call", json!({"name": "inspect"})), ..post },
    ];
    for post in wrong {
        assert_eq!(fault(&http.post(&mut doc, &post)), (400, HEADER_MISMATCH), "{post:?}");
    }
}

#[test]
fn a_stateless_error_has_its_status() {
    let mut pad = pad();
    let mut doc = PadDocument::new(&mut pad);
    let mut http = http(Approval::Checked);
    let mut send = |version: &str, method: &str, params: Value, name: Option<&str>| {
        let body = new(version, method, params);
        let post = Post { version: Some(version), method: Some(method), name, session: None, body: &body };
        http.post(&mut doc, &post)
    };
    assert_eq!(fault(&send(NEW, "ping", json!({}), None)), (404, METHOD_NOT_FOUND));
    let unknown = send("1900-01-01", "tools/list", json!({}), None);
    assert_eq!(fault(&unknown), (400, UNSUPPORTED_VERSION));
    assert_eq!(body(&unknown)["error"]["data"]["supported"][0], NEW);
    assert_eq!(fault(&send(NEW, "tools/call", json!({"name": "x"}), Some("x"))), (200, INVALID_PARAMS));
    let refused = send(NEW, "tools/call", json!({"name": "commit", "arguments": {"proposal": "p"}}), Some("commit"));
    assert_eq!((refused.status, body(&refused)["result"]["isError"].clone()), (200, json!(true)));

    let mut say = |version, text: &str| http.post(&mut doc, &Post { version, body: text, ..Post::default() });
    assert_eq!(fault(&say(None, "{")), (400, PARSE_ERROR));
    assert_eq!(fault(&say(Some("1900-01-01"), INITIALIZED)), (400, UNSUPPORTED_VERSION));
    assert_eq!(say(Some(NEW), INITIALIZED).status, 202);
    assert_eq!(fault(&say(Some(NEW), r#"{"jsonrpc":"2.0","id":3,"result":{}}"#)), (400, INVALID_REQUEST));
}

/// Plain JSON has no way to put a question to the person while a call waits: the commit is refused, not left hanging.
/// A stateless client gets the question as its answer.
#[test]
fn a_commit_that_asks_is_refused_after_initialize_and_answered_with_the_question_without() {
    let mut pad = pad();
    let mut doc = PadDocument::new(&mut pad);
    let mut http = http(Approval::Ask);
    let session = begin(&mut http, &mut doc, json!({"elicitation": {}}));
    let mut call = |name: &str, args: Value| {
        let text = old("tools/call", json!({"name": name, "arguments": args}));
        let post = Post { version: Some(OLD), session: Some(&session), body: &text, ..Post::default() };
        body(&http.post(&mut doc, &post))["result"].clone()
    };
    call("inspect", json!({"what": "sheets"}));
    let line = json!({"revision": 0, "sheet": "sheet-1", "row": "line", "args": {"refs": [[0, 0], [30, 40]]},
        "checks": [{"item": 0, "length": 50}]});
    let proposal = call("propose", line)["structuredContent"]["proposal"].clone();
    let refused = call("commit", json!({"proposal": proposal}));
    assert!(refused["content"][0]["text"].as_str().unwrap().contains("cannot_ask"), "{refused}");

    let mut text: Value =
        serde_json::from_str(&new(NEW, "tools/call", json!({"name": "commit", "arguments": {"proposal": proposal}})))
            .unwrap();
    text["params"]["_meta"]["io.modelcontextprotocol/clientCapabilities"] = json!({"elicitation": {}});
    let plain = new(NEW, "tools/call", json!({"name": "commit", "arguments": {"proposal": proposal}}));
    let text = text.to_string();
    let post =
        Post { version: Some(NEW), method: Some("tools/call"), name: Some("commit"), session: None, body: &text };
    assert_eq!(body(&http.post(&mut doc, &post))["result"]["resultType"], "input_required");
    assert_eq!(fault(&http.post(&mut doc, &Post { body: &plain, ..post })), (400, MISSING_CAPABILITY), "no forms");
}
