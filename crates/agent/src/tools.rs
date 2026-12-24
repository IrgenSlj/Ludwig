//! The agent's tools as one table over the [`Document`] port (docs/AGENT-MODEL.md "Hosts"): `rows`, `inspect`,
//! `measure`, `propose` and `commit`, their schemas ([`Tool`]) and one dispatcher ([`Table::call`]). Every host serves this
//! table: MCP, a direct model loop, or the owner's agent host in process.
//!
//! Arguments are checked against the tool's input schema before the document sees them, a row's call against the
//! fields that row reads ([`Arguments`]); a bad argument, like any refusal, is an answer for the model
//! ([`CallError::Refused`]). The table keeps what a model should not have to
//! copy: the connection's session, and the scope of the latest proposal, so `commit` names a proposal only.
//!
//! A table that asks first ([`Table::asking`]) answers a `commit` with [`CallError::Approve`]: the host shows the
//! person the proposal's summary and calls [`Table::approved`] on their yes.

mod schema;

pub use ludwig_sketchbook::tool::catalogue::Arguments;
pub use schema::{COMMIT, INSPECT, MEASURE, PROPOSE, ROWS, Tool};

use crate::check;
use crate::port::{Document, Query, Refusal, Scope};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

static TOOLS: [Tool; 5] = [ROWS, INSPECT, MEASURE, PROPOSE, COMMIT];

/// What a direct host tells its model before the task, for a table that asks the person ([`Table::asking`]).
pub const GUIDE: &str = "You draw in Ludwig, a precise 2D drawing program, on the book's active sheet. Lengths and \
coordinates are millimetres, x to the right and y up; angles are degrees counter-clockwise. Work with the tools:\n\
1. rows lists the rows you can draw with, an example of each, and how to write a point.\n\
2. inspect with what=items gives the items already drawn, and the revision and sheet the next call needs. Its \
record.since names what the person drew, changed or removed since you last read: keep their work.\n\
3. propose runs one row dry. Add a check for each length the task states. A passed check is the measurement: do \
not measure that length again.\n\
4. commit with the proposal's id asks the person, and only their yes saves it.\n\
A saved commit changes the revision, so inspect again before the next proposal. When a call is refused, read its \
code and message and correct that call; after stale or file_changed, inspect again; after declined, stop. Say \
something is drawn only when commit returned a revision. When the task is done, answer in one short sentence.";

/// Why a call has no answer for the model yet.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CallError {
    /// No tool of that name is served: a protocol error for the host.
    UnknownTool,
    /// The document or the table said no: an answer the model reads.
    Refused(Refusal),
    /// The person says yes to this proposal first: ask them, then call [`Table::approved`] on a yes, or answer the
    /// model with a refusal.
    Approve(Pending),
}

/// The latest proposal on a connection, as the person approving it reads it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Pending {
    /// What `commit` names.
    pub id: String,
    /// What it makes, changes and removes, and its checks, in one line.
    pub summary: String,
    ok: bool,
    scope: Scope,
}

impl From<Refusal> for CallError {
    fn from(refusal: Refusal) -> Self {
        Self::Refused(refusal)
    }
}

/// The tools served on one document connection. Hold one for as long as the connection.
#[derive(Clone, Debug)]
pub struct Table {
    arguments: &'static Arguments,
    /// `arguments.parts`, read once.
    parts: Value,
    commit: bool,
    ask: bool,
    session: Option<u64>,
    proposed: Option<Pending>,
}

impl Table {
    /// All five tools, over the rows `arguments` describes: how a model writes their arguments.
    ///
    /// # Panics
    /// When `arguments.parts` is not a JSON object: a fault of the catalogue, which its tests catch.
    pub fn new(arguments: &'static Arguments) -> Self {
        let parts =
            serde_json::from_str(arguments.parts).ok().filter(Value::is_object).expect("the parts are an object");
        Self { arguments, parts, commit: true, ask: false, session: None, proposed: None }
    }

    /// Inspect and propose only: `commit` is not served.
    pub fn read_only(self) -> Self {
        Self { commit: false, ..self }
    }

    /// `commit` asks the person first: it answers [`CallError::Approve`] for a proposal that can commit.
    pub fn asking(self) -> Self {
        Self { ask: true, ..self }
    }

