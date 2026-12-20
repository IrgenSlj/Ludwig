//! The native document port for a live Pad with Ludwig's drafting rows.

use crate::port::{Document, Inspection, Measured, Proposed, Query, Refusal, Row, Scope};
use ludwig_sketchbook::edit::Edit;
use ludwig_sketchbook::inspect::{self, MeasureError};
use ludwig_sketchbook::json::{self, ToJson};
use ludwig_sketchbook::model::Body;
use ludwig_sketchbook::pad::{Pad, PadError, Proposal, Request, Verdict};
use ludwig_sketchbook::tool::catalogue::{Measure, Quantity};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_SESSION: AtomicU64 = AtomicU64::new(1);
const MAX_RECORD_BYTES: usize = 16 * 1024;

/// Hold one adapter for the lifetime of the host's document connection. A host may route human input through
/// `pad_mut` between model turns and during approval. Both paths use the same writer.
pub struct PadDocument<'a> {
    pad: &'a mut Pad,
    session: u64,
    proposed: Option<(Scope, String)>,
}

impl<'a> PadDocument<'a> {
    pub fn new(pad: &'a mut Pad) -> Self {
        let session = NEXT_SESSION
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
            .expect("document connection IDs exhausted");
        Self { pad, session, proposed: None }
    }

    pub fn pad(&self) -> &Pad {
        self.pad
    }

    pub fn pad_mut(&mut self) -> &mut Pad {
        self.pad
    }

    /// Reads the current in-memory document.
    pub fn inspect(&self, query: Query<'_>) -> Result<Inspection, Refusal> {
        let book = self.pad.book();
        let sheet = self.pad.active_sheet();
        let active = inspect::sheet(book, &sheet.0).ok_or_else(|| refuse("no_sheet", "no live active sheet"))?;
        let mut record = match query {
            Query::Sheets { offset } => decode_record(&inspect::sheets(book, offset))?,
            Query::Items { offset } => decode_record(&active.items(offset))?,
            Query::Item { id } => {
                let detail = inspect::item(book, &sheet.0, id)
                    .map_err(|_| refuse("no_item", "no live item with that ID on the active sheet"))?;
                let measurement = match detail.item.measure() {
                    Ok(m) => json!({"length": m.length, "bounds": m.bounds}),
                    Err(MeasureError::UnsupportedBody) => json!({"unavailable": "unsupported_body"}),
                    Err(MeasureError::InvalidGeometry) => json!({"unavailable": "invalid_geometry"}),
                };
                json!({"format": "ludwig.draft-measurement/1", "item": decode_record(&detail.item)?, "geometry": measurement})
            }
        };
        record["active"] = decode_record(&active)?;
        record["active"]["units"] = json!(active.units());
        check_size(&record.to_string())?;
        let scope = Scope { session: self.session, revision: self.pad.revision(), sheet: sheet.0.clone() };
        Ok(Inspection { scope, record })
    }

    fn check(&self, scope: &Scope) -> Result<(), Refusal> {
        if scope.session != self.session {
            return Err(refuse("wrong_session", "the scope belongs to a different document connection"));
        }
        if scope.revision != self.pad.revision() {
            return Err(refuse("stale", "stale: the book has changed since inspection"));
        }
        if scope.sheet != self.pad.active_sheet().0 {
            return Err(refuse("sheet_changed", "the active sheet has changed since inspection"));
        }
        Ok(())
    }
}

impl Document for PadDocument<'_> {
    fn rows(&self) -> Vec<Row> {
        self.pad
            .catalogue()
            .entries()
            .iter()
            .filter_map(|e| e.call().map(|c| Row { id: e.id, name: e.name, example: c.example, reads: c.reads() }))
            .collect()
    }

    fn inspect(&mut self, query: Query<'_>) -> Result<Inspection, Refusal> {
        Self::inspect(self, query)
    }

    fn measure(&mut self, scope: &Scope, row: &str, args: &Value) -> Result<Measured, Refusal> {
        self.check(scope)?;
        let units = inspect::sheet(self.pad.book(), &scope.sheet).map(|s| s.units()).unwrap_or("paper_mm");
        let args = json::parse(&args.to_string()).map_err(|e| refuse("bad_request", e.to_string()))?;
        let values = self.pad.measure(row, &args).map_err(refusal)?;
        let values = values.iter().map(|m| measurement(m, units)).collect();
        Ok(Measured { scope: scope.clone(), values: Value::Array(values) })
    }

    fn propose(&mut self, scope: &Scope, request: &Value) -> Result<Proposed, Refusal> {
        self.check(scope)?;
        let request: Request =
            json::from_str(&request.to_string()).map_err(|e| refuse("bad_request", e.to_string()))?;
        self.proposed = None;
        let p = self.pad.call(&request.id, &request.args, request.checks).map_err(refusal)?;
        let edits_target_sheet = p.edits.iter().all(|edit| match edit {
            Edit::Add { sheet, .. }
            | Edit::Place { sheet, .. }
            | Edit::Reshape { sheet, .. }
            | Edit::RebuildPath { sheet, .. }
            | Edit::StyleSheet { sheet, .. }
            | Edit::ScaleSheet { sheet, .. } => sheet.0 == scope.sheet,
            _ => false,
        });
        if !edits_target_sheet {
            return Err(refuse("out_of_scope", "the call attempted edits outside the scoped drafting operation"));
        }
        let mut record = decode_record(p)?;
        record["sheet"] = json!(scope.sheet);
        check_size(&record.to_string())?;
        self.proposed = Some((scope.clone(), p.id.clone()));
        let summary = summary(&request.id, &scope.sheet, p, &record);
        Ok(Proposed { id: p.id.clone(), scope: scope.clone(), ok: p.ok(), record, summary })
    }

    fn commit(&mut self, scope: &Scope, id: &str) -> Result<u64, Refusal> {
        self.check(scope)?;
        let (expected_scope, expected_id) =
            self.proposed.as_ref().ok_or_else(|| refuse("nothing_proposed", "nothing proposed on this connection"))?;
        if expected_scope != scope || expected_id != id {
            return Err(refuse("superseded", "the approval does not identify this connection's latest proposal"));
        }
        self.pad.commit_proposal(scope.revision, id).map_err(refusal)?;
        self.proposed = None;
        Ok(self.pad.revision())
    }
}

