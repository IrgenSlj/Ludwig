//! The agent's tools as one table over the [`Document`] port (docs/AGENT.md "The port"): `rows`, `inspect`,
//! `measure`, `propose` and `commit`, and `views` beside a window, their schemas ([`Tool`]) and one dispatcher
//! ([`Table::call`]). Every host serves this table: MCP, a direct model loop, or the owner's agent host in process.
//!
//! Arguments are checked against the tool's input schema before the document sees them, a row's call against the
//! fields that row reads ([`Arguments`]); a bad argument, like any refusal, is an answer for the model
//! ([`CallError::Refused`]). The table keeps what a model should not have to
//! copy: the connection's session, and the scope of the latest proposal, so `commit` names a proposal only.
//!
//! A table that asks first ([`Table::asking`]) answers a `commit` with [`CallError::Approve`]: the host shows the
//! person the proposal's summary and calls [`Table::approved`] on their yes. Every table asks so about a proposal that
//! deletes (V146), unless the document asks the person itself ([`Document::asks`]).
//!
//! A table of steps in one call ([`Table::in_one`]) serves `draw` in place of `propose` and `commit`, with the same rules.

mod draw;
mod plain;
mod schema;
mod short;
mod version;

pub use ludwig_sketchbook::tool::catalogue::Arguments;
pub use version::{came, version};

pub use schema::{COMMIT, DRAW, INSPECT, MEASURE, PROPOSE, ROWS, SETTINGS, TALK, Tool, VIEWS};

use crate::check;
use crate::port::{Document, Query, Refusal, Scope, Views};
use ludwig_book::dress::Style;
use ludwig_ops::table;
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;
use std::sync::LazyLock;

static TOOLS: [Tool; 8] = [ROWS, INSPECT, MEASURE, PROPOSE, COMMIT, VIEWS, SETTINGS, TALK];
/// The same with a step in one call.
static IN_ONE: [Tool; 7] = [ROWS, INSPECT, MEASURE, DRAW, VIEWS, SETTINGS, TALK];
/// The shapes of the window with how many views each has, as `apps/pad/setup.js` lays them out.
const SHAPES: [(&str, usize); 5] = [("one", 1), ("beside", 2), ("above", 2), ("three", 3), ("four", 4)];

/// What the solids look like in a view, as `apps/pad/looks.js` has it: the styles, X-ray with no faces, and a drawing's own lines alone.
const LOOKS: [&str; 6] = ["model", "white", "x-ray", "wireframe", "element", "drawing"];

/// What a look says that is the same as the one before.
const AGAIN: &str = "You looked at this before and nothing has changed: use what you read, or look at something else.";

/// What an agent is told that waited for the person's words in vain.
const STILL: &str = "Nothing yet. Call talk with wait again, without say, to go on waiting. If you stop, what they write comes \
                     with the answer to your next call.";

/// How many of the rows found are said whole; of the others only what they do.
const WHOLE: usize = 2;

/// What a direct host tells its model before the task, for a table that asks the person ([`Table::asking`]).
pub const GUIDE: &str = "You draw in Ludwig, a precise 2D and 3D program, on the book's active sheet. Lengths and \
coordinates are millimetres, x to the right and y up, z above the ground; angles are degrees counter-clockwise. Work with the tools:\n\
1. rows lists the rows you can draw with, by what each does. Call it again with the ids you need (or with \
everyday words in find) for their arguments, an example of each, and how to write a point.\n\
2. inspect with what=items gives the items already drawn, the solids made from them (alike ones in one row: how many, \
whether they stand upright, their ids), and the revision and sheet the next call needs. Its \
record.since names what the person drew, changed or removed since you last read: keep their work. record.person says what \
they have selected or picked: that is their \"this\" and \"these\". \
record.holds_for_this_project has the rules they wrote for the drawing: draw by them.\n\
3. draw runs one row, and with then more rows in the same step, after the person's yes where they want to be asked. Add a \
check for each length the task states: where one fails nothing is drawn. A passed check is the measurement: do not measure \
that length again. The answer says what stands now, and gives the revision and sheet for your next call.\n\
When a call is refused, read its code and message and correct that call; after stale or file_changed, inspect again; \
after declined, stop. Say something is drawn only when draw answered so. The person's words may be loose: take their \
likeliest meaning and draw it, for they see a step before it is saved, or can undo it, and can say what to change; ask only \
when nothing sensible can be drawn. When the task is done, answer in one short sentence.";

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
    /// It takes something out of the project, so it waits for the person whatever the host allows.
    pub deletes: bool,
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
    window: bool,
    ask: bool,
    /// A step is one call.
    one: bool,
    session: Option<u64>,
    proposed: Option<Pending>,
    drawing: Option<draw::Drawing>,
    /// What was told once already, each by its key: it holds for more than the step that it came with.
    told: BTreeSet<String>,
    /// The steps drawn here, each by its line for the person: one that is taken back is told by it.
    drawn: Vec<String>,
    /// What was looked at last, and what was seen.
    looked: Option<(Value, Value)>,
}

