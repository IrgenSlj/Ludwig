//! The local server's rules over real sockets: who is let in, how much is read, and an answer that comes later.

use ludwig_preview::{Call, Reply, Rules, serve_local};
use serde_json::json;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::mpsc;
use std::time::Duration;

const TOKEN: &str = "0123456789abcdef0123456789abcdef";
const MOST: u64 = 2 << 20;

/// A server that says what it was asked, keeps `/wait` until a second is quiet, and answers it then.
fn server() -> u16 {
    let (tell, told) = mpsc::channel();
    std::thread::spawn(move || {
        let rules = Rules { token: TOKEN, open: |path| path == "/", body: MOST };
        let mut waiting: Option<Call> = None;
        let ready = |port| tell.send(port).unwrap();
        let _ = serve_local(0, rules, ready, |call, _| match call {
            Some(call) if call.request.path == "/wait" => waiting = Some(call),
            Some(call) => {
                let said = json!({"bytes": call.request.body.len(), "query": call.request.query,
                    "session": call.header("mcp-session-id"), "waiting": waiting.is_some()});
                call.answer(Reply::json(200, &said));
            }
            None => {
                if let Some(call) = waiting.take() {
                    call.answer(Reply::json(200, &json!("later")));
                }
            }
        });
    });
    told.recv().unwrap()
}

/// Sends a request head as given, then `body`; returns the status and the answer's body.
fn send(port: u16, head: &str, body: &[u8]) -> (u16, String) {
    let mut tcp = TcpStream::connect(("127.0.0.1", port)).unwrap();
    tcp.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    let head = head.replace("PORT", &port.to_string());
    write!(tcp, "{}\r\nConnection: close\r\n\r\n", head.replace('\n', "\r\n")).unwrap();
    let _ = tcp.write_all(body); // a refused body may meet a closed door
    let mut reply = Vec::new();
    let _ = tcp.read_to_end(&mut reply);
    let reply = String::from_utf8(reply).unwrap();
    let (head, body) = reply.split_once("\r\n\r\n").unwrap();
    (head.split_ascii_whitespace().nth(1).unwrap().parse().unwrap(), body.to_owned())
}

#[test]
fn only_this_page_and_programs_with_the_token_are_let_in() {
    let port = server();
    let ask = |rest: &str| send(port, &format!("GET /x?a=1 HTTP/1.1\n{rest}"), b"");
    let host = "Host: 127.0.0.1:PORT";
    let token = format!("X-Ludwig-Session: {TOKEN}");
    let (status, said) = ask(&format!("{host}\n{token}\nMcp-Session-Id: s1"));
    assert_eq!((status, said.as_str()), (200, r#"{"bytes":0,"query":"a=1","session":"s1","waiting":false}"#));
    for good in [
        format!("Host: localhost:PORT\n{token}"),
        format!("{host}\nAuthorization: Bearer {TOKEN}"),
        format!("{host}\n{token}\nOrigin: http://127.0.0.1:PORT"),
        format!("{host}\n{token}\nOrigin: http://localhost:PORT"),
    ] {
        assert_eq!(ask(&good).0, 200, "{good}");
    }
    for bad in [
        host.to_owned(),
        format!("{host}\nX-Ludwig-Session: 0"),
        format!("{host}\nAuthorization: {TOKEN}"),
        format!("Host: site.test:PORT\n{token}"),
        format!("Host: 127.0.0.1\n{token}"),
        format!("{host}\n{token}\nOrigin: http://site.test"),
        format!("{host}\n{token}\nOrigin: http://127.0.0.1:1"),
        format!("{host}\n{token}\nOrigin: http://127.0.0.1:PORT.site.test"),
        format!("{host}\n{token}\nOrigin: null"),
    ] {
        assert_eq!(ask(&bad).0, 403, "{bad}");
    }
    assert_eq!(send(port, "GET / HTTP/1.1\nHost: 127.0.0.1:PORT", b"").0, 200, "an open path needs no token");
}

#[test]
fn a_body_is_read_after_the_token_and_up_to_its_limit() {
    let port = server();
    let post = |path: &str, token: &str, bytes: u64, body: &[u8]| {
        let head =
            format!("POST {path} HTTP/1.1\nHost: 127.0.0.1:PORT\nX-Ludwig-Session: {token}\nContent-Length: {bytes}");
        send(port, &head, body)
    };
    let full = vec![b'x'; MOST as usize];
    let (status, said) = post("/x", TOKEN, MOST, &full);
    assert!(status == 200 && said.contains(r#""bytes":2097152"#), "{status} {said}");
    // These send no body at all: the answer comes without waiting for one.
    assert_eq!(post("/x", TOKEN, MOST + 1, b"").0, 413);
    assert_eq!(post("/x", "0", MOST, b"").0, 403);
    assert_eq!(post("/", "0", MOST, b"").0, 413, "an open path reads no more than 1 MiB");
}

#[test]
fn a_refused_caller_that_never_sends_its_body_holds_nobody_up() {
    let port = server();
    let mut stalled = TcpStream::connect(("127.0.0.1", port)).unwrap();
    write!(stalled, "POST /x HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Length: 9000\r\n\r\n").unwrap();
    let mut first = [0; 12];
    stalled.read_exact(&mut first).unwrap();
    assert_eq!(&first, b"HTTP/1.1 403");
    let head = format!("GET /x HTTP/1.1\nHost: 127.0.0.1:PORT\nX-Ludwig-Session: {TOKEN}");
    assert_eq!(send(port, &head, b"").0, 200, "the next one is served while the first still holds its line");
}

#[test]
fn a_call_may_wait_while_others_are_answered() {
    let port = server();
    let head = |path: &str| format!("GET {path} HTTP/1.1\nHost: 127.0.0.1:PORT\nX-Ludwig-Session: {TOKEN}");
    let wait = head("/wait");
    let waiting = std::thread::spawn(move || send(port, &wait, b""));
    while !send(port, &head("/x"), b"").1.contains(r#""waiting":true"#) {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(waiting.join().unwrap(), (200, "\"later\"".to_owned()));
}
