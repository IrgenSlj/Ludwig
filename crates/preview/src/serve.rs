//! The loopback HTTP server over the routes, with the session token and Host checks.

use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;
use std::io::{self, Read};
use std::net::SocketAddr;
use std::path::PathBuf;

use ludwig_engine::persist;
use ludwig_engine::session::Session;
use serde_json::json;
use tiny_http::{Header, Server};

use crate::api::{self, Files, Reply, Request};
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

/// 128 bits from the OS-seeded hasher keys; enough for a per-run loopback token.
fn new_token() -> String {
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
        serve(self.port, &token, ready, |req, port| {
            self.port = port;
            self.handle(req)
        })
    }
}

/// Serves a local JSON API with the same loopback and session access rules as the preview.
pub fn serve_api(port: u16, ready: impl FnOnce(&str), mut handle: impl FnMut(&Request) -> Reply) -> io::Result<()> {
    let token = new_token();
    serve(port, &token, ready, |req, port| if authorized(req, port, &token) { handle(req) } else { forbidden() })
}

fn authorized(req: &Request, port: u16, token: &str) -> bool {
    req.token.as_deref() == Some(token)
        && req
            .host
            .as_deref()
            .is_some_and(|host| host == format!("127.0.0.1:{port}") || host == format!("localhost:{port}"))
}

fn forbidden() -> Reply {
    Reply::error(403, "forbidden", "missing or wrong session token or host")
}

fn serve(
    port: u16,
    token: &str,
    ready: impl FnOnce(&str),
    mut handle: impl FnMut(&Request, u16) -> Reply,
) -> io::Result<()> {
    let server = Server::http(SocketAddr::from(([127, 0, 0, 1], port))).map_err(io::Error::other)?;
    let port = server.server_addr().to_ip().map_or(port, |a| a.port());
    ready(&format!("http://127.0.0.1:{port}/#{token}"));
    for mut raw in server.incoming_requests() {
        let (path, query) = match raw.url().split_once('?') {
            Some((p, q)) => (p.to_owned(), q.to_owned()),
            None => (raw.url().to_owned(), String::new()),
        };
        let mut req = Request {
            method: raw.method().as_str().to_owned(),
            path,
            query,
            host: header(&raw, "Host"),
            token: header(&raw, "X-Ludwig-Session"),
            body: Vec::new(),
        };
        let reply = if raw.body_length().is_some_and(|n| n as u64 > MAX_BODY_BYTES) {
            Reply::error(413, "too_large", "request body over 1 MiB")
        } else {
            match raw.as_reader().take(MAX_BODY_BYTES + 1).read_to_end(&mut req.body) {
                Ok(_) if req.body.len() as u64 > MAX_BODY_BYTES => {
                    Reply::error(413, "too_large", "request body over 1 MiB")
                }
                Ok(_) => handle(&req, port),
                Err(e) => Reply::error(400, "bad_request", &e.to_string()),
            }
        };
        let mut response = tiny_http::Response::from_data(reply.body).with_status_code(reply.status);
        for (k, v) in reply.headers {
            response.add_header(Header::from_bytes(k.as_bytes(), v.as_bytes()).expect("static header"));
        }
        response.add_header(Header::from_bytes(&b"Cache-Control"[..], &b"no-store"[..]).expect("static header"));
        let _ = raw.respond(response);
    }
    Ok(())
}

impl Drop for Preview {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.scratch);
    }
}

fn header(raw: &tiny_http::Request, name: &'static str) -> Option<String> {
    raw.headers().iter().find(|h| h.field.equiv(name)).map(|h| h.value.as_str().to_owned())
}