impl Table {
    /// The five tools of any document, over the rows `arguments` describes: how a model writes their arguments.
    ///
    /// # Panics
    /// When `arguments.parts` is not a JSON object: a fault of the catalogue, which its tests catch.
    pub fn new(arguments: &'static Arguments) -> Self {
        let parts =
            serde_json::from_str(arguments.parts).ok().filter(Value::is_object).expect("the parts are an object");
        let (window, ask, one) = (false, false, false);
        let (session, proposed, drawing, looked) = (None, None, None, None);
        let (drawn, told) = (Vec::new(), BTreeSet::new());
        Self { arguments, parts, commit: true, window, ask, one, session, proposed, drawing, told, drawn, looked }
    }

    /// Inspect and propose only: `commit` is not served.
    pub fn read_only(self) -> Self {
        Self { commit: false, ..self }
    }

    /// `draw` checks a row and draws it in one call, in place of `propose` and `commit`.
    pub fn in_one(self) -> Self {
        Self { one: true, ..self }
    }

    /// The person has the drawing open in a window, so `views`, `settings` and `talk` are served too.
    pub fn beside_window(self) -> Self {
        Self { window: true, ..self }
    }

    /// `commit` asks the person first: it answers [`CallError::Approve`] for a proposal that can commit.
    pub fn asking(self) -> Self {
        Self { ask: true, ..self }
    }

    /// The tools served, in the order a model meets them.
    pub fn tools(&self) -> &'static [Tool] {
        match (self.commit, self.window) {
            (true, window) if self.one => &IN_ONE[..if window { 7 } else { 4 }],
            (false, _) => &TOOLS[..4],
            (true, false) => &TOOLS[..5],
            (true, true) => &TOOLS,
        }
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