    /// The tools served, in the order a model meets them.
    pub fn tools(&self) -> &'static [Tool] {
        if self.commit { &TOOLS } else { &TOOLS[..4] }
    }

    /// The same table's input schemas for an in-process model request.
    pub fn model_tools(&self) -> Vec<ludwig_llm::ToolSpec> {
        self.tools()
            .iter()
            .map(|tool| ludwig_llm::ToolSpec {
                name: tool.name.into(),
                description: tool.description.into(),
                parameters: self.input(tool),
            })
            .collect()
    }

    /// The tool's input schema as served. The `args` of `measure` and `propose` is one closed object of every field
    /// the rows read, each naming its rows, with the parts they share as `$defs`; each call is checked against its
    /// own row's fields.
    pub fn input(&self, tool: &Tool) -> Value {
        let mut input: Value = serde_json::from_str(tool.input).expect("a tool's input schema is JSON (tested)");
        if tool.name == PROPOSE.name || tool.name == MEASURE.name {
            let mut fields = Map::new();
            let mut read_by: BTreeMap<&str, (&str, Vec<&str>)> = BTreeMap::new();
            for row in self.arguments.rows {
                for &(name, schema) in row.fields {
                    read_by.entry(name).or_insert((schema, Vec::new())).1.push(row.id);
                }
            }
            for (name, (schema, rows)) in read_by {
                let mut field = self.field(name, schema);
                let said =
                    field.get("description").and_then(Value::as_str).map(|d| format!("{d} ")).unwrap_or_default();
                field["description"] = json!(format!("{said}Rows: {}.", rows.join(", ")));
                fields.insert(name.to_owned(), field);
            }
            let args = &mut input["properties"]["args"];
            args["properties"] = Value::Object(fields);
            args["additionalProperties"] = json!(false);
            input["$defs"] = self.parts.clone();
        }
        if tool.name == INSPECT.name {
            // The one question, written as the rows that read it write it.
            let mut fields = self.arguments.rows.iter().flat_map(|row| row.fields);
            if let Some((name, schema)) = fields.find(|(name, _)| *name == "asks") {
                input["properties"][name] = self.field(name, schema);
            }
        }
        input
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
            "measure" => self.measure(doc, args)?,
            "propose" => self.propose(doc, args)?,
            _ => self.commit(doc, args)?,
        })
    }

    /// Commits `proposal`, the latest, which the person said yes to. The document still refuses it when stale.
    pub fn approved(&mut self, doc: &mut dyn Document, proposal: &str) -> Result<Value, Refusal> {
        if !self.commit {
            return Err(refuse("read_only", "this connection commits nothing"));
        }
        let pending = self.proposed.as_ref().ok_or_else(|| refuse("nothing_proposed", "nothing proposed to commit"))?;
        let revision = doc.commit(&pending.scope, proposal)?;
        self.proposed = None;
        Ok(json!({"proposal": proposal, "revision": revision}))
    }

    fn rows(&self, doc: &dyn Document, args: &Value) -> Result<Value, Refusal> {
        Args::of(args, &[])?;
        let rows = doc
            .rows()
            .into_iter()
            .map(|row| {
                let example: Value = serde_json::from_str(row.example)
                    .map_err(|e| refuse("bad_record", format!("row `{}`: example: {e}", row.id)))?;
                let tool = if row.reads { MEASURE.name } else { PROPOSE.name };
                Ok(json!({"id": row.id, "name": row.name, "example": example, "fields": self.fields_of(row.id), "tool": tool}))
            })
            .collect::<Result<Vec<_>, Refusal>>()?;
        Ok(json!({"rows": rows, "references": self.arguments.references}))
    }

    fn inspect(&mut self, doc: &mut dyn Document, args: &Value) -> Result<Value, Refusal> {
        let a = Args::of(args, &["what", "asks", "offset", "id", "sheet"])?;
        let what = a.text("what")?;
        if what != Some("parts") {
            a.absent("asks", "is only for `parts`")?;
        }
        let query = match what {
            Some(what @ ("sheets" | "items" | "parts" | "layers" | "levels")) => {
                a.absent("id", "is only for `item`")?;
                let offset = a.uint("offset")?.unwrap_or(0);
                let offset = usize::try_from(offset).map_err(|_| bad("`offset`: out of range"))?;
                match what {
                    "sheets" => Query::Sheets { offset },
                    "items" => Query::Items { offset },
                    "layers" => Query::Layers { offset },
                    "levels" => Query::Levels { offset },
                    _ => Query::Parts { offset, asks: args.get("asks") },
                }
            }
            Some("item") => {
                a.absent("offset", "is only for `sheets`, `items`, `parts`, `layers` and `levels`")?;
                Query::Item { id: a.text("id")?.filter(|id| !id.is_empty()).ok_or_else(|| bad("`id`: required"))? }
            }
            Some(other) => {
                return Err(bad(format!("`what`: `{other}` is not sheets, items, item, parts, layers or levels")));
            }
            None => return Err(bad("`what`: required")),
        };
        if let Some(sheet) = a.text("sheet")? {
            doc.open(sheet)?;
        }
        let inspection = doc.inspect(query)?;
        let Scope { session, revision, sheet } = inspection.scope;
        self.session = Some(session);
        Ok(json!({"revision": revision, "sheet": sheet, "record": inspection.record}))
    }

    fn measure(&mut self, doc: &mut dyn Document, args: &Value) -> Result<Value, Refusal> {
        let a = Args::of(args, &["revision", "sheet", "row", "args"])?;
        let (revision, sheet, row, call_args) = self.row_call(&a)?;
        let scope = self.scope(revision, sheet, "a measure")?;
        let m = doc.measure(&scope, row, call_args)?;
        Ok(json!({"revision": m.scope.revision, "sheet": m.scope.sheet, "values": m.values}))
    }

    fn propose(&mut self, doc: &mut dyn Document, args: &Value) -> Result<Value, Refusal> {
        let a = Args::of(args, &["revision", "sheet", "row", "args", "checks", "layer"])?;
        let (revision, sheet, row, call_args) = self.row_call(&a)?;
        let checks = match a.0.get("checks") {
            None => Vec::new(),
            Some(Value::Array(checks)) => checks.iter().enumerate().map(check).collect::<Result<_, _>>()?,
            Some(_) => return Err(bad("`checks`: an array")),
        };
        let scope = self.scope(revision, sheet, "a proposal")?;
        let request = json!({"id": row, "args": call_args, "checks": checks, "layer": a.text("layer")?});
        self.proposed = None;
        let p = doc.propose(&scope, &request)?;
        self.proposed = Some(Pending { id: p.id.clone(), summary: p.summary, ok: p.ok, scope: p.scope.clone() });
        Ok(
            json!({"proposal": p.id, "ok": p.ok, "revision": p.scope.revision, "sheet": p.scope.sheet, "record": p.record}),
        )
    }

    fn commit(&mut self, doc: &mut dyn Document, args: &Value) -> Result<Value, CallError> {
        let a = Args::of(args, &["proposal"])?;
        let id = a.text("proposal")?.filter(|id| !id.is_empty()).ok_or_else(|| bad("`proposal`: required"))?;
        if let Some(revision) = doc.receipt(id)? {
            if self.proposed.as_ref().is_some_and(|pending| pending.id == id) {
                self.proposed = None;
            }
            return Ok(json!({"proposal": id, "revision": revision}));
        }
        let pending = self.proposed.as_ref().ok_or_else(|| refuse("nothing_proposed", "nothing proposed to commit"))?;
        if !self.ask {
            return Ok(self.approved(doc, id)?);
        }
        // Ask the person only about a proposal that can commit.
        if pending.id != id {
            return Err(Refusal::superseded(&pending.id).into());
        }
        if !pending.ok {
            return Err(refuse("check_failed", "required measurement check failed").into());
        }
        Err(CallError::Approve(pending.clone()))
    }
}

