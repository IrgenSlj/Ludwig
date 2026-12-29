//! Several rows in one call (G4): each runs on the book as the rows before it leave it, and all of them are one proposal, one
//! yes and one undo, or none is; one with nothing to change is passed over and told. A later row names what an earlier one
//! made: `"step:0"` is the first thing the first row made, `"step:0.2"` its third; `"sheet": "step:0"` draws on a figure
//! made there.

use super::call::{InSight, ProposalRefusal, Ran, Request};
use super::{Look, Pad, PadError};
use ludwig_book::card::joined;
use ludwig_book::edit::{self, Edit, History, Stamp};
use ludwig_book::json::{Error, Fields, FromJson, Key, Value};
use ludwig_book::model::{Book, SheetId};

/// What begins the name of a thing that an earlier row of the call makes.
const MADE: &str = "step:";

/// The arguments that are a person's words and never the name of a thing.
const WORDS: [&str; 3] = ["text", "name", "rename"];

/// A row of a call after its first.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub id: String,
    pub args: Value,
    pub layer: Option<String>,
    /// How its new marks look, where that is not their layer's.
    pub look: Option<Look>,
    /// The figure it draws on, made by an earlier row; else the active sheet.
    pub sheet: Option<String>,
}

/// `{"id": "extrude", "args": {"outline": "step:0", "depth": 90}, "layer": "Walls", "sheet": "step:0"}`.
impl FromJson for Step {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let (layer, look, sheet) = (f.opt("layer")?, f.opt("look")?, f.opt("sheet")?);
        Ok(Step { id: f.req("id")?, args: f.or("args", Value::Null)?, layer, look, sheet })
    }
}

/// A program's call with the rows that follow in the same step. The checks are the whole call's.
#[derive(Clone, Debug, PartialEq)]
pub struct Steps {
    pub first: Request,
    /// How the first row's new marks look, where that is not their layer's.
    pub look: Option<Look>,
    pub then: Vec<Step>,
}

impl From<Request> for Steps {
    fn from(first: Request) -> Self {
        Self { first, look: None, then: Vec::new() }
    }
}

/// A [`Request`] with `"look": {...}` and `"then": [...]`.
impl FromJson for Steps {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Self { first: Request::read(v)?, look: f.opt("look")?, then: f.or("then", Vec::new())? })
    }
}

impl Steps {
    /// Its rows in one line, each once and as `called` names it: `rectangle, extrude`, or `line ×8, text`.
    pub fn rows<'a>(&'a self, called: impl Fn(&'a str) -> &'a str) -> String {
        let mut all: Vec<(&str, usize)> = Vec::new();
        for id in std::iter::once(&self.first.id).chain(self.then.iter().map(|s| &s.id)) {
            let name = called(id);
            match all.iter_mut().find(|(known, _)| *known == name) {
                Some((_, times)) => *times += 1,
                None => all.push((name, 1)),
            }
        }
        let told = |(name, times)| if times == 1 { String::from(name) } else { format!("{name} ×{times}") };
        joined(&all.into_iter().map(told).collect::<Vec<_>>(), ", ")
    }
}

/// What a row made, by id, in the order `"step:0"`, `"step:0.1"` names them: items of the sheets there were, then parts,
/// then sheets, then the rest.
pub(super) fn made(edits: &[Edit], before: &Book) -> Vec<String> {
    let mut all: Vec<(u8, &str)> = Vec::new();
    for edit in edits {
        all.push(match edit {
            Edit::Add { sheet, id, .. } if before.sheet(sheet).is_some() => (0, &id.0),
            Edit::AddPart { id, .. } => (1, &id.0),
            Edit::AddSheet { id, .. } | Edit::AddView { id, .. } => (2, &id.0),
            Edit::AddLayer { id, .. } => (3, &id.0),
            Edit::AddPrint { id, .. } => (3, &id.0),
            Edit::AddEye { id, .. } => (3, &id.0),
            Edit::AddType { id, .. } => (3, &id.0),
            Edit::AddLevel { id, .. } => (3, &id.0),
            Edit::AddGrid { id, .. } => (3, &id.0),
            _ => continue,
        });
    }
    (0..4).flat_map(|rank| all.iter().filter(move |(r, _)| *r == rank).map(|(_, id)| (*id).to_owned())).collect()
}

/// The thing `name` stands for, where it names one that an earlier row made.
pub(super) fn named(name: &str, made: &[Vec<String>]) -> Result<Option<String>, String> {
    let Some(at) = name.strip_prefix(MADE) else { return Ok(None) };
    let (step, nth) = at.split_once('.').unwrap_or((at, "0"));
    let (Ok(step), Ok(nth)) = (step.parse::<usize>(), nth.parse::<usize>()) else {
        return Ok(None);
    };
    let of = made.get(step).ok_or_else(|| format!("`{name}`: no earlier step has this number; the first is 0"))?;
    of.get(nth).cloned().map(Some).ok_or_else(|| format!("`{name}`: that step makes {} of them", of.len()))
}

