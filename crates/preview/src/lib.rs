//! The loopback session endpoint: serves the browser preview
//! (`apps/web/index.html`) and a small JSON API over one engine
//! [`Session`]. The browser is a client of the same commands as every other
//! client; it never edits geometry itself.
//!
//! Requests are handled one at a time on the thread that owns the session,
//! so the document has a single writer. API requests must carry the session
//! token in `X-Ludwig-Session` and a loopback `Host`, which keeps other web
//! pages and DNS-rebinding hosts from driving the session.

#![forbid(unsafe_code)]

mod api;

use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;
use std::io::{self, Read};
use std::net::SocketAddr;
use std::path::PathBuf;

use ludwig_engine::session::Session;
use tiny_http::{Header, Server};

pub use api::{Reply, Request};

/// The browser client, built into the binary.
pub const INDEX_HTML: &str = include_str!("../../../apps/web/index.html");

/// Largest accepted request body.
pub const MAX_BODY_BYTES: u64 = 1 << 20;

/// A running preview: the session plus where it saves and exports.
pub struct Preview {
    session: Session,
    doc_path: PathBuf,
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
    pub fn new(session: Session, doc_path: PathBuf, port: u16) -> Self {
        let scratch = std::env::temp_dir().join(format!("ludwig-preview-{}", std::process::id()));
        Self { session, doc_path, scratch, token: new_token(), port }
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
        let host_ok = req.host.as_deref().is_some_and(|h| {
            [format!("127.0.0.1:{}", self.port), format!("localhost:{}", self.port)].iter().any(|ok| ok == h)
        });
        if !host_ok || req.token.as_deref() != Some(self.token.as_str()) {
            return Reply::error(403, "forbidden", "missing or wrong session token or host");
        }
        api::route(&mut self.session, &self.doc_path, &self.scratch, req)
    }

    /// Binds `127.0.0.1:port` (0 picks a free port), reports the URL through
    /// `ready`, and serves until the process ends.
    pub fn serve(mut self, ready: impl FnOnce(&str)) -> io::Result<()> {
        let server = Server::http(SocketAddr::from(([127, 0, 0, 1], self.port))).map_err(io::Error::other)?;
        self.port = server.server_addr().to_ip().map_or(self.port, |a| a.port());
        ready(&format!("http://127.0.0.1:{}/#{}", self.port, self.token));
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
                    Ok(_) => self.handle(&req),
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
}

fn header(raw: &tiny_http::Request, name: &'static str) -> Option<String> {
    raw.headers().iter().find(|h| h.field.equiv(name)).map(|h| h.value.as_str().to_owned())
}

impl Drop for Preview {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.scratch);
    }
}