    /// The tool's input schema as served. The `args` of `measure` and `propose` is closed over the names of the fields
    /// that their rows read; what each field means is the answer of `rows`, and each call is checked against its own
    /// row's fields. Without the names a host that closes open objects would leave none.
    pub fn input(&self, tool: &Tool) -> Value {
        let mut input: Value = serde_json::from_str(tool.input).expect("a tool's input schema is JSON (tested)");
        if [PROPOSE.name, DRAW.name, MEASURE.name].contains(&tool.name) {
            let reads = tool.name == MEASURE.name;
            let fields = self.arguments.rows.iter().filter(|r| r.reads == reads).flat_map(|r| r.fields);
            let named: Value = fields.map(|(name, _)| ((*name).to_owned(), json!({}))).collect::<Map<_, _>>().into();
            let close = |args: &mut Value| {
                args["properties"] = named.clone();
                args["additionalProperties"] = json!(false);
            };
            close(&mut input["properties"]["args"]);
            if !reads {
                let step = &mut input["properties"]["then"]["items"]["properties"];
                close(&mut step["args"]);
                // The same look again: what it says of each of its fields is said once.
                step["look"] = bare(&LOOK);
            }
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
        let before = self.became(doc, tool.name, args);
        let answer = match tool.name {
            "rows" => self.rows(doc, args).map_err(CallError::from),
            "inspect" => self.inspect(doc, args).map_err(CallError::from),
            "measure" => self.measure(doc, args).map_err(CallError::from),
            "propose" => self.propose(doc, args).map_err(CallError::from),
            "views" => views(doc, args).map_err(CallError::from),
            "settings" => settings(doc, args).map_err(CallError::from),
            "talk" => talk(doc, args).map_err(CallError::from),
            "draw" => self.draw(doc, args),
            _ => self.commit(doc, args),
        };
        let mut answer = match (answer, before) {
            (Ok(mut answer), Some(before)) => {
                answer["before"] = before.into();
                answer
            }
            // A step that did land is often why this one is refused.
            (Err(CallError::Refused(why)), Some(before)) => {
                return Err(Refusal { message: format!("{}. {before}", why.message), ..why }.into());
            }
            (answer, _) => answer?,
        };
        // Whatever the call was: the person may write at any time.
        let words = doc.person_says();
        if !words.is_empty() {
            answer["person_says"] = words.into();
        }
        Ok(answer)
    }

    /// Commits `proposal`, the latest, which the person said yes to. The document still refuses it when stale.
    pub fn approved(&mut self, doc: &mut dyn Document, proposal: &str) -> Result<Value, Refusal> {
        if !self.commit {
            return Err(refuse("read_only", "this connection commits nothing"));
        }
        let pending = self.proposed.as_ref().ok_or_else(|| refuse("nothing_proposed", "nothing proposed to commit"))?;
        let revision = doc.commit(&pending.scope, proposal)?;
        self.proposed = None;
        Ok(self.committed(doc, proposal, revision))
    }

    /// With nothing asked, every row by what it does; with `ids` those rows whole, with `find` the likeliest whole and some others by
    /// what they do, with `since` those that came after a version.
    fn rows(&self, doc: &dyn Document, args: &Value) -> Result<Value, Refusal> {
        let a = Args::of(args, &["ids", "find", "since"])?;
        let rows = doc.rows();
        let specs: Vec<_> = rows.iter().filter_map(|r| table::find(r.id)).collect();
        let near =
            |asked: &str| -> Vec<&'static str> { table::search(asked, &specs, 6).iter().map(|c| c.id).collect() };
        // Small models send the words as a list as well, a few for each thing they are after.
        let find = match args.get("find") {
            Some(list @ Value::Array(_)) => texts(list).ok_or_else(|| bad("`find`: words"))?,
            _ => a.text("find")?.into_iter().collect(),
        };
        let find = args.get("find").map(|_| find);
        let mut others = Vec::new();
        let ids: Vec<&str> = match (args.get("ids"), find) {
            (None, None) => Vec::new(),
            (None, Some(asked)) if asked.len() > 1 => {
                let mut ids: Vec<&str> = Vec::new();
                for id in asked.iter().flat_map(|words| near(words).into_iter().take(WHOLE)) {
                    if !ids.contains(&id) {
                        ids.push(id);
                    }
                }
                ids
            }
            (None, Some(asked)) => {
                let mut ids = near(&asked.concat());
                others = ids.split_off(ids.len().min(WHOLE));
                ids
            }
            (Some(_), Some(_)) => return Err(bad("`ids` or `find`: one of the two")),
            (Some(ids), None) => texts(ids).ok_or_else(|| bad("`ids`: a list of row ids"))?,
        };
        let does = |id: &str| {
            let does = self.arguments.rows.iter().find(|r| r.id == id).map_or("", |r| r.does);
            (id.to_owned(), json!(does))
        };
        let version = version(self.arguments);
        if let Some(known) = a.text("since")? {
            if args.get("ids").is_some() || args.get("find").is_some() {
                return Err(bad("`since` stands alone: ask for rows by `ids` or `find` after it"));
            }
            let came = version::since(known).ok_or_else(|| bad("`since`: a `version` that rows told you"))?;
            let new: Map<_, _> =
                came.iter().filter(|id| rows.iter().any(|r| r.id == **id)).map(|id| does(id)).collect();
            // The others may take something else now, or say it better.
            let same = known == version;
            return Ok(
                json!({ "version": version, "new": new, "others": if same { "as they were" } else { "changed: ask for a row again before you call it" } }),
            );
        }
        if ids.is_empty() {
            let does: Map<_, _> = rows.iter().map(|r| does(r.id)).collect();
            return Ok(json!({ "does": does, "version": version }));
        }
        let mut whole = Vec::new();
        let mut parts = BTreeSet::new();
        for id in ids {
            let row = rows.iter().find(|r| r.id == id).ok_or_else(|| self.unknown(id))?;
            let example: Value = serde_json::from_str(row.example)
                .map_err(|e| refuse("bad_record", format!("row `{}`: example: {e}", row.id)))?;
            let takes = self.arguments.rows.iter().find(|r| r.id == id).map_or(&[][..], |r| r.fields);
            let mut args = Map::new();
            for (name, schema) in takes {
                let schema = self.field(name, schema);
                self.parts_in(&schema, &mut parts);
                args.insert((*name).into(), json!(short::line(id, &schema, &self.parts)));
            }
            let draws = if self.one && self.commit { DRAW.name } else { PROPOSE.name };
            let tool = if row.reads { MEASURE.name } else { draws };
            whole.push(json!({"id": row.id, "name": row.name, "tool": tool, "example": example, "args": args}));
        }
        let mut answer = json!({ "rows": whole });
        if !others.is_empty() {
            answer["others"] = others.into_iter().map(does).collect::<Map<_, _>>().into();
        }
        if parts.contains("curve") {
            answer["references"] = json!(self.arguments.references);
        }
        Ok(answer)
    }

    /// The names of the shared parts that `schema` names, and of those that these name.
    fn parts_in<'a>(&'a self, schema: &Value, found: &mut BTreeSet<&'a str>) {
        match schema {
            Value::Object(fields) => {
                let named = fields.get("$ref").and_then(Value::as_str).and_then(|r| r.strip_prefix("#/$defs/"));
                let part = named.and_then(|name| self.parts.as_object()?.get_key_value(name));
                if let Some((name, part)) = part
                    && found.insert(name)
                {
                    self.parts_in(part, found);
                }
                fields.values().for_each(|v| self.parts_in(v, found));
            }
            Value::Array(items) => items.iter().for_each(|v| self.parts_in(v, found)),
            _ => {}
        }
    }

