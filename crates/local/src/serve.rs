//! The loopback HTTP server, with the session token, Host and Origin checks.

use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;
use std::io;
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::Duration;

use serde_json::{Value, json};

use crate::http::{self, Head, Line, Watch};

/// Largest accepted request body.
pub const MAX_BODY_BYTES: u64 = 1 << 20;

/// A request reduced to what a route reads.
#[derive(Debug, Clone, Default)]
pub struct Request {
    pub method: String,
    pub path: String,
    pub query: String,
    pub host: Option<String>,
    pub token: Option<String>,
    pub body: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct Reply {
    pub status: u16,
    pub headers: Vec<(&'static str, String)>,
    pub body: Vec<u8>,
}

impl Reply {
    pub fn json(status: u16, value: &Value) -> Self {
        Self {
            status,
            headers: vec![("Content-Type", "application/json".into())],
            body: serde_json::to_vec(value).expect("json value serialises"),
        }
    }

    pub fn error(status: u16, code: &str, detail: &str) -> Self {
        Self::json(status, &json!({ "error": { "code": code, "detail": detail } }))
    }
}

/// 128 random bits in hex: from the system where it gives them as a file, else from the hasher keys it seeds.
pub fn new_token() -> String {
    let mut bits = [0; 16];
    if std::fs::File::open("/dev/urandom").and_then(|mut f| io::Read::read_exact(&mut f, &mut bits)).is_ok() {
        return format!("{:032x}", u128::from_ne_bytes(bits));
    }
    let word = || RandomState::new().hash_one(std::process::id());
    format!("{:016x}{:016x}", word(), word())
}

/// Serves a local JSON API: every path needs the token.
pub fn serve_api(port: u16, ready: impl FnOnce(&str), mut handle: impl FnMut(&Request) -> Reply) -> io::Result<()> {
    let token = new_token();
    let rules = Rules { token: &token, open: |_| false, body: MAX_BODY_BYTES };
    serve_local(
        port,
        rules,
        |port| ready(&url(port, &token)),
        |call, _| {
            if let Some(call) = call {
                let reply = handle(&call.request);
                call.answer(reply);
            }
        },
    )
}

fn url(port: u16, token: &str) -> String {
    format!("http://127.0.0.1:{port}/#{token}")
}

/// Who may ask a local server, and how much they may send.
pub struct Rules<'a> {
    /// Sent as `X-Ludwig-Session`, or as `Authorization: Bearer`.
    pub token: &'a str,
    /// The paths anyone may ask for: they carry no data of the person's.
    pub open: fn(&str) -> bool,
    /// The largest body read, in bytes; for an open path [`MAX_BODY_BYTES`] holds.
    pub body: u64,
}

/// One request that keeps the rules, answered now or later, from any thread.
pub struct Call {
    pub request: Request,
    head: Head,
    line: Line,
}

impl Call {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.head.header(name)
    }

    pub fn answer(self, reply: Reply) {
        self.line.answer(reply);
    }

    /// Says later whether the caller still waits; none when the system has no handle to spare.
    pub fn watch(&self) -> Option<Watch> {
        self.line.watch().ok()
    }
}

/// Binds `127.0.0.1:port` (0 picks a free port), tells `ready` the port, and gives `handle` each request that keeps
/// the rules, with the port. With nothing asked for a second, `handle` gets none: the moment to look after calls
/// that wait. Any other request is refused before its body is read.
pub fn serve_local(
    port: u16,
    rules: Rules<'_>,
    ready: impl FnOnce(u16),
    mut handle: impl FnMut(Option<Call>, u16),
) -> io::Result<()> {
    let (send, calls) = channel();
    let (token, open, body) = (rules.token.to_owned(), rules.open, rules.body);
    let rule = move |head: &Head, port: u16| {
        if open(&head.path) {
            return Ok(MAX_BODY_BYTES);
        }
        // A page of another site sends its own origin; a program that is no browser sends none.
        let origin = head.header("Origin");
        let origin = origin.is_none_or(|o| o.strip_prefix("http://").is_some_and(|host| own(host, port)));
        if origin && authorized(&request(head), port, &token) { Ok(body) } else { Err(forbidden()) }
    };
    let port = http::listen(port, send, rule, |head, body, line| {
        let request = Request { body, ..request(&head) };
        Call { request, head, line }
    })?;
    ready(port);
    loop {
        match calls.recv_timeout(Duration::from_secs(1)) {
            Ok(call) => handle(Some(call), port),
            Err(RecvTimeoutError::Timeout) => handle(None, port),
            Err(RecvTimeoutError::Disconnected) => return Err(io::Error::other("the listener stopped")),
        }
    }
}

/// What the routes read of a request, its body aside.
fn request(head: &Head) -> Request {
    let bearer = || head.header("Authorization").and_then(|a| a.strip_prefix("Bearer "));
    Request {
        method: head.method.clone(),
        path: head.path.clone(),
        query: head.query.clone(),
        host: head.header("Host").map(str::to_owned),
        token: head.header("X-Ludwig-Session").or_else(bearer).map(str::to_owned),
        body: Vec::new(),
    }
}

fn authorized(req: &Request, port: u16, token: &str) -> bool {
    req.token.as_deref() == Some(token) && req.host.as_deref().is_some_and(|host| own(host, port))
}

/// Whether a host, with its port, is this server.
fn own(host: &str, port: u16) -> bool {
    host.strip_prefix("127.0.0.1:").or(host.strip_prefix("localhost:")).is_some_and(|p| p == port.to_string())
}

/// What a request without the token hears: so a program of ours is known without telling it one.
pub const NO_TOKEN: &str = "missing or wrong session token, host or origin";

fn forbidden() -> Reply {
    Reply::error(403, "forbidden", NO_TOKEN)
}
