//! The agent's tools over the Model Context Protocol (docs/AGENT-MODEL.md "Hosts"), with no I/O of its own. A host
//! reads a line from the client and gives it to [`Server::handle`] with the document, then writes the line
//! returned, if any; [`serve`] does that over any reader and writer, its standard input and output on stdio, and
//! [`http`] has the rules for a host that takes each message as an HTTP POST. The
//! tools are `ludwig_agent::tools`: this crate frames them for the protocol and never describes one again.
//!
//! Both kinds of version are served, on one connection if the client likes ([`VERSIONS`]). The stateless one needs
//! no handshake: a request that names it in `_meta` is answered at once (`server/discover`, `tools/list`,
//! `tools/call`). The others open with `initialize`, answered in the client's version when it is one of theirs and
//! in the latest of them otherwise, then `ping`, `tools/list` and `tools/call`. Notifications are never answered. A
//! refusal is a tool result with `isError`, for the model to read; a malformed message, an unknown method or an
//! unknown tool is a JSON-RPC error.
//!
//! With [`Approval::Ask`] a `commit` asks the person first. After `initialize` it is answered later: the line
//! returned asks them (`elicitation/create`), and the client's response to it is the line that answers the call.
//! Stateless, the call is answered with the question, and the client calls again with the person's answer.

#![forbid(unsafe_code)]

mod ask;
pub mod http;
mod rpc;
mod stateless;
mod stdio;

pub use stdio::serve;

pub use rpc::{
    HEADER_MISMATCH, INVALID_PARAMS, INVALID_REQUEST, METHOD_NOT_FOUND, MISSING_CAPABILITY, NOT_INITIALIZED,
    PARSE_ERROR, UNSUPPORTED_VERSION,
};

use ask::Asking;
use ludwig_agent::port::{Document, Refusal};
use ludwig_agent::tools::{Arguments, CallError, Pending, Table, Tool};
use rpc::{Fault, Message};
use serde_json::{Map, Value, json};
use stateless::Client;

/// The protocol versions served, latest first: the stateless one, then those that open with `initialize`.
pub const VERSIONS: [&str; 4] = ["2026-07-28", "2025-11-25", "2025-06-18", "2025-03-26"];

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
    /// The person says yes in Ludwig's own window, where the proposal shows on the drawing: the document waits for them.
    Window,
    /// No commit is served: inspect and propose only.
    Propose,
}

/// One client's connection to one document.
pub struct Server {
    table: Table,
    approval: Approval,
    /// The person has the drawing open in a window.
    window: bool,
    version: Option<&'static str>,
    /// The client shows the person a form (`elicitation`, form mode).
    forms: bool,
    asking: Option<Asking>,
    /// The question last given to a stateless client.
    issued: Option<Issued>,
    asked: u64,
}

/// What a request is answered with.
enum Reply {
    Answer(Value),
    /// A line of ours that comes first: the call is answered when the person has.
    Ask(String),
}

/// What a tool call came to.
enum Called {
    Answer(Value),
    /// A commit that waits on the person's yes.
    Approve(Pending),
}

/// A stateless question: the state its answer comes back with, and the proposal it is about.
struct Issued {
    state: String,
    proposal: String,
}

impl Server {
    /// `arguments` is how a model writes the rows' arguments (see `Table::new`).
    pub fn new(arguments: &'static Arguments, approval: Approval) -> Self {
        let table = Table::new(arguments);
        let table = match approval {
            Approval::Checked | Approval::Window => table,
            Approval::Ask => table.asking(),
            Approval::Propose => table.read_only(),
        };
        let (version, forms, asking, issued) = (None, false, None, None);
        let server = Self { table, approval, window: false, version, forms, asking, issued, asked: 0 };
        if approval == Approval::Window { server.beside_window() } else { server }
    }

    /// The person has the drawing open in a window: an agent may set its views, and is told what waits for them there even
    /// where a commit is taken at once.
    #[must_use]
    pub fn beside_window(self) -> Self {
        Self { table: self.table.beside_window(), window: true, ..self }
    }