    fn inspect(&mut self, doc: &mut dyn Document, args: &Value) -> Result<Value, Refusal> {
        let a = Args::of(args, &["what", "asks", "like", "offset", "id", "sheet"])?;
        let what = a.text("what")?;
        // A solid is a `part` in every row, so a program that says it here too is understood.
        let what = if what == Some("parts") { Some("solids") } else { what };
        // Beside the one item it asks for nothing: it is no fault there.
        if !matches!(what, Some("solids" | "item")) {
            a.absent("asks", "finds solids: send it with `what` as `solids`")?;
        }
        if !matches!(what, Some("items" | "item" | "solids")) {
            a.absent("like", "finds items or solids: send it with `what` as `items` or `solids`")?;
        }
        let query = match what {
            Some(what @ ("sheets" | "items" | "solids" | "layers" | "levels")) => {
                a.absent("id", "is only for `item`")?;
                let offset = a.uint("offset")?.unwrap_or(0);
                let offset = usize::try_from(offset).map_err(|_| bad("`offset`: out of range"))?;
                match what {
                    "sheets" => Query::Sheets { offset },
                    "items" | "solids" if args.get("like").is_some() => {
                        a.absent("asks", "goes without `like`: put it all in one")?;
                        Query::Like { offset, like: &args["like"], solids: what == "solids" }
                    }
                    "items" => Query::Items { offset },
                    "layers" => Query::Layers { offset },
                    "levels" => Query::Levels { offset },
                    _ => Query::Parts { offset, asks: args.get("asks") },
                }
            }
            Some("item") => {
                a.absent("offset", "is only for `sheets`, `items`, `solids`, `layers` and `levels`")?;
                Query::Item { id: a.text("id")?.filter(|id| !id.is_empty()).ok_or_else(|| bad("`id`: required"))? }
            }
            Some(other) => {
                return Err(bad(format!("`what`: `{other}` is not sheets, items, item, solids, layers or levels")));
            }
            None => return Err(bad("`what`: required: sheets, items, item, solids, layers or levels")),
        };
        if let Some(sheet) = a.text("sheet")? {
            doc.open(sheet)?;
        }
        let inspection = doc.inspect(query)?;
        let Scope { session, revision, sheet } = inspection.scope;
        if self.session.replace(session) != Some(session) {
            (self.drawing, self.told) = (None, BTreeSet::new());
        }
        let record = plain::plain(inspection.record, &sheet);
        let mut seen = json!({"revision": revision, "sheet": sheet, "record": record});
        let looked = (args.clone(), seen.clone());
        if self.looked.as_ref() == Some(&looked) {
            seen["record"]["again"] = json!(AGAIN);
        }
        self.looked = Some(looked);
        Ok(seen)
    }

