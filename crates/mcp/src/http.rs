//! The HTTP transport's rules (streamable HTTP, answered with plain JSON, no event stream), with no network of its
//! own: the host gives each POST's headers and body and sends back the status, the session and the body. GET and
//! DELETE are the host's to refuse (405), and so are a foreign `Origin` and a missing token (403).
//!
//! One agent at a time: each `initialize` begins a session and ends the one before, whose client is told so (404) and
//! starts again. Requests of the stateless version need no session; their headers must say what their body says.

use crate::rpc::{self, Fault, HEADER_MISMATCH, INVALID_REQUEST, METHOD_NOT_FOUND, Message, UNSUPPORTED_VERSION};
use crate::{Approval, MISSING_CAPABILITY, Server, VERSIONS, stateless};
use ludwig_agent::port::Document;
use ludwig_agent::tools::Arguments;
use serde_json::{Value, json};

/// One POST: its headers `MCP-Protocol-Version`, `Mcp-Method`, `Mcp-Name` and `Mcp-Session-Id`, and its body.
#[derive(Clone, Copy, Debug, Default)]
pub struct Post<'a> {
    pub version: Option<&'a str>,
    pub method: Option<&'a str>,
    pub name: Option<&'a str>,
    pub session: Option<&'a str>,
    pub body: &'a str,
}

/// What to send back: `session` goes in `Mcp-Session-Id`, and says that a new agent begins. No body for a message
/// that asks nothing.
#[derive(Debug, PartialEq)]
pub struct Answer {
    pub status: u16,
    pub session: Option<String>,
    pub body: Option<String>,
}

/// The agent's side of one document over HTTP.
pub struct Http {
    arguments: &'static Arguments,
    approval: Approval,
    window: bool,
    one: bool,
    server: Server,
    session: Option<String>,
    /// Makes a session's id: visible ASCII that cannot be guessed.
    name: fn() -> String,
}

impl Http {
    pub fn new(arguments: &'static Arguments, approval: Approval, name: fn() -> String) -> Self {
        let server = Server::new(arguments, approval);
        Self { arguments, approval, window: false, one: false, server, session: None, name }
    }

    /// The person has the drawing open in a window ([`Server::beside_window`]).
    #[must_use]
    pub fn beside_window(self) -> Self {
        Self { window: true, server: self.server.beside_window(), ..self }
    }

    /// A step is drawn in one call ([`Server::in_one`]).
    #[must_use]
    pub fn in_one(self) -> Self {
        Self { one: true, server: self.server.in_one(), ..self }
    }

    pub fn post(&mut self, doc: &mut dyn Document, post: &Post<'_>) -> Answer {
        let answered = rpc::read(post.body).map_err(|fault| (400, fault)).and_then(|m| self.answer(doc, post, m));
        answered.unwrap_or_else(|(status, fault)| Answer { status, session: None, body: Some(fault.line()) })
    }

    fn answer(&mut self, doc: &mut dyn Document, post: &Post<'_>, message: Message) -> Result<Answer, (u16, Fault)> {
        let id = match &message {
            Message::Request { id, .. } => id.clone(),
            _ => Value::Null,
        };
        let fault = |status, code, message: &str| (status, Fault::new(&id, code, message));
        if let Some(asked) = post.version.filter(|v| !VERSIONS.contains(v)) {
            let data = json!({"supported": VERSIONS, "requested": asked});
            return Err((400, Fault::new(&id, UNSUPPORTED_VERSION, "Unsupported protocol version").with(data)));
        }
        if stateless(post, &message) {
            return match &message {
                Message::Request { .. } => {
                    agree(post, &message).map_err(|why| fault(400, HEADER_MISMATCH, &why))?;
                    let taken = self.server.take(doc, message).expect("a request is answered");
                    taken.map(ok).map_err(|e| (status(&e), e))
                }
                Message::Notification { .. } => Ok(ACCEPTED),
                Message::Response { .. } => Err(fault(400, INVALID_REQUEST, "this version sends no responses")),
            };
        }
        if matches!(&message, Message::Request { method, .. } if method == "initialize") {
            let server = Server::new(self.arguments, self.approval);
            let server = if self.one { server.in_one() } else { server };
            let mut server = if self.window { server.beside_window() } else { server };
            let line = server.take(doc, message).expect("a request is answered").map_err(|e| (200, e))?;
            // A question to the person would need an event stream.
            server.forms = false;
            self.server = server;
            self.session = Some((self.name)());
            return Ok(Answer { session: self.session.clone(), ..ok(line) });
        }
        match post.session {
            None => {
                let missing = "send the `Mcp-Session-Id` that `initialize` was answered with";
                return Err(fault(400, INVALID_REQUEST, missing));
            }
            session if session != self.session.as_deref() => {
                return Err(fault(404, INVALID_REQUEST, "this session has ended: initialize again"));
            }
            _ => {}
        }
        match self.server.take(doc, message) {
            None => Ok(ACCEPTED),
            Some(answer) => Ok(ok(answer.unwrap_or_else(|e| e.line()))),
        }
    }
}

const ACCEPTED: Answer = Answer { status: 202, session: None, body: None };

fn ok(line: String) -> Answer {
    Answer { status: 200, session: None, body: Some(line) }
}

/// The status of a stateless request's error. The rules name these; any other error is an answer like the rest.
fn status(fault: &Fault) -> u16 {
    match fault.code {
        METHOD_NOT_FOUND => 404,
        MISSING_CAPABILITY => 400,
        _ => 200,
    }
}

/// The version the body itself names.
fn named(message: &Message) -> Option<&str> {
    let Message::Request { params, .. } = message else { return None };
    params.get("_meta")?.get(stateless::META_VERSION)?.as_str()
}

/// Whether header or body names a version without sessions, known or not.
fn stateless(post: &Post<'_>, message: &Message) -> bool {
    [post.version, named(message)].into_iter().flatten().any(|v| !VERSIONS[1..].contains(&v))
}

/// A stateless request's headers say what its body says; otherwise which one does not.
fn agree(post: &Post<'_>, message: &Message) -> Result<(), String> {
    let Message::Request { method, params, .. } = message else { return Ok(()) };
    let same = |header: &str, sent: Option<&str>, body: Option<&str>| {
        if sent.is_some() && sent == body { Ok(()) } else { Err(format!("`{header}` does not say what the body says")) }
    };
    same("MCP-Protocol-Version", post.version, named(message))?;
    same("Mcp-Method", post.method, Some(method))?;
    if method == "tools/call" {
        let name = post.name.and_then(plain);
        same("Mcp-Name", name.as_deref(), params.get("name").and_then(Value::as_str))?;
    }
    Ok(())
}

/// A header's text: as it is, or from `=?base64?...?=`, how a client writes what a header cannot hold.
fn plain(sent: &str) -> Option<String> {
    let Some(coded) = sent.strip_prefix("=?base64?").and_then(|s| s.strip_suffix("?=")) else {
        return Some(sent.to_owned());
    };
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let (mut bytes, mut bits, mut held) = (Vec::new(), 0u32, 0);
    for c in coded.trim_end_matches('=').bytes() {
        bits = (bits << 6 | DIGITS.iter().position(|&d| d == c)? as u32) & 0xffff;
        held += 6;
        if held >= 8 {
            held -= 8;
            bytes.push((bits >> held) as u8);
        }
    }
    String::from_utf8(bytes).ok()
}
