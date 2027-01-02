//! The native document port for a live Pad with Ludwig's drafting rows.

use crate::port::{Document, Inspection, Measured, Proposed, Query, Refusal, Row, Scope};
use crate::rules::Rules;
use crate::since::Told;
use ludwig_book::about::Said;
use ludwig_book::eye::Eye;
use ludwig_book::facts::Question;
use ludwig_book::inspect::{self, Laid, MeasureError, RecipesShown};
use ludwig_book::json::{self, ToJson};
use ludwig_book::matter::MatterId;
use ludwig_book::model::{Book, PartId, Sheet, SheetKind};
use ludwig_book::sift::{self, Asked, Sifted};
use ludwig_book::solids;
use ludwig_ops::modes::Mode;
use ludwig_sketchbook::pad::{Command, InShort, Pad, PadError, ProposalRefusal, Steps};
use ludwig_sketchbook::tool::catalogue::{Measure, Quantity};
use serde_json::{Map, Value, json};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_SESSION: AtomicU64 = AtomicU64::new(1);

/// A document connection's number, never given twice in one program.
pub(crate) fn next_session() -> u64 {
    NEXT_SESSION
        .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
        .expect("document connection IDs exhausted")
}

/// What an inspection calls the project's rules. The name says it all: no guide has to.
pub(crate) const RULES: &str = "holds_for_this_project";

/// Hold one adapter for the lifetime of the host's document connection. A host may route human input through
/// `pad_mut` between model turns and during approval. Both paths use the same writer.
pub struct PadDocument<'a> {
    pad: &'a mut Pad,
    session: u64,
    proposed: Option<(Scope, String)>,
    told: Told,
    rules: Rules,
}

impl<'a> PadDocument<'a> {
    pub fn new(pad: &'a mut Pad) -> Self {
        Self { pad, session: next_session(), proposed: None, told: Told::default(), rules: Rules::default() }
    }

    /// What holds for the project, beside its book ([`crate::rules::read`]).
    pub fn hold(&mut self, rules: Vec<String>) {
        self.rules.hold(rules);
    }

    pub fn pad(&self) -> &Pad {
        self.pad
    }

    pub fn pad_mut(&mut self) -> &mut Pad {
        self.pad
    }

    fn scope(&self) -> Scope {
        Scope { session: self.session, revision: self.pad.revision(), sheet: self.pad.active_sheet().0.clone() }
    }

    fn check(&self, scope: &Scope) -> Result<(), Refusal> {
        if scope.session != self.session {
            return Err(turned_down(ProposalRefusal::OtherSession));
        }
        self.pad.is_at(scope.revision, &scope.sheet).map_err(refusal)
    }
}

impl Document for PadDocument<'_> {
    fn rows(&self) -> Vec<Row> {
        rows(self.pad)
    }

    fn sheet(&self) -> String {
        self.pad.active_sheet().0.clone()
    }

    fn open(&mut self, sheet: &str) -> Result<(), Refusal> {
        if self.pad.active_sheet().0 != sheet {
            self.pad.command(Command::Select { sheet: sheet.to_owned() }).map_err(|_| no_sheet(sheet))?;
            // No person turns the mode here, and only a drawing has layers.
            let kind = self.pad.book().sheet(self.pad.active_sheet()).map(|s| s.head.kind);
            let mode = if kind == Some(SheetKind::Trace) { Mode::Sketch } else { Mode::Design };
            self.pad.command(Command::Mode { mode: mode.id().to_owned() }).map_err(refusal)?;
        }
        Ok(())
    }

    fn inspect(&mut self, query: Query<'_>) -> Result<Inspection, Refusal> {
        let scope = self.scope();
        let mut record = inspected(self.pad, query, &scope, &mut self.told)?;
        if let Some(rules) = self.rules.news() {
            record[RULES] = rules;
        }
        Ok(Inspection { scope, record })
    }

    fn measure(&mut self, scope: &Scope, row: &str, args: &Value) -> Result<Measured, Refusal> {
        self.check(scope)?;
        measured(self.pad, scope, row, args)
    }

    fn propose(&mut self, scope: &Scope, request: &Value) -> Result<Proposed, Refusal> {
        self.check(scope)?;
        let request: Steps = json::from_str(&request.to_string()).map_err(|e| refuse("bad_request", e.to_string()))?;
        self.proposed = None;
        let row = request.rows(|id| id);
        let p = self.pad.propose_steps(&request).map_err(refusal)?;
        let answer = proposed(scope, decode_record(&InShort(p))?, p.summary(&row, &scope.sheet))?;
        self.proposed = Some((scope.clone(), answer.id.clone()));
        Ok(answer)
    }

    fn commit(&mut self, scope: &Scope, id: &str) -> Result<u64, Refusal> {
        self.check(scope)?;
        let (expected_scope, expected_id) =
            self.proposed.as_ref().ok_or_else(|| refuse("nothing_proposed", "nothing proposed on this connection"))?;
        if expected_scope != scope || expected_id != id {
            return Err(Refusal::superseded(expected_id));
        }
        let before = self.pad.book().clone();
        self.pad.commit_proposal(scope.revision, id).map_err(refusal)?;
        self.proposed = None;
        self.told.committed(&self.scope(), before, self.pad.book());
        Ok(self.pad.revision())
    }

    fn effects(&mut self, asked: &str) -> Map<String, Value> {
        self.told.effects(asked)
    }
}

