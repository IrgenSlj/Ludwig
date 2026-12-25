//! `--approve ask`: the person says yes to each commit through the client, which shows them a form
//! (`elicitation/create`, form mode). In the versions that open with `initialize` the server asks while the
//! client's `tools/call` waits, and answers that call when the person has answered; in the stateless version the
//! call is answered with the question, and the client calls again with the person's answer (`stateless`).

use crate::rpc;
use ludwig_agent::port::Refusal;
use ludwig_agent::tools::Pending;
use serde_json::{Value, json};

/// The client's `tools/call` waiting on the person's answer.
pub struct Asking {
    /// The call's id, answered once the person has answered.
    pub call: Value,
    /// Our `elicitation/create` request's id.
    pub ask: Value,
    pub proposal: String,
}

/// Whether the client declared that it shows the person a form: 2025-06-18 has one kind of elicitation, and later
/// versions read an empty declaration as forms only. 2025-03-26 has none.
pub fn forms(version: &str, capabilities: Option<&Value>) -> bool {
    let Some(elicitation) = capabilities.and_then(|c| c.get("elicitation")).and_then(Value::as_object) else {
        return false;
    };
    match version {
        "2025-03-26" => false,
        "2025-06-18" => true,
        _ => elicitation.is_empty() || elicitation.contains_key("form"),
    }
}

/// The question: the proposal's summary and one yes-or-no field. 2025-06-18 names no mode.
pub fn question(pending: &Pending, version: &str) -> Value {
    let commit = json!({"type": "boolean", "title": "Commit", "description": "Apply this proposal to the book"});
    let mut params = json!({
        "message": format!("Commit this drawing proposal? {}", pending.summary),
        "requestedSchema": {"type": "object", "properties": {"commit": commit}, "required": ["commit"]},
    });
    if version != "2025-06-18" {
        params["mode"] = json!("form");
    }
    params
}

/// The question as a request of ours.
pub fn request(id: &Value, pending: &Pending, version: &str) -> String {
    rpc::request(id, "elicitation/create", question(pending, version))
}

/// Yes when the person accepted with `commit` ticked; otherwise the refusal the model reads.
pub fn answer(result: Result<Value, Value>) -> Result<(), Refusal> {
    let result = result.map_err(|error| {
        let why = error.get("message").and_then(Value::as_str).unwrap_or("no reason given");
        refuse("cannot_ask", format!("the client could not ask the person: {why}"))
    })?;
    match result.get("action").and_then(Value::as_str) {
        Some("accept") if result.pointer("/content/commit") == Some(&Value::Bool(true)) => Ok(()),
        Some("accept" | "decline") => Err(refuse("declined", "the person declined this proposal: ask what to change")),
        _ => Err(refuse("not_answered", "the person closed the question without answering; nothing is committed")),
    }
}

pub fn refuse(code: &'static str, message: impl Into<String>) -> Refusal {
    Refusal { code, message: message.into(), step: None }
}
