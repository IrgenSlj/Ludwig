//! The document as the agent sees it. The native host carries the read scope and approves a specific proposal.

use serde_json::{Map, Value};

/// A row an agent can call.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Row {
    pub id: &'static str,
    pub name: &'static str,
    /// An argument object in the row's own JSON format.
    pub example: &'static str,
    /// It reads and keeps nothing: `measure` runs it, not `propose`.
    pub reads: bool,
}

/// What the window that shows the drawing is asked for; what is None stays as it is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Views<'a> {
    pub shape: Option<&'a str>,
    /// Each a sheet's id or a view's name.
    pub show: Option<Vec<&'a str>>,
    /// What the solids look like in them, by `ludwig_book::dress::Style`; or in all that are in sight.
    pub look: Option<&'a str>,
    /// The first view of 3D goes round so many degrees, about the part `about` or about all of them.
    pub orbit: Option<f64>,
    pub about: Option<&'a str>,
    /// How long the way there takes, or the way round.
    pub seconds: Option<f64>,
    /// A clean picture of the sheet or the view of 3D of this name, in sight or not, so many px wide and high.
    pub picture: Option<(&'a str, [u64; 2])>,
    /// The lowest x and y and the highest of a part of a sheet, for its picture; or with z, a box of the model.
    pub within: Option<Vec<f64>>,
}

/// Takes the picture out of an answer: a host hands it on as a picture, and where a model reads text alone it is left out.
pub fn picture(answer: &mut Value) -> Option<String> {
    match answer.as_object_mut()?.remove("picture")? {
        Value::String(png) => Some(png),
        _ => None,
    }
}

/// Where a read took place. The session identifier is local to the running host.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Scope {
    pub session: u64,
    pub revision: u64,
    pub sheet: String,
}

/// Read the sheet stack or items on the active sheet. Item details are bounded geometry summaries.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Query<'a> {
    Sheets {
        offset: usize,
    },
    Items {
        offset: usize,
    },
    /// The items of the active sheet, or all the solids, that say what each step wants, as `ludwig_book::sift::Asked` reads it, and
    /// what they could be narrowed by next.
    Like {
        offset: usize,
        like: &'a Value,
        solids: bool,
    },
    Item {
        id: &'a str,
    },
    /// The parts of the whole book, or those that answer a question, as `ludwig_book::facts::Question` reads it.
    Parts {
        offset: usize,
        asks: Option<&'a Value>,
    },
    /// The levels of the whole book, and its grid.
    Levels {
        offset: usize,
    },
    /// The layers of the whole book.
    Layers {
        offset: usize,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Inspection {
    pub scope: Scope,
    pub record: Value,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Proposed {
    pub id: String,
    pub scope: Scope,
    /// Every check met. Only then can it be committed.
    pub ok: bool,
    /// It takes something out of the project: it waits for the person's yes, whatever the host allows.
    pub deletes: bool,
    /// The kernel's own record of what it makes and changes, and a verdict per check.
    pub record: Value,
    /// One line for the person who approves it: what it makes, changes and removes, and its checks.
    pub summary: String,
}

/// A reading's exact values on the scope it read: `[{"name", "value", "units", "method"}]`.
#[derive(Clone, Debug, PartialEq)]
pub struct Measured {
    pub scope: Scope,
    pub values: Value,
}

/// Why the document said no: a stable code and a message.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Refusal {
    pub code: &'static str,
    pub message: String,
    /// Which step of a call of several: 0 is the first.
    pub step: Option<usize>,
}

impl Refusal {
    /// A commit named another proposal. A model can misspell a long id, so the answer spells the right one.
    pub(crate) fn superseded(latest: &str) -> Self {
        Self { code: "superseded", message: format!("this connection's latest proposal is `{latest}`"), step: None }
    }
}

fn no_window() -> Refusal {
    Refusal { code: "no_window", message: "no window shows this drawing".into(), step: None }
}

/// The drawing port over a single writer.
pub trait Document {
    fn rows(&self) -> Vec<Row>;

    /// The sheet worked on, as last read.
    fn sheet(&self) -> String;

    /// Work on another sheet from here on. In a drawing a person has open, their window stays where it is.
    fn open(&mut self, sheet: &str) -> Result<(), Refusal>;

    fn inspect(&mut self, query: Query<'_>) -> Result<Inspection, Refusal>;

    /// Read the reading row `row` on the inspected scope. The document stays as it is, and so does any proposal.
    fn measure(&mut self, scope: &Scope, row: &str, args: &Value) -> Result<Measured, Refusal>;

    /// Run `{"id": row, "args": {...}, "checks": [...], "layer": name}` dry on the inspected scope.
    fn propose(&mut self, scope: &Scope, request: &Value) -> Result<Proposed, Refusal>;

    /// Whether the document itself asks the person before a proposal that deletes is committed, as an open page does.
    fn asks(&self) -> bool {
        false
    }

    /// Has the window that shows the drawing look as `asked`. Answers what is in sight, `{"shape", "show"}`, a `"note"` where
    /// that is not what was asked, and a `"picture"` as PNG or JPEG in base64 ([`picture`]).
    fn views(&mut self, _asked: &Views) -> Result<Value, Refusal> {
        Err(no_window())
    }

    /// The settings of the person whose window shows the drawing, all or the one named, which is set first to `to` or as at first.
    fn settings(&mut self, _id: Option<&str>, _to: Option<&str>, _reset: bool) -> Result<Value, Refusal> {
        Err(no_window())
    }

    /// What the last commit did beyond what the call `asked` for, by name; told once.
    fn effects(&mut self, _asked: &str) -> Map<String, Value> {
        Map::new()
    }

    /// The program that makes the next call, as it calls itself: the window shows it to the person, and its words are for it.
    fn called_by(&mut self, _program: &str) {}

    /// What the person wrote to the program in their window since it was told last.
    fn person_says(&mut self) -> Vec<String> {
        Vec::new()
    }

    /// Says something to the person in their window, with answers for them to press, or a plan for them to start, and waits for what they write or not. True when it waited and nothing
    /// came; what came is in [`Document::person_says`].
    fn talk(
        &mut self,
        _say: Option<&str>,
        _steps: &[String],
        _choices: &[String],
        _wait: bool,
    ) -> Result<bool, Refusal> {
        Err(no_window())
    }

    /// Returns an already-published receipt when the host retains one for this proposal.
    fn receipt(&mut self, _id: &str) -> Result<Option<u64>, Refusal> {
        Ok(None)
    }

    /// Commit the proposal approved by the host. A changed scope, supersession, or failed check refuses the edit.
    fn commit(&mut self, scope: &Scope, id: &str) -> Result<u64, Refusal>;
}