pub(crate) fn rows(pad: &Pad) -> Vec<Row> {
    let entries = pad.catalogue().entries().iter();
    entries
        .filter_map(|e| e.call().map(|c| Row { id: e.id, name: e.name, example: c.example, reads: c.reads() }))
        .collect()
}

pub(crate) fn no_sheet(id: &str) -> Refusal {
    refuse("no_sheet", format!("no live sheet `{id}`: inspect the sheets for their ids"))
}

/// What `query` asks of the book the pad holds, with what the agent does not know yet about it.
pub(crate) fn inspected(pad: &Pad, query: Query<'_>, scope: &Scope, told: &mut Told) -> Result<Value, Refusal> {
    let (book, sheet) = (pad.book(), pad.active_sheet());
    let active = inspect::sheet(book, &sheet.0).ok_or_else(|| refuse("no_sheet", "no live active sheet"))?;
    // Which solids there are: a figure's own with their ids, or the whole project's in short.
    let told_of = match query {
        Query::Items { offset: 0 } => Some(solids::kinds(book, Some(sheet))),
        Query::Sheets { offset: 0 } => Some(solids::kinds(book, None)),
        _ => None,
    };
    let elsewhere = if matches!(query, Query::Items { .. }) { solids::elsewhere(book, sheet) } else { 0 };
    let views = if matches!(query, Query::Sheets { offset: 0 }) { kept_views(book) } else { Vec::new() };
    let recipes = if matches!(query, Query::Sheets { offset: 0 }) { book.live_recipes().collect() } else { Vec::new() };
    let mut record = match query {
        Query::Sheets { offset } => decode_record(&inspect::sheets(book, offset))?,
        Query::Items { offset } => decode_record(&active.items(book, offset))?,
        Query::Like { offset, like, solids } => {
            let wrong = |e: String| refuse("bad_arguments", format!("`like`: {e}"));
            let asked = json::from_str::<Asked>(&like.to_string()).map_err(|e| wrong(e.to_string()))?;
            let among = if solids { sift::solids(book) } else { active.things(book) };
            let steps = asked.of(book, &among).map_err(wrong)?;
            let mut record = if solids {
                decode_record(&inspect::parts_like(book, &steps, offset))?
            } else {
                decode_record(&active.like(book, &steps, offset))?
            };
            record["narrow"] = decode_record(&Sifted::of(book, among, &steps).short())?;
            record
        }
        Query::Parts { offset, asks } => {
            let read = |v: &Value| json::from_str::<Question>(&v.to_string());
            let asks = asks.map(read).transpose().map_err(|e| refuse("bad_arguments", format!("`asks`: {e}")))?;
            let mut record = decode_record(&inspect::parts(book, asks.as_ref(), offset))?;
            let none = offset == 0 && record["rows"].as_array().is_some_and(Vec::is_empty);
            if let Some(there) = asks.filter(|_| none).map(|asks| said_of(book, &asks)).filter(|t| !t.is_empty()) {
                record["there"] = there.into();
            }
            let named = own_materials(book, &record["rows"]);
            if !named.is_empty() {
                record["materials"] = named.into();
            }
            record
        }
        Query::Levels { offset } => {
            let mut record = decode_record(&inspect::levels(book, offset))?;
            let mut grids = book.live_grids();
            match (grids.next(), grids.next()) {
                (Some(grid), None) => record["grid"] = decode_record(&inspect::GridShown(&grid.def))?,
                (Some(_), _) => record["grids"] = decode_record(&inspect::GridsShown(book))?,
                _ => {}
            }
            record
        }
        Query::Layers { offset } => decode_record(&inspect::layers(book, offset))?,
        // A recipe is asked for by its name, as it is run.
        Query::Item { id } if inspect::item(book, &sheet.0, id).is_err() && book.recipe_named(id, None).is_some() => {
            json!({"recipe": book.recipe_named(id, None).map(|r| decode_record(&r.def)).transpose()?})
        }
        Query::Item { id } => {
            let detail = inspect::item(book, &sheet.0, id).map_err(|_| refuse("no_item", not_here(book, id)))?;
            let measurement = match detail.item.measure() {
                Ok(m) => json!({"length": m.length, "bounds": m.bounds}),
                Err(MeasureError::UnsupportedBody) => json!({"unavailable": "unsupported_body"}),
                Err(MeasureError::InvalidGeometry) => json!({"unavailable": "invalid_geometry"}),
            };
            json!({"format": "ludwig.draft-measurement/1", "item": decode_record(&Laid::of(book, detail.item.0))?, "geometry": measurement})
        }
    };
    record["active"] = decode_record(&active)?;
    record["active"]["units"] = json!(active.units());
    if let Some(kinds) = told_of.filter(|k| !k.rows.is_empty()) {
        record["solids"] = decode_record(&kinds.rows)?;
        if kinds.left > 0 {
            record["solids_left_out"] = json!(kinds.left);
        }
    }
    if !views.is_empty() {
        record["views"] = views.into();
    }
    if let Some(left) = recipes.len().checked_sub(1) {
        const MOST: usize = 30;
        record["recipes"] = decode_record(&RecipesShown(book, recipes.into_iter().take(MOST).collect()))?;
        if left >= MOST {
            record["recipes_left_out"] = json!(left + 1 - MOST);
        }
    }
    if elsewhere > 0 {
        record["solids_elsewhere"] = json!(elsewhere);
    }
    if let Some(since) = told.since(scope, book) {
        record["since"] = since;
    }
    check_size(&record.to_string(), MAX_RECORD)?;
    told.knows(scope, book);
    Ok(record)
}

