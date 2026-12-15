//! The agent's tools over the Model Context Protocol (docs/AGENT-MODEL.md "Hosts"), with no I/O of its own. A host
//! reads a line from the client and gives it to [`Server::handle`] with the document, then writes the line
//! returned, if any; [`serve`] does that over any reader and writer, its standard input and output on stdio. The
//! tools are `ludwig_agent::tools`: this crate frames them for the protocol and never describes one again.
//!
//! It answers `initialize` in the client's version when it knows it ([`VERSIONS`]) and in the latest otherwise,
//! then `ping`, `tools/list` and `tools/call`. Notifications are never answered. A refusal is a tool result with
//! `isError`, for the model to read; a malformed message, an unknown method or an unknown tool is a JSON-RPC error.
//!
//! With [`Approval::Ask`] a `commit` is answered later: the line returned asks the person (`elicitation/create`),
//! and the client's response to it is the line that answers the call.

#![forbid(unsafe_code)]

mod ask;
mod rpc;
mod stdio;

pub use stdio::serve;

pub use rpc::{INVALID_PARAMS, INVALID_REQUEST, METHOD_NOT_FOUND, NOT_INITIALIZED, PARSE_ERROR};

use ask::Asking;
use ludwig_agent::port::{Document, Refusal};
use ludwig_agent::tools::{CallError, Table, Tool};
use rpc::{Fault, Message};
use serde_json::{Map, Value, json};

/// The protocol versions answered, latest first.
pub const VERSIONS: [&str; 3] = ["2025-11-25", "2025-06-18", "2025-03-26"];

/// The longest line read, in bytes. A host stops reading a line there.
pub const MAX_LINE: usize = 4 << 20;

/// Who says yes to a commit.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Approval {
    /// A proposal commits when all its checks passed; the person's yes is the client's own prompt.
    Checked,
    /// The person says yes to each commit in a form the client shows them; a client that declared no forms is
    /// refused the commit.
    Ask,
    /// No commit is served: inspect and propose only.
    Never,
}

/// One client's connection to one document.
pub struct Server {
    table: Table,
    approval: Approval,
    version: Option<&'static str>,
    /// The client shows the person a form (`elicitation`, form mode).
    forms: bool,
    asking: Option<Asking>,
    asked: u64,
}

/// What a request is answered with.
enum Reply {
    Answer(Value),
    /// A line of ours that comes first: the call is answered when the person has.
    Ask(String),
}

impl Server {
    /// `references` is how a model writes a point reference (see `Table::new`).
    pub fn new(references: &'static str, approval: Approval) -> Self {
        let table = Table::new(references);
        let table = match approval {
            Approval::Checked => table,
            Approval::Ask => table.asking(),
            Approval::Never => table.read_only(),
        };
        Self { table, approval, version: None, forms: false, asking: None, asked: 0 }
    }

