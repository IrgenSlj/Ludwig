//! The document as the agent sees it: the rows it can call, a dry proposal with checks, and a commit that names the
//! proposal and its base revision. One adapter per kernel; the 2D one is [`crate::pad`].
//!
//! Requests and records are JSON because they come from a model and go back to it. The adapter owns their meaning:
//! the port names no row, reference kind or check kind.

use serde_json::Value;

/// A row an agent can call.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Row {
    /// The command's stable id.
    pub id: &'static str,
    pub name: &'static str,
    /// An argument object in the row's own JSON format.
    pub example: &'static str,
}

/// A dry call's answer as the agent reads it.
#[derive(Clone, Debug, PartialEq)]
pub struct Proposed {
    pub id: String,
    /// The revision it was made on; the commit names it.
    pub base: u64,
    /// Every check met. Only then can it be committed.
    pub ok: bool,
    /// The kernel's own record of it: what it makes and changes, and a verdict per check.
    pub record: Value,
}

/// Why the document said no: a code the kernel names, and its message.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Refusal {
    pub code: &'static str,
    pub message: String,
}

/// A drawing an agent can change, one writer at a time.
pub trait Document {
    /// Moves with each change, whoever made it.
    fn revision(&self) -> u64;

    /// The rows with a call, in the catalogue's order.
    fn rows(&self) -> Vec<Row>;

    /// Runs a row's call dry: `{"id": row, "args": {...}, "checks": [...]}`. The answer replaces any earlier one.
    fn propose(&mut self, request: &Value) -> Result<Proposed, Refusal>;

    /// Commits the proposal `id` made on `base`, and gives the new revision. Refused once the document has changed
    /// since, the proposal was replaced, or a check failed.
    fn commit(&mut self, base: u64, id: &str) -> Result<u64, Refusal>;
}
