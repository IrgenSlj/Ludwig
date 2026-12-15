//! The agent's tools as one table over the [`Document`] port (docs/AGENT-MODEL.md "Hosts"): `rows`, `inspect`,
//! `propose` and `commit`, their schemas ([`Tool`]) and one dispatcher ([`Table::call`]). Every host serves this
//! table: MCP, a direct model loop, or the owner's agent host in process.
//!
//! Arguments are checked against the tool's input schema before the document sees them; a bad argument, like any
//! refusal, is an answer for the model ([`CallError::Refused`]). The table keeps what a model should not have to
//! copy: the connection's session, and the scope of the latest proposal, so `commit` names a proposal only.

mod schema;

pub use schema::{COMMIT, INSPECT, PROPOSE, ROWS, Tool};

use crate::port::{Document, Query, Refusal, Scope};
use serde_json::{Map, Value, json};

static TOOLS: [Tool; 4] = [ROWS, INSPECT, PROPOSE, COMMIT];

/// Why a call has no answer for the model.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CallError {
    /// No tool of that name is served: a protocol error for the host.
    UnknownTool,
    /// The document or the table said no: an answer the model reads.
    Refused(Refusal),
}

impl From<Refusal> for CallError {
    fn from(refusal: Refusal) -> Self {
        Self::Refused(refusal)
    }
}

/// The tools served on one document connection. Hold one for as long as the connection.
#[derive(Clone, Debug)]
pub struct Table {
    references: &'static str,
    commit: bool,
    session: Option<u64>,
    proposed: Option<Scope>,
}

impl Table {
    /// All four tools. `references` tells a model how to write a row's point references; `rows` returns it.
    pub fn new(references: &'static str) -> Self {
        Self { references, commit: true, session: None, proposed: None }
    }

    /// Inspect and propose only: `commit` is not served.
    pub fn read_only(self) -> Self {
        Self { commit: false, ..self }
    }

    /// The tools served, in the order a model meets them.
    pub fn tools(&self) -> &'static [Tool] {
        if self.commit { &TOOLS } else { &TOOLS[..3] }
    }

    /// Runs the tool `name` with its JSON arguments (`null` reads as none). The answer conforms to the
    /// tool's output schema.
    pub fn call(&mut self, doc: &mut dyn Document, name: &str, args: &Value) -> Result<Value, CallError> {
        let tool = self.tools().iter().find(|t| t.name == name).ok_or(CallError::UnknownTool)?;
        let none = Value::Object(Map::new());
        let args = if args.is_null() { &none } else { args };
        Ok(match tool.name {
            "rows" => self.rows(doc, args)?,
            "inspect" => self.inspect(doc, args)?,
            "propose" => self.propose(doc, args)?,
            _ => self.commit(doc, args)?,
        })
    }

    fn rows(&self, doc: &dyn Document, args: &Value) -> Result<Value, Refusal> {
        Args::of(args, &[])?;
        let rows = doc
            .rows()
            .into_iter()
            .map(|row| {
                let example: Value = serde_json::from_str(row.example)
                    .map_err(|e| refuse("bad_record", format!("row `{}`: example: {e}", row.id)))?;
                Ok(json!({"id": row.id, "name": row.name, "example": example}))
            })
            .collect::<Result<Vec<_>, Refusal>>()?;
        Ok(json!({"rows": rows, "references": self.references}))
    }

    fn inspect(&mut self, doc: &dyn Document, args: &Value) -> Result<Value, Refusal> {
        let a = Args::of(args, &["what", "offset", "id"])?;
        let query = match a.text("what")? {
            Some(what @ ("sheets" | "items")) => {
                a.absent("id", "is only for `item`")?;
                let offset = a.uint("offset")?.unwrap_or(0);
                let offset = usize::try_from(offset).map_err(|_| bad("`offset`: out of range"))?;
                if what == "sheets" { Query::Sheets { offset } } else { Query::Items { offset } }
            }
            Some("item") => {
                a.absent("offset", "is only for `sheets` and `items`")?;
                Query::Item { id: a.text("id")?.filter(|id| !id.is_empty()).ok_or_else(|| bad("`id`: required"))? }
            }
            Some(other) => return Err(bad(format!("`what`: `{other}` is not sheets, items or item"))),
            None => return Err(bad("`what`: required")),
        };
        let inspection = doc.inspect(query)?;
        let Scope { session, revision, sheet } = inspection.scope;
        self.session = Some(session);
        Ok(json!({"revision": revision, "sheet": sheet, "record": inspection.record}))
    }

    fn propose(&mut self, doc: &mut dyn Document, args: &Value) -> Result<Value, Refusal> {
        let a = Args::of(args, &["revision", "sheet", "row", "args", "checks"])?;
        let revision = a.uint("revision")?.ok_or_else(|| bad("`revision`: required"))?;
        let sheet = a.text("sheet")?.ok_or_else(|| bad("`sheet`: required"))?;
        let row = a.text("row")?.ok_or_else(|| bad("`row`: required"))?;
        let call_args = a.0.get("args").filter(|v| v.is_object()).ok_or_else(|| bad("`args`: required, an object"))?;
        let checks = match a.0.get("checks") {
            None => Vec::new(),
            Some(Value::Array(checks)) => checks.iter().enumerate().map(check).collect::<Result<_, _>>()?,
            Some(_) => return Err(bad("`checks`: an array")),
        };
        let session = self.session.ok_or_else(|| {
            refuse("not_inspected", "inspect first: a proposal names the revision and sheet you read")
        })?;
        let scope = Scope { session, revision, sheet: sheet.to_owned() };
        let request = json!({"id": row, "args": call_args, "checks": checks});
        let p = doc.propose(&scope, &request)?;
        self.proposed = Some(p.scope.clone());
        Ok(
            json!({"proposal": p.id, "ok": p.ok, "revision": p.scope.revision, "sheet": p.scope.sheet, "record": p.record}),
        )
    }

    fn commit(&mut self, doc: &mut dyn Document, args: &Value) -> Result<Value, Refusal> {
        let a = Args::of(args, &["proposal"])?;
        let id = a.text("proposal")?.filter(|id| !id.is_empty()).ok_or_else(|| bad("`proposal`: required"))?;
        let scope = self.proposed.clone().ok_or_else(|| refuse("nothing_proposed", "nothing proposed to commit"))?;
        let revision = doc.commit(&scope, id)?;
        self.proposed = None;
        Ok(json!({"proposal": id, "revision": revision}))
    }
}

