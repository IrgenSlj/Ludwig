//! The loopback HTTP server, with the session token, Host and Origin checks, and the preview served over it.

use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;
use std::io;
use std::path::PathBuf;
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::Duration;

use ludwig_engine::persist;
use ludwig_engine::session::Session;
use serde_json::json;

use crate::api::{self, Files, Reply, Request};
use crate::http::{self, Head, Line};
use crate::saved_file::{OpenedFile, SaveError};

/// The browser client, built into the binary.
pub const INDEX_HTML: &str = include_str!("../../../apps/web/index.html");

/// Largest accepted request body.
pub const MAX_BODY_BYTES: u64 = 1 << 20;

/// A running preview: the session plus where it saves and exports.
pub struct Preview {
    session: Session,
    document: OpenedFile,
    scratch: PathBuf,
    token: String,
    port: u16,
}

/// 128 bits from the OS-seeded hasher keys, in hex; enough for a per-run loopback token.
pub fn new_token() -> String {
    let word = || RandomState::new().hash_one(std::process::id());
    format!("{:016x}{:016x}", word(), word())
}

impl Preview {
    pub fn new(session: Session, document: OpenedFile, port: u16) -> Self {
        let scratch = std::env::temp_dir().join(format!("ludwig-preview-{}", std::process::id()));
        Self { session, document, scratch, token: new_token(), port }
    }

    pub fn token(&self) -> &str {
        &self.token
    }

    /// Answers one request. Pure with respect to the network, so tests drive it directly.
    pub fn handle(&mut self, req: &Request) -> Reply {
        if req.path == "/" || req.path == "/index.html" {
            return Reply::html(INDEX_HTML);
        }
        if !req.path.starts_with("/api/") {
            return Reply::error(404, "not_found", &req.path);
        }
        if !authorized(req, self.port, &self.token) {
            return forbidden();
        }
        if req.method == "POST" && req.path == "/api/save" {
            return self.save();
        }
        let files = Files { scratch: Some(&self.scratch) };
        api::route(&mut self.session, files, req)
    }

    fn save(&mut self) -> Reply {
        let text = persist::to_json(self.session.document());
        let saved = self.document.save(text.into_bytes());
        let path = self.document.path().display();
        match saved {
            Ok(()) => Reply::json(200, &json!({"path": path.to_string(), "revision": self.session.revision()})),
            Err(SaveError::Changed) => {
                Reply::error(409, "file_changed", "the saved model changed on disk; your edits are still open")
            }
            Err(SaveError::Io(e)) => Reply::error(500, "io", &format!("{path}: {e}")),
            Err(SaveError::Uncertain(e)) => Reply::error(
                500,
                "save_uncertain",
                &format!("replacing {path} succeeded but syncing its directory failed: {e}"),
            ),
        }
    }

    /// Binds `127.0.0.1:port` (0 picks a free port), reports the URL through
    /// `ready`, and serves until the process ends.
    pub fn serve(mut self, ready: impl FnOnce(&str)) -> io::Result<()> {
        let token = self.token.clone();
        let rules = Rules { token: &token, open: |path| !path.starts_with("/api/"), body: MAX_BODY_BYTES };
        serve_local(
            self.port,
            rules,
            |port| ready(&url(port, &token)),
            |call, port| {
                self.port = port;
                if let Some(call) = call {
                    let reply = self.handle(&call.request);
                    call.answer(reply);
                }
            },
        )
    }
}

/// Serves a local JSON API with the same loopback and session access rules as the preview.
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

fn forbidden() -> Reply {
    Reply::error(403, "forbidden", "missing or wrong session token, host or origin")
}

impl Drop for Preview {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.scratch);
    }
}
