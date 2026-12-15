//! The agent's tools over the Model Context Protocol (docs/AGENT-MODEL.md "Hosts"), with no I/O of its own. A host
//! reads a line from the client and gives it to [`Server::handle`] with the document, then writes the line
//! returned, if any; [`serve`] does that over any reader and writer, its standard input and output on stdio. The
//! tools are `ludwig_agent::tools`: this crate frames them for the protocol and never describes one again.
//!
//! It answers `initialize` in the client's version when it knows it ([`VERSIONS`]) and in the latest otherwise,
//! then `ping`, `tools/list` and `tools/call`. Notifications are never answered. A refusal is a tool result with
//! `isError`, for the model to read; a malformed message, an unknown method or an unknown tool is a JSON-RPC error.

#![forbid(unsafe_code)]

mod rpc;
mod stdio;

pub use stdio::serve;

pub use rpc::{INVALID_PARAMS, INVALID_REQUEST, METHOD_NOT_FOUND, NOT_INITIALIZED, PARSE_ERROR};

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
    /// No commit is served: inspect and propose only.
    Never,
}

/// One client's connection to one document.
pub struct Server {
    table: Table,
    approval: Approval,
    version: Option<&'static str>,
}

impl Server {
    /// `references` is how a model writes a point reference (see `Table::new`).
    pub fn new(references: &'static str, approval: Approval) -> Self {
        let table = Table::new(references);
        let table = if approval == Approval::Never { table.read_only() } else { table };
        Self { table, approval, version: None }
    }

    /// The version agreed at `initialize`.
    pub fn version(&self) -> Option<&'static str> {
        self.version
    }

    /// Answers one line from the client: the line to send back, or none for a notification, a response or a
    /// blank line.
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
            Ok(Message::Notification { .. } | Message::Response { .. }) => None,
            Ok(Message::Request { id, method, params }) => Some(match self.request(doc, &id, &method, &params) {
                Ok(result) => rpc::result(&id, result),
                Err(fault) => fault.line(),
            }),
        }
    }

    fn request(
        &mut self,
        doc: &mut dyn Document,
        id: &Value,
        method: &str,
        params: &Map<String, Value>,
    ) -> Result<Value, Fault> {
        match (method, self.version) {
            ("ping", _) => Ok(json!({})),
            ("initialize", None) => self.initialize(id, params),
            ("initialize", Some(_)) => Err(Fault::new(id, INVALID_REQUEST, "already initialized")),
            (_, None) => Err(Fault::new(id, NOT_INITIALIZED, "initialize first")),
            ("tools/list", Some(version)) => {
                Ok(json!({"tools": self.table.tools().iter().map(|t| listed(t, version)).collect::<Vec<_>>()}))
            }
            ("tools/call", Some(version)) => self.call(doc, id, params, version),
            _ => Err(Fault::new(id, METHOD_NOT_FOUND, format!("method not found: {method}"))),
        }
    }

    fn initialize(&mut self, id: &Value, params: &Map<String, Value>) -> Result<Value, Fault> {
        let asked = params
            .get("protocolVersion")
            .and_then(Value::as_str)
            .ok_or_else(|| Fault::new(id, INVALID_PARAMS, "`protocolVersion` must be a string"))?;
        let version = VERSIONS.into_iter().find(|v| *v == asked).unwrap_or(VERSIONS[0]);
        self.version = Some(version);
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
        version: &str,
    ) -> Result<Value, Fault> {
        let name = params
            .get("name")
            .and_then(Value::as_str)
            .ok_or_else(|| Fault::new(id, INVALID_PARAMS, "`name` must be a string"))?;
        let args = match params.get("arguments") {
            None => &Value::Null,
            Some(args @ Value::Object(_)) => args,
            Some(_) => return Err(Fault::new(id, INVALID_PARAMS, "`arguments` must be an object")),
        };
        match self.table.call(doc, name, args) {
            Ok(answer) => Ok(answered(answer, version)),
            Err(CallError::Refused(refusal)) => Ok(refused(&refusal)),
            Err(CallError::UnknownTool) => Err(Fault::new(id, INVALID_PARAMS, format!("Unknown tool: {name}"))),
        }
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
