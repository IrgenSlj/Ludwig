//! The stateless version: no `initialize`, each request names its version and the client's capabilities in
//! `_meta`, `server/discover` tells the server's versions, every result says it is complete, and lists say how long
//! they keep. A question for the person is a result too: `commit` is answered with it (`input_required`), and the
//! client calls `commit` again with the person's answer and the state it was given.

use crate::VERSIONS;
use crate::ask;
use crate::rpc::{Fault, INVALID_PARAMS, UNSUPPORTED_VERSION};
use ludwig_agent::tools::Pending;
use serde_json::{Map, Value, json};

/// The stateless version.
pub const VERSION: &str = VERSIONS[0];

pub const META_VERSION: &str = "io.modelcontextprotocol/protocolVersion";
const META_CLIENT: &str = "io.modelcontextprotocol/clientInfo";
const META_CAPABILITIES: &str = "io.modelcontextprotocol/clientCapabilities";

/// How long a list keeps, in milliseconds: the tools never change while the server runs.
const KEEP_MS: u64 = 3_600_000;

/// The key of the one input asked for.
const INPUT: &str = "commit";

/// A stateless request's client: what it calls itself, and whether it shows the person a form.
pub struct Client {
    pub name: String,
    pub forms: bool,
}

/// The client of a stateless request; none for a request of the versions that open with `initialize`, which
/// name no version in `_meta` (or one of theirs).
pub fn client(id: &Value, params: &Map<String, Value>) -> Result<Option<Client>, Fault> {
    let meta = params.get("_meta").and_then(Value::as_object);
    let Some(asked) = meta.and_then(|m| m.get(META_VERSION)) else {
        return Ok(None);
    };
    let asked =
        asked.as_str().ok_or_else(|| Fault::new(id, INVALID_PARAMS, format!("`{META_VERSION}` is a string")))?;
    if VERSIONS[1..].contains(&asked) {
        return Ok(None);
    }
    if asked != VERSION {
        let data = json!({"supported": VERSIONS, "requested": asked});
        return Err(Fault::new(id, UNSUPPORTED_VERSION, "Unsupported protocol version").with(data));
    }
    let capabilities = meta.and_then(|m| m.get(META_CAPABILITIES)).filter(|c| c.is_object());
    let capabilities = capabilities
        .ok_or_else(|| Fault::new(id, INVALID_PARAMS, format!("`_meta` must carry `{META_CAPABILITIES}`")))?;
    let name = crate::called(meta.and_then(|m| m.get(META_CLIENT)));
    Ok(Some(Client { name, forms: ask::forms(VERSION, Some(capabilities)) }))
}

/// What the server is: its versions, its one capability and how to use it.
pub fn discover(instructions: &str) -> Value {
    let server = json!({"name": "ludwig", "title": "Ludwig", "version": crate::own_version()});
    kept(json!({
        "supportedVersions": VERSIONS,
        "capabilities": {"tools": {}},
        "instructions": instructions,
        "_meta": {"io.modelcontextprotocol/serverInfo": server},
    }))
}

/// A list result: complete, and kept for the life of the server by anyone (it names no person's data).
pub fn kept(mut result: Value) -> Value {
    result["ttlMs"] = json!(KEEP_MS);
    result["cacheScope"] = json!("public");
    complete(result)
}

pub fn complete(mut result: Value) -> Value {
    result["resultType"] = json!("complete");
    result
}

/// The answer to `commit` that asks the person; `state` comes back with their answer.
pub fn ask(pending: &Pending, state: &str) -> Value {
    let question = json!({"method": "elicitation/create", "params": ask::question(pending, VERSION)});
    json!({"resultType": "input_required", "inputRequests": {INPUT: question}, "requestState": state})
}

/// The state and the person's answer a repeated `commit` carries, when it carries both.
pub fn answer(params: &Map<String, Value>) -> Option<(&str, &Value)> {
    let state = params.get("requestState").and_then(Value::as_str)?;
    Some((state, params.get("inputResponses")?.get(INPUT)?))
}