/// `line on sheet-1: makes 1 item (length 50); 1 check passed.`
fn summary(row: &str, sheet: &str, p: &Proposal, record: &Value) -> String {
    let made: Vec<_> = p.made().map(|(id, _)| id).collect();
    let changed = p.changed.iter().filter(|c| !made.contains(&&c.id)).count();
    let mut effects: Vec<_> = [("makes", made.len()), ("changes", changed), ("removes", p.removed().count())]
        .into_iter()
        .filter(|&(_, n)| n > 0)
        .map(|(verb, n)| format!("{verb} {}", count(n, "item")))
        .collect();
    let lengths: Vec<_> =
        record["made"].as_array().into_iter().flatten().filter_map(|m| m["length"].as_f64()).collect();
    if let (Some(makes), false) = (effects.first_mut().filter(|_| !made.is_empty()), lengths.is_empty()) {
        let shown: Vec<_> = lengths.iter().take(6).map(|&l| short(l)).collect();
        let more = if lengths.len() > 6 { ", …" } else { "" };
        let noun = if lengths.len() == 1 { "length" } else { "lengths" };
        makes.push_str(&format!(" ({noun} {}{more})", shown.join(", ")));
    }
    if let Some(paper) = &p.paper {
        let size = paper.rect.map_or_else(
            || "endless paper".to_owned(),
            |r| {
                let size = r.max - r.min;
                format!("{} × {} mm", short(size.x), short(size.y))
            },
        );
        let scale =
            paper.anchor.world_per_unit().map_or_else(|| " without a model scale".into(), |n| format!(" at 1:{n}"));
        effects.push(format!("sets {size}{scale}"));
    }
    if effects.is_empty() {
        effects.push("changes nothing".into());
    }
    let unresolved = p.changed.iter().filter(|c| matches!(&c.body, Body::Dimension(d) if d.unresolved)).count();
    if unresolved > 0 {
        effects.push(format!("leaves {} unresolved", count(unresolved, "dimension")));
    }
    let failed: Vec<_> = p.verdicts.iter().filter(|v| !v.ok()).map(failure).collect();
    let checks = match (p.verdicts.len(), failed.len()) {
        (0, _) => "no checks".to_owned(),
        (n, 0) => format!("{} passed", count(n, "check")),
        (n, f) => format!("{f} of {} failed: {}", count(n, "check"), failed.join("; ")),
    };
    format!("{row} on {sheet}: {}; {checks}.", effects.join(", "))
}

fn failure(v: &Verdict) -> String {
    match v.is {
        Some(is) => format!("item {} is {is} long, not {}", v.check.item, v.check.length),
        None => format!("item {} has no length", v.check.item),
    }
}

/// To a thousandth of a sheet unit, the way a person reads a length.
fn short(length: f64) -> String {
    format!("{}", (length * 1000.0).round() / 1000.0)
}

fn count(n: usize, noun: &str) -> String {
    if n == 1 { format!("1 {noun}") } else { format!("{n} {noun}s") }
}

fn check_size(text: &str) -> Result<(), Refusal> {
    if text.len() > MAX_RECORD_BYTES {
        return Err(refuse("record_too_large", "the document record exceeds 16 KiB"));
    }
    Ok(())
}

fn decode_record(record: &impl ToJson) -> Result<Value, Refusal> {
    let text = json::to_string(record);
    check_size(&text)?;
    serde_json::from_str(&text).map_err(|e| refuse("bad_record", e.to_string()))
}

fn refuse(code: &'static str, message: impl Into<String>) -> Refusal {
    Refusal { code, message: message.into() }
}

fn refusal(e: PadError) -> Refusal {
    let code = match &e {
        PadError::UnknownTool(_) => "unknown_row",
        PadError::NoSheet(_) => "no_sheet",
        PadError::Format(_) => "bad_request",
        PadError::Edit(_) => "refused_by_book",
        PadError::Invalid(_) => "invalid",
        PadError::Proposal(why) => why.code(),
        PadError::Call(_) => "refused",
    };
    refuse(code, e.to_string())
}

/// One exact value as the agent reads it, in the sheet's units (an area in their square).
fn measurement(m: &Measure, units: &str) -> Value {
    let (value, units) = match m.value {
        Quantity::Length(x) => (json!(x), units.to_owned()),
        Quantity::Area(a) => (json!(a), format!("{units}^2")),
        Quantity::Point(p) => (json!([p.x, p.y]), units.to_owned()),
    };
    json!({"name": m.name, "value": value, "units": units, "method": "exact"})
}