/// The kept views of the solids, by the name that `view` takes.
fn kept_views(book: &Book) -> Vec<Value> {
    let told = |eye: &Eye| {
        let mut row = json!({"name": eye.def.name});
        if eye.def.walk.is_some() {
            row["walk"] = json!(true);
        }
        if let Some(folder) = &eye.def.folder {
            row["folder"] = json!(folder);
        }
        row
    };
    book.live_eyes().map(told).collect()
}

/// What the solids do say of the facts that `asks` found on none of them: a slip in a word is seen at once.
fn said_of(book: &Book, asks: &Question) -> Map<String, Value> {
    const MOST: usize = 20;
    let mut there = Map::new();
    for (fact, _) in asks.0.iter().filter(|(_, wanted)| wanted.is_some()) {
        let mut all: Vec<String> = Vec::new();
        for part in book.parts.iter().filter(|p| !p.meta.deleted) {
            if let Some(Said::Text(text)) = fact.of(book, part, None)
                && !all.contains(&text)
                && all.len() < MOST
            {
                all.push(text);
            }
        }
        if !all.is_empty() {
            there.insert(fact.name().to_owned(), all.into());
        }
    }
    there
}

/// The names of the project's own materials that `rows` give by id.
fn own_materials(book: &Book, rows: &Value) -> Map<String, Value> {
    let ids = rows.as_array().into_iter().flatten().filter_map(|row| row["material"].as_str());
    let named = |id: &str| Some((id.to_owned(), json!(book.matter(&MatterId(id.to_owned()))?.def.name)));
    ids.filter_map(named).collect()
}

