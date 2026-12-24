//! A chat server that streams a script's turns, and a person who answers when the program asks.

use super::{Body, Book, DRAW_LINE, EMPTY, Ran, fixture_dir};
use serde_json::{Value, json};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

const RETRY: &str = include_str!("../../../../../fixtures/agent/retry-stale-line.json");

type Requests = Arc<Mutex<Vec<Value>>>;

pub fn replay(script: &str) -> Ran {
    draw(script, |_| ()).0
}

/// Runs the script's task against a server that streams its turns. `asked` sees the book at each approval, before
/// the script's answer is typed.
fn draw(script: &str, asked: impl FnMut(&Path)) -> (Ran, Requests) {
    let script: Value = serde_json::from_str(script).unwrap();
    let (url, requests) = serve(script["turns"].as_array().unwrap().clone());
    (attend(&script, &url, |_| (), asked).0, requests)
}

/// Runs the script's task on a model server, answers each approval, and returns what the terminal showed too. `set`
/// prepares the program.
pub fn attend(
    script: &Value,
    url: &str,
    set: impl FnOnce(&mut Command),
    mut asked: impl FnMut(&Path),
) -> (Ran, String) {
    let dir = fixture_dir();
    let book = dir.join("book.json");
    fs::write(&book, EMPTY).unwrap();
    let mut program = Command::new(env!("CARGO_BIN_EXE_ludwig"));
    program
        .args(["draft", "agent"])
        .arg(&book)
        .args(["--model", "fixture", "--url", url, "--task", script["task"].as_str().unwrap()])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    set(&mut program);
    let mut child = program.spawn().unwrap();
    let mut answers = script["approvals"].as_array().unwrap().iter();
    let mut typed = child.stdin.take().unwrap();
    let mut events = Vec::new();
    for line in BufReader::new(child.stdout.take().unwrap()).lines() {
        let event: Value = serde_json::from_str(&line.unwrap()).unwrap();
        if event["event"] == "approval" {
            asked(&book);
            writeln!(typed, "{}", answers.next().unwrap().as_str().unwrap()).unwrap();
        }
        events.push(event);
    }
    let output = child.wait_with_output().unwrap();
    let saved = fs::read_to_string(&book).unwrap();
    fs::remove_dir_all(dir).unwrap();
    let terminal = String::from_utf8(output.stderr).unwrap();
    let approvals = events.iter().filter(|event| event["event"] == "approval").count();
    assert_eq!(terminal.matches("Save it? yes, no or cancel: ").count(), approvals, "{terminal}");
    ((saved, events, output.status.success()), terminal)
}

/// Answers one request for each turn, and keeps the requests.
fn serve(turns: Vec<Value>) -> (String, Requests) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    let requests = Requests::default();
    let log = Arc::clone(&requests);
    thread::spawn(move || {
        for turn in turns {
            let (mut socket, _) = listener.accept().unwrap();
            socket.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            let request = request(&mut socket);
            let stream = stream(turn, request["messages"].as_array().unwrap());
            log.lock().unwrap().push(request);
            write!(socket, "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nContent-Type: text/event-stream\r\n\r\n")
                .unwrap();
            let marked = stream.find("[DONE]").unwrap() + "[DONE]".len();
            let mut sent = 0;
            let mut send = |block: &[u8]| {
                sent += block.len();
                write!(socket, "{:X};step=test\r\n", block.len())?;
                socket.write_all(block)?;
                socket.write_all(b"\r\n")
            };
            let end = stream.as_bytes().chunks(17).try_for_each(&mut send);
            // The client may leave at the stream's end marker, before the body's own end.
            assert!(end.is_ok() || sent >= marked, "the client left before the stream's end: {end:?}");
            let _ = socket.write_all(b"0\r\nX-Test: done\r\n\r\n");
        }
    });
    (url, requests)
}