    fn measure(&mut self, doc: &mut dyn Document, args: &Value) -> Result<Value, Refusal> {
        let a = Args::of(args, &["revision", "sheet", "row", "args"])?;
        let (revision, sheet, row, call_args) = self.row_call(&a)?;
        let scope = self.scope(revision, sheet, "a measure")?;
        let m = doc.measure(&scope, row, call_args).map_err(|e| self.with_tool(e))?;
        Ok(json!({"revision": m.scope.revision, "sheet": m.scope.sheet, "values": m.values}))
    }

    fn propose(&mut self, doc: &mut dyn Document, args: &Value) -> Result<Value, Refusal> {
        let a = Args::of(args, &["revision", "sheet", "row", "args", "checks", "layer", "look", "then", "plan"])?;
        let (revision, sheet, row, call_args) = self.row_call(&a)?;
        let checks = match a.0.get("checks") {
            None => Vec::new(),
            Some(Value::Array(checks)) => checks.iter().enumerate().map(check).collect::<Result<_, _>>()?,
            Some(_) => return Err(bad("`checks`: an array")),
        };
        let then = match a.0.get("then") {
            None => Vec::new(),
            Some(Value::Array(then)) => {
                then.iter().enumerate().map(|step| self.step(step)).collect::<Result<_, _>>()?
            }
            Some(_) => return Err(bad("`then`: an array")),
        };
        let scope = self.scope(revision, sheet, "a proposal")?;
        let mut request =
            json!({"id": row, "args": call_args, "checks": checks, "layer": a.text("layer")?, "look": a.look("")?});
        if !then.is_empty() {
            request["then"] = then.into();
        }
        if let Some(step) = a.0.get("plan") {
            request["plan"] = step.clone();
        }
        self.proposed = None;
        let p = doc.propose(&scope, &request).map_err(makes_one).map_err(|e| self.with_tool(e))?;
        self.proposed = Some(Pending {
            id: p.id.clone(),
            summary: p.summary,
            ok: p.ok,
            deletes: p.deletes,
            scope: p.scope.clone(),
        });
        let record = plain::plain(self.once(p.record), &p.scope.sheet);
        Ok(
            json!({"proposal": p.id, "ok": p.ok, "revision": p.scope.revision, "sheet": p.scope.sheet, "record": record}),
        )
    }

    /// The record with each of its hints that is news among its notes.
    fn once(&mut self, mut record: Value) -> Value {
        let hints = record.as_object_mut().and_then(|r| r.remove("hints"));
        for hint in hints.as_ref().and_then(Value::as_array).into_iter().flatten() {
            if self.told.insert(hint["key"].to_string()) {
                match record["notes"].as_array_mut() {
                    Some(notes) => notes.push(hint["says"].clone()),
                    None => record["notes"] = json!([hint["says"]]),
                }
            }
        }
        record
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
        if !self.ask && (!pending.deletes || doc.asks()) {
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
        let revision =
            a.uint("revision")?.ok_or_else(|| bad("`revision`: required, as inspect or your last step gave it"))?;
        let sheet = a.text("sheet")?.ok_or_else(|| bad("`sheet`: required, the id of one that inspect gave"))?;
        let (row, call_args) = self.row_args(a, "")?;
        Ok((revision, sheet, row, call_args))
    }

    /// The row and its arguments, checked; `at` is where they stand in the call.
    fn row_args<'a>(&self, a: &Args<'a>, at: &str) -> Result<(&'a str, &'a Value), Refusal> {
        let row = a.text("row")?.ok_or_else(|| bad(format!("`{at}row`: required")))?;
        let args = a.0.get("args").filter(|v| v.is_object());
        let args = args.ok_or_else(|| bad(format!("`{at}args`: required, an object")))?;
        self.fits(row, args, at)?;
        Ok((row, args))
    }

    /// Whether `args` are what `row` takes, each field known and of its kind; `at` is where they stand in the call. Every host
    /// asks it before a row runs, as a row itself passes over a field it does not know.
    pub fn fits(&self, row: &str, args: &Value, at: &str) -> Result<(), Refusal> {
        let schema = self.args_of(row).ok_or_else(|| self.unknown(row))?;
        check::check_at(Some(&self.parts), &schema, args, &format!("{at}args"))
            .map_err(|why| bad(self.way_on(row, args, why)))
    }