/// What an id is that names no item of the sheet worked on, and how to come to it.
fn not_here(book: &Book, id: &str) -> String {
    let there = |sheet: &&Sheet| !sheet.head.meta.deleted && sheet.live().any(|item| item.meta.id == id);
    if book.part(&PartId(id.into())).is_some_and(|part| !part.meta.deleted) {
        format!("`{id}` is a solid: `what` as `solids` tells of them")
    } else if inspect::sheet(book, id).is_some() {
        format!("`{id}` is a sheet: `what` as `items`, with `{id}` as `sheet`, tells what lies on it")
    } else if let Some(sheet) = book.sheets.iter().find(there) {
        format!("`{id}` lies on `{0}`: name `{0}` as `sheet`", sheet.head.meta.id)
    } else {
        format!("no item `{id}` on this sheet: `what` as `items` gives the ids")
    }
}

/// The reading row `row` on the book the pad holds.
pub(crate) fn measured(pad: &mut Pad, scope: &Scope, row: &str, args: &Value) -> Result<Measured, Refusal> {
    let units = inspect::sheet(pad.book(), &scope.sheet).map(|s| s.units()).unwrap_or("paper_mm");
    let args = json::parse(&args.to_string()).map_err(|e| refuse("bad_request", e.to_string()))?;
    let values = pad.measure(row, &args).map_err(refusal)?;
    let values = values.iter().map(|m| measurement(m, units)).collect();
    Ok(Measured { scope: scope.clone(), values: Value::Array(values) })
}

/// The pad's own record of a proposal, as the port gives it.
pub(crate) fn proposed(scope: &Scope, mut record: Value, summary: String) -> Result<Proposed, Refusal> {
    record["sheet"] = json!(scope.sheet);
    check_size(&record.to_string(), InShort::MAX_BYTES)?;
    let id = record["proposal"].as_str().ok_or_else(|| refuse("bad_record", "a proposal without an id"))?.to_owned();
    Ok(Proposed {
        id,
        scope: scope.clone(),
        ok: record["ok"] == true,
        deletes: record["deletes"] == true,
        record,
        summary,
    })
}

fn check_size(text: &str, most: usize) -> Result<(), Refusal> {
    if text.len() > most {
        return Err(refuse("record_too_large", format!("the document record exceeds {} KiB", most / 1024)));
    }
    Ok(())
}

/// The longest part of an answer: a page of a list (`ludwig_book::inspect`) and what stands beside it.
const MAX_RECORD: usize = 32 * 1024;

pub(crate) fn decode_record(record: &impl ToJson) -> Result<Value, Refusal> {
    let text = json::to_string(record);
    check_size(&text, MAX_RECORD)?;
    serde_json::from_str(&text).map_err(|e| refuse("bad_record", e.to_string()))
}

pub(crate) fn refuse(code: &'static str, message: impl Into<String>) -> Refusal {
    Refusal { code, message: message.into(), step: None }
}

pub(crate) fn refusal(e: PadError) -> Refusal {
    Refusal { step: e.step(), ..refuse(e.code(), e.to_string()) }
}

pub(crate) fn turned_down(why: ProposalRefusal) -> Refusal {
    refusal(PadError::Proposal(why))
}

/// One exact value as the agent reads it, in the sheet's units (an area in their square).
fn measurement(m: &Measure, units: &str) -> Value {
    let (value, units) = match m.value {
        Quantity::Length(x) => (json!(x), units.to_owned()),
        Quantity::Area(a) => (json!(a), format!("{units}^2")),
        Quantity::Point(p) => (json!([p.x, p.y]), units.to_owned()),
        Quantity::Real(x, 1) => (json!(x), "model_mm".to_owned()),
        Quantity::Real(x, power) => (json!(x), format!("model_mm^{power}")),
        Quantity::Degrees(d) => (json!(d), "degrees".to_owned()),
    };
    json!({"name": m.name, "value": value, "units": units, "method": "exact"})
}