    /// The version agreed at `initialize`.
    pub fn version(&self) -> Option<&'static str> {
        self.version
    }

    /// Answers one line from the client: the line to send back, or none for a blank line, a notification, or a
    /// response that answers nothing waiting.
    pub fn handle(&mut self, doc: &mut dyn Document, line: &str) -> Option<String> {
        let line = line.trim_end_matches(['\n', '\r']);
        if line.trim().is_empty() {
            return None;
        }
        if line.len() > MAX_LINE {
            return Some(too_long());
        }
        match rpc::read(line) {
            Err(fault) => Some(fault.line()),
            Ok(Message::Notification { method, params }) => self.notified(&method, &params),
            Ok(Message::Response { id, result }) => self.resume(doc, &id, result),
            Ok(Message::Request { id, method, params }) => Some(match self.request(doc, &id, &method, &params) {
                Ok(Reply::Answer(result)) => rpc::result(&id, result),
                Ok(Reply::Ask(line)) => line,
                Err(fault) => fault.line(),
            }),
        }
    }

    /// A cancelled call that waits on the person withdraws the question from them.
    fn notified(&mut self, method: &str, params: &Map<String, Value>) -> Option<String> {
        if method != "notifications/cancelled" {
            return None;
        }
        let asking = self.asking.take_if(|a| params.get("requestId") == Some(&a.call))?;
        Some(rpc::notification("notifications/cancelled", json!({"requestId": asking.ask, "reason": "call cancelled"})))
    }

    /// The person's answer completes the call that waits on it.
    fn resume(&mut self, doc: &mut dyn Document, id: &Value, result: Result<Value, Value>) -> Option<String> {
        let asking = self.asking.take_if(|a| a.ask == *id)?;
        let version = self.version?;
        let answer = match ask::answer(result).and_then(|()| self.table.approved(doc, &asking.proposal)) {
            Ok(answer) => answered(answer, version),
            Err(refusal) => refused(&refusal),
        };
        Some(rpc::result(&asking.call, answer))
    }

    fn request(
        &mut self,
        doc: &mut dyn Document,
        id: &Value,
        method: &str,
        params: &Map<String, Value>,
    ) -> Result<Reply, Fault> {
        let answer = match (method, self.version) {
            ("ping", _) => Ok(json!({})),
            ("initialize", None) => self.initialize(id, params),
            ("initialize", Some(_)) => Err(Fault::new(id, INVALID_REQUEST, "already initialized")),
            (_, None) => Err(Fault::new(id, NOT_INITIALIZED, "initialize first")),
            ("tools/list", Some(version)) => {
                Ok(json!({"tools": self.table.tools().iter().map(|t| listed(t, version)).collect::<Vec<_>>()}))
            }
            ("tools/call", Some(version)) => return self.call(doc, id, params, version),
            _ => Err(Fault::new(id, METHOD_NOT_FOUND, format!("method not found: {method}"))),
        };
        answer.map(Reply::Answer)
    }

    fn initialize(&mut self, id: &Value, params: &Map<String, Value>) -> Result<Value, Fault> {
        let asked = params
            .get("protocolVersion")
            .and_then(Value::as_str)
            .ok_or_else(|| Fault::new(id, INVALID_PARAMS, "`protocolVersion` must be a string"))?;
        let version = VERSIONS.into_iter().find(|v| *v == asked).unwrap_or(VERSIONS[0]);
        self.version = Some(version);
        self.forms = ask::forms(version, params.get("capabilities"));
        let mut server = json!({"name": "ludwig", "version": env!("CARGO_PKG_VERSION")});
        if modern(version) {
            server["title"] = json!("Ludwig");
        }
        Ok(json!({
            "protocolVersion": version,
            "capabilities": {"tools": {"listChanged": false}},
            "serverInfo": server,
            "instructions": instructions(self.approval),
        }))
    }

    fn call(
        &mut self,
        doc: &mut dyn Document,
        id: &Value,
        params: &Map<String, Value>,
        version: &'static str,
    ) -> Result<Reply, Fault> {
        let name = params
            .get("name")
            .and_then(Value::as_str)
            .ok_or_else(|| Fault::new(id, INVALID_PARAMS, "`name` must be a string"))?;
        let args = match params.get("arguments") {
            None => &Value::Null,
            Some(args @ Value::Object(_)) => args,
            Some(_) => return Err(Fault::new(id, INVALID_PARAMS, "`arguments` must be an object")),
        };
        if self.asking.is_some() && matches!(name, "propose" | "commit") {
            let pending = "the person is still answering about the last proposal: wait for that call's answer";
            return Ok(Reply::Answer(refused(&ask::refuse("approval_pending", pending))));
        }
        let answer = match self.table.call(doc, name, args) {
            Ok(answer) => answered(answer, version),
            Err(CallError::Refused(refusal)) => refused(&refusal),
            Err(CallError::UnknownTool) => return Err(Fault::new(id, INVALID_PARAMS, format!("Unknown tool: {name}"))),
            Err(CallError::Approve(_)) if !self.forms => refused(&ask::refuse(
                "cannot_ask",
                "this client shows the person no forms (elicitation), so Ludwig cannot ask for their yes; \
                 run Ludwig with --approve checked to let the client's own prompt approve commits",
            )),
            Err(CallError::Approve(pending)) => {
                self.asked += 1;
                let ask = json!(format!("ludwig-ask-{}", self.asked));
                let line = ask::request(&ask, &pending, version);
                self.asking = Some(Asking { call: id.clone(), ask, proposal: pending.id });
                return Ok(Reply::Ask(line));
            }
        };
        Ok(Reply::Answer(answer))
    }
}

/// Titles, output schemas and structured results came after the oldest version answered.
fn modern(version: &str) -> bool {
    version != "2025-03-26"
}

fn schema(text: &str) -> Value {
    serde_json::from_str(text).expect("a tool's schema is JSON (tested in ludwig-agent)")
}

fn listed(tool: &Tool, version: &str) -> Value {
    let mut hints = json!({"title": tool.title, "readOnlyHint": tool.read_only, "openWorldHint": false});
    if !tool.read_only {
        hints["destructiveHint"] = json!(true);
        hints["idempotentHint"] = json!(tool.idempotent);
    }
    let mut listed = json!({
        "name": tool.name,
        "description": tool.description,
        "inputSchema": schema(tool.input),
        "annotations": hints,
    });
    if modern(version) {
        listed["title"] = json!(tool.title);
        listed["outputSchema"] = schema(tool.output);
    }
    listed
}

fn answered(answer: Value, version: &str) -> Value {
    let text = json!([{"type": "text", "text": answer.to_string()}]);
    if modern(version) {
        json!({"content": text, "structuredContent": answer, "isError": false})
    } else {
        json!({"content": text, "isError": false})
    }
}

fn refused(refusal: &Refusal) -> Value {
    let text = json!({"code": refusal.code, "message": refusal.message}).to_string();
    json!({"content": [{"type": "text", "text": text}], "isError": true})
}

fn instructions(approval: Approval) -> &'static str {
    match approval {
        Approval::Checked => {
            "Ludwig draws on the book's active sheet. Call rows first: the rows you can call and how to write a \
             point. inspect reads the drawing and gives the revision and sheet to propose on. propose runs a row \
             dry, with a check on each length you intend; commit applies the proposal you name, and only when all \
             its checks passed. When a call is refused, read its code: after stale or sheet_changed, inspect again."
        }
        Approval::Ask => {
            "Ludwig draws on the book's active sheet. Call rows first: the rows you can call and how to write a \
             point. inspect reads the drawing and gives the revision and sheet to propose on. propose runs a row \
             dry, with a check on each length you intend; commit shows the person the proposal you name and applies \
             it only on their yes. When a call is refused, read its code: after declined, ask the person what to \
             change; after stale or sheet_changed, inspect again."
        }
        Approval::Never => {
            "Ludwig shows what a drawing call would do on the book's active sheet; this connection commits nothing. \
             Call rows first: the rows you can call and how to write a point. inspect reads the drawing and gives \
             the revision and sheet to propose on. propose runs a row dry, with a check on each length you intend."
        }
    }
}

fn too_long() -> String {
    Fault::new(&Value::Null, INVALID_REQUEST, "the message is too long").line()
}