    /// The refusals that send a call to another tool name the one that this table has, and an empty one says why.
    fn with_tool(&self, refusal: Refusal) -> Refusal {
        let message = match refusal.code {
            "row_not_reading" => {
                let tool = if self.one && self.commit { DRAW.name } else { PROPOSE.name };
                format!("the row reads nothing: send it with {tool}")
            }
            "row_reads" => format!("the row keeps nothing: send it with {}", MEASURE.name),
            "empty_proposal" => "the call makes nothing: all is already as it says".into(),
            "stale" => "stale: the book has changed since you read it: inspect again, then send the call anew".into(),
            _ => return refusal,
        };
        Refusal { message, ..refusal }
    }

    /// No row has this id: the nearest are told.
    pub fn unknown(&self, id: &str) -> Refusal {
        let specs: Vec<_> = self.arguments.rows.iter().filter_map(|r| table::find(r.id)).collect();
        let near: Vec<_> = table::nearest(id, &specs, 6).iter().map(|c| c.id).collect();
        let near = if near.is_empty() { String::new() } else { format!("; near it: {}", near.join(", ")) };
        refuse("unknown_row", format!("no row `{id}`{near}. rows without ids lists them all"))
    }

    /// A field that `row` does not take is told with those it does.
    fn way_on(&self, row: &str, args: &Value, why: String) -> String {
        let fields = self.arguments.rows.iter().find(|r| r.id == row).map_or(&[][..], |r| r.fields);
        let stray = args.as_object().and_then(|a| a.keys().find(|key| !fields.iter().any(|(name, _)| name == key)));
        match stray.map(String::as_str) {
            Some(key @ ("layer" | "look" | "sheet" | "checks" | "then" | "revision")) if why.starts_with("unknown") => {
                format!("`{key}` stands beside `args`, not in it")
            }
            Some(key) if why.starts_with("unknown") && LOOK["properties"].get(key).is_some() => {
                format!("`{key}` stands in `look`, beside `args`: how the new marks look")
            }
            Some(_) if why.starts_with("unknown") => {
                format!("{why}: {row} takes {}", fields.iter().map(|(name, _)| *name).collect::<Vec<_>>().join(", "))
            }
            _ => why,
        }
    }

    /// The `i`th row after the first, as the document reads it.
    fn step(&self, (i, v): (usize, &Value)) -> Result<Value, Refusal> {
        let at = format!("then[{i}].");
        let a = Args::of(v, &["row", "args", "layer", "look", "sheet"])
            .map_err(|r| bad(format!("`then[{i}]`: {}", r.message)))?;
        let (row, args) = self.row_args(&a, &at)?;
        let (layer, look, sheet) = (a.text("layer")?, a.look(&at)?, a.text("sheet")?);
        Ok(json!({"id": row, "args": args, "layer": layer, "look": look, "sheet": sheet}))
    }

    /// The scope of this connection's latest inspection at `revision` and `sheet`: `what` names it once read.
    fn scope(&self, revision: u64, sheet: &str, what: &str) -> Result<Scope, Refusal> {
        let session = self.session.ok_or_else(|| {
            refuse("not_inspected", format!("inspect first: {what} names the revision and sheet you read"))
        })?;
        Ok(Scope { session, revision, sheet: sheet.to_owned() })
    }

    /// The closed schema of a row's arguments.
    fn args_of(&self, row: &str) -> Option<Value> {
        let takes = self.arguments.rows.iter().find(|r| r.id == row)?;
        let fields: Map<_, _> = takes.fields.iter().map(|(n, s)| ((*n).to_owned(), self.field(n, s))).collect();
        Some(json!({"type": "object", "properties": fields, "additionalProperties": false}))
    }

    fn field(&self, name: &str, schema: &str) -> Value {
        serde_json::from_str(schema).unwrap_or_else(|e| panic!("field `{name}`: {e} (a fault of the catalogue)"))
    }
}

/// The schema of the look of new marks, as `propose` and `draw` take it.
static LOOK: LazyLock<Value> = LazyLock::new(|| {
    let mut input: Value = serde_json::from_str(PROPOSE.input).expect("a tool's input schema is JSON (tested)");
    input["properties"]["look"].take()
});

/// A schema with the names of its fields alone: what each is stands where it is said first.
fn bare(schema: &Value) -> Value {
    let names = schema["properties"].as_object().into_iter().flatten().map(|(name, _)| (name.clone(), json!({})));
    json!({"type": "object", "properties": names.collect::<Map<_, _>>(), "additionalProperties": false})
}