/// `{"item": n, "length": x}`, the `i`th check.
fn check((i, v): (usize, &Value)) -> Result<Value, Refusal> {
    let a = Args::of(v, &["item", "length"]).map_err(|r| bad(format!("`checks[{i}]`: {}", r.message)))?;
    let item = a.0.get("item").and_then(Value::as_u64).filter(|&n| u32::try_from(n).is_ok());
    let length = a.0.get("length").and_then(Value::as_f64).filter(|x| x.is_finite());
    match (item, length) {
        (Some(item), Some(length)) => Ok(json!({"item": item, "length": length})),
        _ => Err(bad(format!("`checks[{i}]`: needs `item`, a count from 0, and `length`, a number"))),
    }
}

/// A tool's arguments: an object holding only the keys its schema names.
struct Args<'a>(&'a Map<String, Value>);

impl<'a> Args<'a> {
    fn of(v: &'a Value, keys: &[&str]) -> Result<Self, Refusal> {
        let map = v.as_object().ok_or_else(|| bad("the arguments must be an object"))?;
        match map.keys().find(|k| !keys.contains(&k.as_str())) {
            Some(k) => Err(bad(format!("unknown argument `{k}`"))),
            None => Ok(Self(map)),
        }
    }

    fn text(&self, key: &str) -> Result<Option<&'a str>, Refusal> {
        self.0.get(key).map(|v| v.as_str().ok_or_else(|| bad(format!("`{key}`: a string")))).transpose()
    }

    fn uint(&self, key: &str) -> Result<Option<u64>, Refusal> {
        self.0.get(key).map(|v| v.as_u64().ok_or_else(|| bad(format!("`{key}`: a whole number from 0")))).transpose()
    }

    fn absent(&self, key: &str, why: &str) -> Result<(), Refusal> {
        if self.0.contains_key(key) { Err(bad(format!("`{key}` {why}"))) } else { Ok(()) }
    }
}

fn bad(message: impl Into<String>) -> Refusal {
    refuse("bad_arguments", message)
}

fn refuse(code: &'static str, message: impl Into<String>) -> Refusal {
    Refusal { code, message: message.into() }
}