impl Table {
    /// A row's call as `measure` and `propose` name it: the revision and sheet read, the row, and its arguments,
    /// checked against the fields that row reads.
    fn row_call<'a>(&self, a: &Args<'a>) -> Result<(u64, &'a str, &'a str, &'a Value), Refusal> {
        let revision = a.uint("revision")?.ok_or_else(|| bad("`revision`: required"))?;
        let sheet = a.text("sheet")?.ok_or_else(|| bad("`sheet`: required"))?;
        let row = a.text("row")?.ok_or_else(|| bad("`row`: required"))?;
        let call_args = a.0.get("args").filter(|v| v.is_object()).ok_or_else(|| bad("`args`: required, an object"))?;
        if let Some(takes) = self.arguments.rows.iter().find(|r| r.id == row) {
            let fields: Map<_, _> = takes.fields.iter().map(|(n, s)| ((*n).to_owned(), self.field(n, s))).collect();
            let schema = json!({"type": "object", "properties": fields, "additionalProperties": false});
            check::check_at(Some(&self.parts), &schema, call_args, "args").map_err(bad)?;
        }
        Ok((revision, sheet, row, call_args))
    }

    /// The scope of this connection's latest inspection at `revision` and `sheet`: `what` names it once read.
    fn scope(&self, revision: u64, sheet: &str, what: &str) -> Result<Scope, Refusal> {
        let session = self.session.ok_or_else(|| {
            refuse("not_inspected", format!("inspect first: {what} names the revision and sheet you read"))
        })?;
        Ok(Scope { session, revision, sheet: sheet.to_owned() })
    }

    fn fields_of(&self, row: &str) -> Vec<&'static str> {
        let takes = self.arguments.rows.iter().find(|r| r.id == row);
        takes.map_or_else(Vec::new, |r| r.fields.iter().map(|(name, _)| *name).collect())
    }

    fn field(&self, name: &str, schema: &str) -> Value {
        serde_json::from_str(schema).unwrap_or_else(|e| panic!("field `{name}`: {e} (a fault of the catalogue)"))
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