    /// The version agreed at `initialize`, if the client sent it.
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
            Ok(message) => self.take(doc, message).map(|answer| answer.unwrap_or_else(|fault| fault.line())),
        }
    }

    /// Answers one message read: the line to send back, or the error.
    fn take(&mut self, doc: &mut dyn Document, message: Message) -> Option<Result<String, Fault>> {
        match message {
            Message::Notification { method, params } => self.notified(&method, &params).map(Ok),
            Message::Response { id, result } => self.resume(doc, &id, result).map(Ok),
            Message::Request { id, method, params } => {
                Some(self.request(doc, &id, &method, &params).map(|reply| match reply {
                    Reply::Answer(result) => rpc::result(&id, result),
                    Reply::Ask(line) => line,
                }))
            }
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
        if method != "initialize"
            && let Some(client) = stateless::client(id, params)?
        {
            return self.stateless(doc, id, method, params, &client).map(Reply::Answer);
        }
        let answer = match (method, self.version) {
            ("ping", _) => Ok(json!({})),
            ("initialize", None) => self.initialize(id, params),
            ("initialize", Some(_)) => Err(Fault::new(id, INVALID_REQUEST, "already initialized")),
            (_, None) => Err(Fault::new(id, NOT_INITIALIZED, "initialize first")),
            ("tools/list", Some(version)) => Ok(self.list(version)),
            ("tools/call", Some(version)) => return self.ask_now(doc, id, params, version),
            _ => Err(Fault::new(id, METHOD_NOT_FOUND, format!("method not found: {method}"))),
        };
        answer.map(Reply::Answer)
    }

    fn initialize(&mut self, id: &Value, params: &Map<String, Value>) -> Result<Value, Fault> {
        let asked = params
            .get("protocolVersion")
            .and_then(Value::as_str)
            .ok_or_else(|| Fault::new(id, INVALID_PARAMS, "`protocolVersion` must be a string"))?;
        let version = VERSIONS[1..].iter().copied().find(|v| *v == asked).unwrap_or(VERSIONS[1]);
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
            "instructions": instructions(self.approval, self.window),
        }))
    }

    /// A request of the stateless version, answered whether or not the client sent `initialize`.
    fn stateless(
        &mut self,
        doc: &mut dyn Document,
        id: &Value,
        method: &str,
        params: &Map<String, Value>,
        client: &Client,
    ) -> Result<Value, Fault> {
        match method {
            "server/discover" => Ok(stateless::discover(instructions(self.approval, self.window))),
            "tools/list" => Ok(stateless::kept(self.list(stateless::VERSION))),
            "tools/call" => match self.call(doc, id, params, stateless::VERSION)? {
                Called::Answer(answer) => Ok(stateless::complete(answer)),
                Called::Approve(pending) => self.ask_back(doc, id, params, client, pending),
            },
            _ => Err(Fault::new(id, METHOD_NOT_FOUND, format!("method not found: {method}"))),
        }
    }

    /// A commit after `initialize`: the person is asked while the call waits.
    fn ask_now(
        &mut self,
        doc: &mut dyn Document,
        id: &Value,
        params: &Map<String, Value>,
        version: &'static str,
    ) -> Result<Reply, Fault> {
        Ok(match self.call(doc, id, params, version)? {
            Called::Answer(answer) => Reply::Answer(answer),
            Called::Approve(pending) if !self.forms && pending.deletes => Reply::Answer(refused(&ask::refuse(
                "cannot_ask",
                "a deletion waits for the person's yes, and this client shows them no forms (elicitation): \
                 ask them to delete it in Ludwig",
            ))),
            Called::Approve(_) if !self.forms => Reply::Answer(refused(&ask::refuse(
                "cannot_ask",
                "this client shows the person no forms (elicitation), so Ludwig cannot ask for their yes; \
                 run Ludwig with --approve checked to let the client's own prompt approve commits",
            ))),
            Called::Approve(pending) => {
                self.asked += 1;
                let ask = json!(format!("ludwig-ask-{}", self.asked));
                let line = ask::request(&ask, &pending, version);
                self.asking = Some(Asking { call: id.clone(), ask, proposal: pending.id });
                Reply::Ask(line)
            }
        })
    }

    /// A stateless commit: the person's answer to the last question given about this proposal commits or refuses
    /// it once; with no such answer the call is answered with a new question.
    fn ask_back(
        &mut self,
        doc: &mut dyn Document,
        id: &Value,
        params: &Map<String, Value>,
        client: &Client,
        pending: Pending,
    ) -> Result<Value, Fault> {
        if !client.forms {
            let message = "commit asks the person in a form (elicitation, form mode), which this client did not \
                           declare; or run Ludwig with --approve checked";
            let data = json!({"requiredCapabilities": {"elicitation": {"form": {}}}});
            return Err(Fault::new(id, MISSING_CAPABILITY, message).with(data));
        }
        if let Some((state, response)) = stateless::answer(params)
            && self.issued.take_if(|i| i.state == state && i.proposal == pending.id).is_some()
        {
            let answer = ask::answer(Ok(response.clone())).and_then(|()| self.table.approved(doc, &pending.id));
            return Ok(stateless::complete(match answer {
                Ok(answer) => answered(answer, stateless::VERSION),
                Err(refusal) => refused(&refusal),
            }));
        }
        self.asked += 1;
        let state = format!("ludwig-ask-{}", self.asked);
        let question = stateless::ask(&pending, &state);
        self.issued = Some(Issued { state, proposal: pending.id });
        Ok(question)
    }

    fn call(
        &mut self,
        doc: &mut dyn Document,
        id: &Value,
        params: &Map<String, Value>,
        version: &'static str,
    ) -> Result<Called, Fault> {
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
            return Ok(Called::Answer(refused(&ask::refuse("approval_pending", pending))));
        }
        Ok(match self.table.call(doc, name, args) {
            Ok(answer) => Called::Answer(answered(answer, version)),
            Err(CallError::Refused(refusal)) => Called::Answer(refused(&refusal)),
            Err(CallError::UnknownTool) => return Err(Fault::new(id, INVALID_PARAMS, format!("Unknown tool: {name}"))),
            Err(CallError::Approve(pending)) => Called::Approve(pending),
        })
    }

    fn list(&self, version: &str) -> Value {
        json!({"tools": self.table.tools().iter().map(|t| listed(t, self.table.input(t), version)).collect::<Vec<_>>()})
    }
}