/// A layer that is not there: what makes one.
fn makes_one(mut why: Refusal) -> Refusal {
    if why.message.contains("no layer `") {
        why.message += "; the row layer makes one, also as a step before this in the same call";
    }
    why
}

/// The texts of a list of nothing else.
fn texts(list: &Value) -> Option<Vec<&str>> {
    list.as_array()?.iter().map(Value::as_str).collect()
}

/// The longest side of a picture for an agent, px: models take in no more of it.
const LONGEST: u64 = 2048;

/// Reads the person's settings, or sets the one named.
fn settings(doc: &mut dyn Document, args: &Value) -> Result<Value, Refusal> {
    let a = Args::of(args, &["id", "to", "reset"])?;
    let (id, to) = (a.text("id")?, a.text("to")?);
    let reset = a.flag("reset")?;
    if (to.is_some() || reset) && id.is_none() {
        return Err(bad("`id`: which setting, from the list you get without arguments"));
    }
    doc.settings(id, to, reset)
}

/// The longest answer to press, in characters: two lines of the window.
const CHOICE: usize = 90;

fn talk(doc: &mut dyn Document, args: &Value) -> Result<Value, Refusal> {
    let a = Args::of(args, &["say", "steps", "choices", "wait"])?;
    let say = a.text("say")?;
    let list = |key: &str, room: std::ops::RangeInclusive<usize>, longest: usize| {
        let fits = |s: &&str| !s.trim().is_empty() && s.chars().count() <= longest;
        let read = |v: &Value| {
            let all: Option<Vec<_>> =
                v.as_array()?.iter().map(|s| s.as_str().filter(fits).map(str::to_owned)).collect();
            all.filter(|all| room.contains(&all.len()))
        };
        a.0.get(key).map_or(Some(Vec::new()), read)
    };
    let steps = list("steps", 1..=8, usize::MAX);
    let steps = steps.ok_or_else(|| bad("`steps`: 1 to 8 names, each of a thing you will draw"))?;
    let choices = list("choices", 2..=4, CHOICE);
    let choices = choices.ok_or_else(|| bad(format!("`choices`: 2 to 4 sentences, each up to {CHOICE} characters")))?;
    if !choices.is_empty() && (say.is_none() || !steps.is_empty()) {
        return Err(bad("`choices`: with what you `say`, and not beside `steps`, which wait for Start"));
    }
    let wait = a.flag("wait")? || !steps.is_empty() || !choices.is_empty();
    Ok(if doc.talk(say, &steps, &choices, wait)? { json!({"again": STILL}) } else { json!({}) })
}