fn request(socket: &mut TcpStream) -> Value {
    let mut reader = BufReader::new(socket);
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    assert_eq!(line, "POST /v1/chat/completions HTTP/1.1\r\n");
    let mut length = 0;
    while line != "\r\n" {
        line.clear();
        assert_ne!(reader.read_line(&mut line).unwrap(), 0);
        if let Some(value) = line.strip_prefix("Content-Length: ") {
            length = value.trim().parse().unwrap();
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).unwrap();
    serde_json::from_slice(&body).unwrap()
}

/// One turn as the server's event stream.
pub fn stream(mut turn: Value, messages: &[Value]) -> String {
    resolve(&mut turn["args"], messages);
    let (delta, stop) = match turn["tool"].as_str() {
        None => (json!({"content":turn["text"]}), "stop"),
        Some(name) => {
            let function = json!({"name":name,"arguments":turn["args"].to_string()});
            (json!({"tool_calls":[{"index":0,"id":turn["id"],"function":function}]}), "tool_calls")
        }
    };
    let event = json!({"choices":[{"index":0,"delta":delta,"finish_reason":stop}]});
    format!("data: {event}\r\n\r\ndata: [DONE]\r\n\r\n")
}

/// Puts the tool answers the request carries in place of the script's references to them.
fn resolve(value: &mut Value, messages: &[Value]) {
    if let Some(reference) = value.get("$result") {
        let answer = messages.iter().find(|message| message["tool_call_id"] == reference[0]).unwrap();
        let answer: Value = serde_json::from_str(answer["content"].as_str().unwrap()).unwrap();
        *value = answer.pointer(reference[1].as_str().unwrap()).unwrap().clone();
        return;
    }
    match value {
        Value::Object(fields) => fields.values_mut().for_each(|field| resolve(field, messages)),
        Value::Array(items) => items.iter_mut().for_each(|item| resolve(item, messages)),
        _ => {}
    }
}

/// Another program saves a line in the book.
fn another_writer(book: &Path) {
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/agent/draw-line.json");
    let ludwig = env!("CARGO_BIN_EXE_ludwig");
    let output = Command::new(ludwig).args(["draft", "agent"]).arg(book).args(["--script", script]).output().unwrap();
    assert!(output.status.success());
}

#[test]
fn a_loopback_chat_stream_saves_only_after_terminal_approval() {
    let mut asked = 0;
    let ((saved, events, ok), requests) = draw(DRAW_LINE, |book| {
        assert_eq!(fs::read_to_string(book).unwrap(), EMPTY);
        asked += 1;
    });
    assert!(ok, "{events:#?}");
    assert_eq!(asked, 1);
    assert_ne!(saved, EMPTY);
    let requests = requests.lock().unwrap();
    assert_eq!(requests.len(), 3);
    for request in requests.iter() {
        assert_eq!(request["model"], "fixture");
        assert_eq!(request["stream"], true);
        assert_eq!(request["max_tokens"], 4096);
        assert_eq!(request["tools"].as_array().unwrap().len(), 4);
        assert_eq!(request["messages"][0]["role"], "system");
        assert_eq!(request["messages"][1]["content"], "Draw a 3000 mm horizontal line and check its length.");
    }
}

#[test]
fn a_stale_approval_over_loopback_keeps_both_lines() {
    both_lines(draw(RETRY, writes_once()).0);
}

#[cfg(unix)]
#[test]
fn a_stale_approval_with_a_hosted_model_keeps_both_lines() {
    both_lines(super::hosted::draw(RETRY, writes_once()).ran);
}

/// Another program saves a line at the first approval only.
fn writes_once() -> impl FnMut(&Path) {
    let mut asked = 0;
    move |book| {
        if asked == 0 {
            another_writer(book);
        }
        asked += 1;
    }
}

fn both_lines((saved, events, ok): Ran) {
    assert!(ok, "{events:#?}");
    let steps: Vec<_> = events.iter().filter(|event| event["name"] == "draw").collect();
    assert_eq!(steps[0]["answer"]["refused"]["code"], "file_changed");
    assert_eq!(steps[1]["error"], false);
    let book = Book::from_json(&saved).unwrap();
    let ys: Vec<_> = book.sheets[0]
        .items
        .iter()
        .map(|item| match &item.body {
            Body::Path(line) => line.path.end().y,
            _ => panic!("expected a line"),
        })
        .collect();
    assert_eq!(ys, [0.0, 1000.0]);
}

#[test]
fn a_stale_approval_alone_leaves_the_other_writers_file_bytes() {
    let mut script: Value = serde_json::from_str(RETRY).unwrap();
    let turns = script["turns"].as_array_mut().unwrap();
    turns.drain(2..turns.len() - 1);
    let mut theirs = String::new();
    let ((saved, events, _), _) = draw(&script.to_string(), |book| {
        another_writer(book);
        theirs = fs::read_to_string(book).unwrap();
    });
    assert_eq!(saved, theirs);
    let step = events.iter().find(|event| event["name"] == "draw").unwrap();
    assert_eq!(step["answer"]["refused"]["code"], "file_changed");
}