/// Titles, output schemas and structured results came after the oldest version answered.
fn modern(version: &str) -> bool {
    version != "2025-03-26"
}

fn schema(text: &str) -> Value {
    serde_json::from_str(text).expect("a tool's schema is JSON (tested in ludwig-agent)")
}

fn listed(tool: &Tool, input: Value, version: &str) -> Value {
    let mut hints = json!({"title": tool.title, "readOnlyHint": tool.read_only, "openWorldHint": false});
    if !tool.read_only {
        hints["destructiveHint"] = json!(true);
        hints["idempotentHint"] = json!(tool.idempotent);
    }
    let mut listed = json!({
        "name": tool.name,
        "description": tool.description,
        "inputSchema": input,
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

fn instructions(approval: Approval, window: bool) -> &'static str {
    match approval {
        Approval::Checked if window => {
            "Ludwig draws on the sheet the person has open, beside their hand. Call rows first: what each row does, and with ids \
             or everyday words, how to call it. inspect reads the drawing and gives the revision and sheet to measure and \
             propose on. measure reads a row such as area and keeps nothing. propose runs a row dry, with a check on \
             each length you intend; commit draws the proposal you name at once, only when all its checks passed, and the \
             person can undo it. They watch you work: commit each part as soon as you have worked it out, one thing at a \
             time. What deletes, or changes a sheet they do not have open, waits for their yes in Ludwig's window, unless their key there says otherwise. views \
             sets what that window shows: keep what you work on in sight. When a call is refused, read its code: after \
             not_answered, commit the same proposal again to go on waiting; after declined, do what the person's words \
             ask; after stale or sheet_changed, they drew on: inspect again."
        }
        Approval::Checked => {
            "Ludwig draws on the book's active sheet. Call rows first: what each row does, and with ids or everyday words, how to call \
             it. inspect reads the drawing and gives the revision and sheet to measure and propose on. measure \
             reads a row such as area and keeps nothing. propose runs a row dry, with a check on each length you \
             intend; commit applies the proposal you name, and only when all \
             its checks passed. When a call is refused, read its code: after stale or sheet_changed, inspect again."
        }
        Approval::Ask => {
            "Ludwig draws on the book's active sheet. Call rows first: what each row does, and with ids or everyday words, how to call \
             it. inspect reads the drawing and gives the revision and sheet to measure and propose on. measure \
             reads a row such as area and keeps nothing. propose runs a row dry, with a check on each length you \
             intend; commit shows the person the proposal you name and applies \
             it only on their yes. When a call is refused, read its code: after declined, ask the person what to \
             change; after stale or sheet_changed, inspect again."
        }
        Approval::Window => {
            "Ludwig draws on the sheet the person has open, beside their hand. Call rows first: what each row does, and with ids \
             or everyday words, how to call it. inspect reads the drawing and gives the revision and sheet to measure and \
             propose on. measure reads a row such as area and keeps nothing. propose runs a row dry, with a check on \
             each length you intend, and shows the person the result over their drawing; commit waits for their yes in \
             Ludwig's window, unless their key there says otherwise. views sets what that window shows: keep what you work on in sight. When a call is \
             refused, read its code: after not_answered, commit the same proposal again to go on waiting; after \
             declined, do what the person's words ask; after stale or sheet_changed, they drew on: inspect again."
        }
        Approval::Propose => {
            "Ludwig shows what a drawing call would do on the book's active sheet; this connection commits nothing. \
             Call rows first: what each row does, and with ids or everyday words, how to call it. inspect reads the drawing and gives \
             the revision and sheet to measure and propose on. measure reads a row such as area and keeps nothing. \
             propose runs a row dry, with a check on each length you intend."
        }
    }
}

fn too_long() -> String {
    Fault::new(&Value::Null, INVALID_REQUEST, "the message is too long").line()
}