fn views(doc: &mut dyn Document, args: &Value) -> Result<Value, Refusal> {
    let a = Args::of(args, &["shape", "show", "look", "orbit", "about", "seconds", "picture", "size", "within"])?;
    let shape = a.text("shape")?;
    let room = shape.map_or(Ok(4), |shape| {
        let known = SHAPES.iter().find(|(s, _)| *s == shape).map(|(_, room)| *room);
        known.ok_or_else(|| bad(format!("`shape`: `{shape}` is not {}", SHAPES.map(|(s, _)| s).join(", "))))
    })?;
    let show = a.0.get("show").map(|v| {
        let names = v.as_array().and_then(|v| v.iter().map(Value::as_str).collect::<Option<Vec<_>>>());
        names.filter(|v| (1..=room).contains(&v.len())).ok_or_else(|| {
            bad(format!(
                "`show`: sheet ids or names of views, one to {room}{}",
                if shape.is_some() { " in this shape" } else { "" }
            ))
        })
    });
    let look = a.text("look")?;
    if let Some(look) = look.filter(|look| !LOOKS.contains(look) && Style::was(look).is_none()) {
        return Err(bad(format!("`look`: `{look}` is not {}", LOOKS.join(", "))));
    }
    let number = |key: &str, least: f64, most: f64| {
        let read = |v: &Value| v.as_f64().filter(|x| (least..=most).contains(x));
        let read =
            a.0.get(key).map(|v| read(v).ok_or_else(|| bad(format!("`{key}`: a number from {least} to {most}"))));
        read.transpose()
    };
    let (orbit, seconds, about) = (number("orbit", -3600.0, 3600.0)?, number("seconds", 0.0, 600.0)?, a.text("about")?);
    let size = a.0.get("size").map(|v| {
        let side = |v: &Value| v.as_u64().filter(|n| (16..=LONGEST).contains(n));
        let read = v.as_array().and_then(|v| v.iter().map(side).collect::<Option<Vec<_>>>());
        let two = read.and_then(|v| <[u64; 2]>::try_from(v).ok());
        two.ok_or_else(|| bad(format!("`size`: width and height, each 16 to {LONGEST} px")))
    });
    let (picture, size) = (a.text("picture")?, size.transpose()?);
    if size.is_some() && picture.is_none() {
        return Err(bad("`size`: of a `picture`, and there is none"));
    }
    let within = a.0.get("within").map(|v| {
        let read = v.as_array().and_then(|v| v.iter().map(Value::as_f64).collect::<Option<Vec<_>>>());
        let ends = |all: &Vec<f64>| {
            let (low, high) = all.split_at(all.len() / 2);
            matches!(all.len(), 4 | 6) && low.iter().zip(high).all(|(low, high)| low < high)
        };
        let why = "`within`: the lowest x and y of a part of a sheet, then the highest; of the model, with z";
        read.filter(ends).ok_or_else(|| bad(why))
    });
    let within = within.transpose()?;
    if within.as_ref().is_some_and(|v| v.len() == 4) && picture.is_none() {
        return Err(bad("`within`: four numbers are a part of a sheet's `picture`, and there is none"));
    }
    if within.is_some() && about.is_some() {
        return Err(bad("`about` or `within`, not both"));
    }
    let picture = picture.map(|name| (name, size.unwrap_or([1200, 800])));
    doc.views(&Views { shape, show: show.transpose()?, look, orbit, about, seconds, picture, within })
}

/// The forms a check has: the fields that make it one, and no others.
const CHECKS: [&[&str]; 5] = [&["item", "length"], &["part", "volume"], &["part", "box"], &["filled"], &["empty"]];

/// The `i`th check, in one of the forms of [`CHECKS`].
fn check((i, v): (usize, &Value)) -> Result<Value, Refusal> {
    let a = Args::of(v, &["item", "length", "part", "volume", "box", "filled", "empty"])
        .map_err(|r| bad(format!("`checks[{i}]`: {}", r.message)))?;
    let numbers = |v: &Value, n: usize| {
        v.as_array().is_some_and(|v| v.len() == n && v.iter().all(|x| x.as_f64().is_some_and(f64::is_finite)))
    };
    let right = a.0.iter().all(|(key, v)| match key.as_str() {
        "item" => v.as_u64().is_some_and(|n| u32::try_from(n).is_ok()),
        "part" => v.is_string(),
        "box" => numbers(v, 6),
        "filled" | "empty" => numbers(v, 3),
        _ => v.as_f64().is_some_and(f64::is_finite),
    });
    let form = |keys: &&[&str]| keys.len() == a.0.len() && keys.iter().all(|k| a.0.contains_key(*k));
    if right && CHECKS.iter().any(form) {
        return Ok(v.clone());
    }
    Err(bad(format!(
        "`checks[{i}]`: one of `item`, a count from 0, and `length`; `part`, an id or step:0, and `volume` or `box`, six \
         numbers; `filled` or `empty`, a point of three"
    )))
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

    fn flag(&self, key: &str) -> Result<bool, Refusal> {
        self.0.get(key).map_or(Ok(false), |v| v.as_bool().ok_or_else(|| bad(format!("`{key}`: true or false"))))
    }

    /// How the new marks of a row look, as [`LOOK`] says it; `at` is where the row stands in the call.
    fn look(&self, at: &str) -> Result<Option<&'a Value>, Refusal> {
        let look = self.0.get("look");
        look.map(|v| check::check_at(None, &LOOK, v, &format!("{at}look")).map_err(bad).map(|()| v)).transpose()
    }

    fn absent(&self, key: &str, why: &str) -> Result<(), Refusal> {
        if self.0.contains_key(key) { Err(bad(format!("`{key}` {why}"))) } else { Ok(()) }
    }
}

fn bad(message: impl Into<String>) -> Refusal {
    refuse("bad_arguments", message)
}

fn refuse(code: &'static str, message: impl Into<String>) -> Refusal {
    Refusal { code, message: message.into(), step: None }
}
