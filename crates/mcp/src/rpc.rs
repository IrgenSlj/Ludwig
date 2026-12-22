//! JSON-RPC 2.0 as MCP's stdio transport uses it: one message a line, no batches.

use serde_json::{Map, Value, json};

pub const PARSE_ERROR: i64 = -32700;
pub const INVALID_REQUEST: i64 = -32600;
pub const METHOD_NOT_FOUND: i64 = -32601;
pub const INVALID_PARAMS: i64 = -32602;
/// A request before `initialize` (a server-defined code of the versions that open with it).
pub const NOT_INITIALIZED: i64 = -32002;
/// Over HTTP, a stateless request whose headers do not say what its body says.
pub const HEADER_MISMATCH: i64 = -32020;
/// A stateless request the client cannot be served without a capability it did not declare.
pub const MISSING_CAPABILITY: i64 = -32021;
/// A stateless request in a version not served; its data lists those that are.
pub const UNSUPPORTED_VERSION: i64 = -32022;

/// One message from the client.
#[derive(Debug, PartialEq)]
pub enum Message {
    Request {
        id: Value,
        method: String,
        params: Map<String, Value>,
    },
    /// Its params when they are an object, else none: a notification is never answered, not even with an error.
    Notification {
        method: String,
        params: Map<String, Value>,
    },
    /// The client's answer to a request of ours, by its id.
    Response {
        id: Value,
        result: Result<Value, Value>,
    },
}

/// An error for the client: the id it concerns (null when unknown), a code, a message and any data.
#[derive(Debug, PartialEq)]
pub struct Fault {
    pub id: Value,
    pub code: i64,
    pub message: String,
    pub data: Option<Value>,
}

impl Fault {
    pub fn new(id: &Value, code: i64, message: impl Into<String>) -> Self {
        Self { id: id.clone(), code, message: message.into(), data: None }
    }

    pub fn with(self, data: Value) -> Self {
        Self { data: Some(data), ..self }
    }

    pub fn line(&self) -> String {
        let mut error = json!({"code": self.code, "message": self.message});
        if let Some(data) = &self.data {
            error["data"] = data.clone();
        }
        json!({"jsonrpc": "2.0", "id": self.id, "error": error}).to_string()
    }
}

/// A request line of ours.
pub fn request(id: &Value, method: &str, params: Value) -> String {
    json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string()
}

/// A notification line of ours.
pub fn notification(method: &str, params: Value) -> String {
    json!({"jsonrpc": "2.0", "method": method, "params": params}).to_string()
}

/// A result line for request `id`.
pub fn result(id: &Value, result: Value) -> String {
    json!({"jsonrpc": "2.0", "id": id, "result": result}).to_string()
}

/// Reads one line. A request's id is a string or a number; its params, when sent, an object.
pub fn read(line: &str) -> Result<Message, Fault> {
    let none = Value::Null;
    let value: Value = serde_json::from_str(line).map_err(|_| Fault::new(&none, PARSE_ERROR, "parse error"))?;
    let msg = match value {
        Value::Object(msg) => msg,
        Value::Array(_) => return Err(Fault::new(&none, INVALID_REQUEST, "batches are not supported")),
        _ => return Err(Fault::new(&none, INVALID_REQUEST, "a message is a JSON object")),
    };
    let id = msg.get("id").filter(|id| id.is_string() || id.is_number());
    let fault = |message: &str| Fault::new(id.unwrap_or(&none), INVALID_REQUEST, message);
    if msg.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        return Err(fault("`jsonrpc` must be \"2.0\""));
    }
    match (msg.get("method"), msg.get("id")) {
        (Some(Value::String(method)), None) => {
            let params = msg.get("params").and_then(Value::as_object).cloned().unwrap_or_default();
            Ok(Message::Notification { method: method.clone(), params })
        }
        (Some(Value::String(method)), Some(_)) => {
            let id = id.ok_or_else(|| fault("a request's `id` is a string or a number"))?.clone();
            let params = match msg.get("params") {
                None => Map::new(),
                Some(Value::Object(params)) => params.clone(),
                Some(_) => return Err(Fault::new(&id, INVALID_PARAMS, "`params` must be an object")),
            };
            Ok(Message::Request { id, method: method.clone(), params })
        }
        (Some(_), _) => Err(fault("`method` must be a string")),
        (None, Some(_)) => {
            let id = id.ok_or_else(|| fault("a response's `id` is a string or a number"))?.clone();
            match (msg.get("result"), msg.get("error")) {
                (Some(result), None) => Ok(Message::Response { id, result: Ok(result.clone()) }),
                (None, Some(error)) => Ok(Message::Response { id, result: Err(error.clone()) }),
                _ => Err(fault("a response has a `result` or an `error`")),
            }
        }
        (None, None) => Err(fault("neither a request, a notification nor a response")),
    }
}