/// The arguments with each such name replaced by the id.
pub(super) fn filled(args: &Value, made: &[Vec<String>]) -> Result<Value, String> {
    Ok(match args {
        Value::Str(s) => named(s, made)?.map_or_else(|| args.clone(), Value::Str),
        Value::Arr(all) => Value::Arr(all.iter().map(|v| filled(v, made)).collect::<Result<_, _>>()?),
        Value::Obj(all) => {
            let field = |(k, v): &(Key, Value)| -> Result<_, String> {
                let words = WORDS.contains(&&**k);
                Ok((k.clone(), if words { v.clone() } else { filled(v, made)? }))
            };
            Value::Obj(all.iter().map(field).collect::<Result<_, _>>()?)
        }
        _ => args.clone(),
    })
}

/// Whether two books hold the same marks and solids.
fn alike(a: &Book, b: &Book) -> bool {
    let marks = |b: &Book| -> Vec<_> {
        let items = b.sheets.iter().flat_map(|s| &s.items);
        items.map(|i| (i.meta.id.clone(), i.meta.deleted, i.body.clone(), i.place)).collect()
    };
    marks(a) == marks(b) && a.parts.iter().map(|p| &p.def).eq(b.parts.iter().map(|p| &p.def))
}

impl Pad {
    /// Runs the rows in turn and gives their edits as one step's.
    pub(super) fn run_steps(&mut self, steps: &Steps) -> Result<Ran, PadError> {
        let first = &steps.first;
        if steps.then.is_empty() {
            let mut ran = self.run_step(first.layer.as_deref(), steps.look.as_ref(), &first.id, &first.args)?;
            ran.made.push(made(&ran.edits, &self.book));
            return Ok(ran);
        }
        // Each row reads the book as the ones before left it: a copy, with what is derived from it.
        let (book, seen, cache) = (self.book.clone(), self.standing_on(), std::mem::take(&mut self.cache));
        let ran = self.run_each(steps, &seen);
        let left = std::mem::replace(&mut self.book, book);
        (self.sheet, self.view, self.mode, self.cache) = (seen.sheet, seen.view, seen.mode, cache);
        let ran = ran?;
        let mut whole = self.book.clone();
        edit::commit(&mut whole, &mut History::default(), ran.edits.clone(), Stamp { nonce: 0, at_ms: 0 })
            .map_err(|e| PadError::Edit(e.to_string()))?;
        // What hangs on a mark follows at the end of a step, so a row that changed it in between would be overruled.
        if !alike(&left, &whole) {
            return Err(PadError::Call(
                "a step changes what follows a mark of an earlier step: send that one as a call of its own".into(),
            ));
        }
        Ok(ran)
    }

    fn run_each(&mut self, steps: &Steps, seen: &InSight) -> Result<Ran, PadError> {
        let active = &seen.sheet;
        let mut all = Ran::default();
        let mut things: Vec<Vec<String>> = Vec::new();
        let first = &steps.first;
        let first = (&first.id, &first.args, &first.layer, &steps.look, &None);
        let then = steps.then.iter().map(|s| (&s.id, &s.args, &s.layer, &s.look, &s.sheet));
        for (n, (id, args, layer, look, on)) in std::iter::once(first).chain(then).enumerate() {
            let fault = |why: String| PadError::Step(n, format!("step {n}, {id}: {why}"));
            let args = filled(args, &things).map_err(fault)?;
            let sheet = match on.as_deref() {
                None => active.clone(),
                Some(on) => match named(on, &things).map_err(fault)? {
                    Some(made) => SheetId(made),
                    None if on == active.0 => active.clone(),
                    None => return Err(fault("`sheet` names a figure of an earlier step, as step:0".into())),
                },
            };
            if self.book.sheet(&sheet).is_none() {
                return Err(fault("`sheet` names no sheet".into()));
            }
            self.stand_on(sheet, seen);
            let ran = match self.run_step(layer.as_deref(), look.as_ref(), id, &args) {
                Ok(ran) => ran,
                // What it asks for is so already: the others are no worse for it.
                Err(PadError::Proposal(ProposalRefusal::Empty)) => {
                    all.notes.push(format!("step {n}, {id}: nothing to change"));
                    things.push(Vec::new());
                    continue;
                }
                Err(PadError::Call(why)) => return Err(fault(why)),
                Err(e) => return Err(fault(e.to_string())),
            };
            things.push(made(&ran.edits, &self.book));
            edit::commit(&mut self.book, &mut History::default(), ran.edits.clone(), Stamp { nonce: 0, at_ms: 0 })
                .map_err(|e| fault(e.to_string()))?;
            all.add(ran);
        }
        if all.edits.is_empty() {
            return Err(PadError::Proposal(ProposalRefusal::Empty));
        }
        all.made = things;
        Ok(all)
    }
}
