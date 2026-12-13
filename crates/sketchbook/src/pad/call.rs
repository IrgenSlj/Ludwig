//! Calls: a command row's batch run by a program as one call (D5, `docs/PLANE.md` 3.2).
//!
//! A call is dry. Its edits are committed to a copy of the book, so the proposal knows they will be taken, and the
//! session keeps it. The proposal gives:
//! - the items the call would make;
//! - their exact lengths;
//! - a verdict on each check sent with it.
//!
//! The commit is a second call naming the proposal's base revision. Once the book has changed it is refused as
//! stale, and the program calls again on the book as it is.

use super::{Effects, Pad, PadError};
use crate::edit::{self, Edit, History, Stamp};
use crate::json::{Error, Fields, FromJson, Out, ToJson, Value};
use crate::model::{Body, ItemId};
use crate::tool::Cx;
use crate::tool::catalogue::Kind;
use ludwig_math::tol::RESOLUTION;

/// What one of the items a call makes should measure.
#[derive(Clone, Debug, PartialEq)]
pub struct Check {
    /// The made item, counted from 0 in the order the call makes them.
    pub item: usize,
    /// Its length in sheet units, met within the model's resolution.
    pub length: f64,
}

/// A check and what the item measures: `None` when there is no such item or it has no length.
#[derive(Clone, Debug, PartialEq)]
pub struct Verdict {
    pub check: Check,
    pub is: Option<f64>,
}

impl Verdict {
    pub fn ok(&self) -> bool {
        self.is.is_some_and(|is| (is - self.check.length).abs() <= RESOLUTION)
    }
}

/// A dry call's answer, kept by the session until it is committed or the book changes.
#[derive(Clone, Debug, PartialEq)]
pub struct Proposal {
    /// The revision it was made on: the commit names it.
    pub base: u64,
    pub edits: Vec<Edit>,
    pub verdicts: Vec<Verdict>,
}

impl Proposal {
    /// The items it makes, in order, with their bodies.
    pub fn made(&self) -> impl Iterator<Item = (&ItemId, &Body)> {
        self.edits.iter().filter_map(|e| match e {
            Edit::Add { id, body, .. } => Some((id, body)),
            _ => None,
        })
    }

    /// Every check met.
    pub fn ok(&self) -> bool {
        self.verdicts.iter().all(Verdict::ok)
    }
}

/// A path's exact length: the sum of its curves'.
fn length(body: &Body) -> Option<f64> {
    match body {
        Body::Path(p) => Some(p.path.curves().iter().map(|c| c.length()).sum()),
        _ => None,
    }
}

impl Pad {
    /// Runs the row `id`'s call on the active sheet, dry: the book stays as it is. The answer is kept for
    /// [`Pad::commit_proposal`], in place of any earlier one.
    pub fn call(&mut self, id: &str, args: &Value, checks: Vec<Check>) -> Result<&Proposal, PadError> {
        self.proposal = None;
        let entry = self.catalogue.find(id).ok_or_else(|| PadError::UnknownTool(id.to_owned()))?;
        let Kind::Plug(plug) = entry.kind else { return Err(PadError::Invalid("the row takes no call")) };
        let call = plug.call.ok_or(PadError::Invalid("the row takes no call"))?;
        let mut cx = Cx {
            book: &self.book,
            cache: &mut self.cache,
            sheet: &self.sheet,
            style: self.style,
            units_per_px: 1.0 / self.view.px_per_unit,
            ids: &mut self.ids,
            guide: crate::model::Guide::Hand,
        };
        let edits = call(args, &mut cx).map_err(PadError::Call)?;
        if edits.is_empty() {
            return Err(PadError::Invalid("the call makes nothing"));
        }
        // The same commit the proposal's will be, on a copy.
        let mut copy = self.book.clone();
        edit::commit(&mut copy, &mut History::default(), edits.clone(), Stamp { nonce: 0, at_ms: 0 })
            .map_err(|e| PadError::Edit(e.to_string()))?;
        let made: Vec<Option<f64>> = edits
            .iter()
            .filter_map(|e| if let Edit::Add { body, .. } = e { Some(length(body)) } else { None })
            .collect();
        let verdicts =
            checks.into_iter().map(|check| Verdict { is: made.get(check.item).copied().flatten(), check }).collect();
        Ok(self.proposal.insert(Proposal { base: self.revision, edits, verdicts }))
    }

    /// The last dry call's answer, while it can still be committed.
    pub fn proposal(&self) -> Option<&Proposal> {
        self.proposal.as_ref().filter(|p| p.base == self.revision)
    }

    /// Commits the proposal made on `base`. Refused, the book unchanged, once the book has changed since.
    pub fn commit_proposal(&mut self, base: u64) -> Result<Effects, PadError> {
        if base != self.revision {
            return Err(PadError::Invalid("stale: the book has changed since the proposal"));
        }
        let p = self.proposal.take().filter(|p| p.base == base).ok_or(PadError::Invalid("nothing proposed"))?;
        if !self.commit(p.edits) {
            return Err(PadError::Invalid("refused by the book"));
        }
        Ok(self.finish_call())
    }
}

/// A program's call as it sends it: the row, its arguments and the checks.
#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    pub id: String,
    pub args: Value,
    pub checks: Vec<Check>,
}

/// `{"id": "line", "args": {...}, "checks": [...]}`; no arguments read as null, no checks as none.
impl FromJson for Request {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Request { id: f.req("id")?, args: f.or("args", Value::Null)?, checks: f.or("checks", Vec::new())? })
    }
}

/// `{"item": 0, "length": 3000}`.
impl FromJson for Check {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let item: u32 = f.req("item")?;
        Ok(Check { item: item as usize, length: f.req("length")? })
    }
}

/// The check with `"is"` (null when nothing measures) and `"ok"`.
impl ToJson for Verdict {
    fn write(&self, out: &mut Out) {
        let mut o = out.obj();
        o.field("item", &self.check.item).field("length", &self.check.length).field("is", &self.is);
        o.field("ok", &self.ok());
    }
}

/// `{"base", "made": [{"id", "body", "length"}], "checks", "ok"}`.
impl ToJson for Proposal {
    fn write(&self, out: &mut Out) {
        struct Made<'a>(&'a ItemId, &'a Body);
        impl ToJson for Made<'_> {
            fn write(&self, out: &mut Out) {
                let mut o = out.obj();
                o.field("id", &self.0.0).field("body", self.1).field_if(
                    length(self.1).is_some(),
                    "length",
                    &length(self.1),
                );
            }
        }
        let made: Vec<Made> = self.made().map(|(id, b)| Made(id, b)).collect();
        let mut o = out.obj();
        o.field("base", &self.base).field("made", &made).field("checks", &self.verdicts).field("ok", &self.ok());
    }
}
