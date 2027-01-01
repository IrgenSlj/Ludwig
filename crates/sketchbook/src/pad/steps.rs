//! Several rows in one call (G4): each runs on the book as the rows before it leave it, and all of them are one proposal, one
//! yes and one undo, or none is; one with nothing to change is passed over and told. A later row names what an earlier one
//! made: `"step:0"` is the first thing the first row made, `"step:0.2"` its third; `"sheet": "step:0"` draws on a figure
//! made there.

use super::call::{InSight, ProposalRefusal, Ran, Request};
use super::weight::only_takes;
use super::{Look, Pad, PadError};
use crate::tool::catalogue::{Came, Over, Rows};
use crate::tool::{self, Outcome};
use ludwig_book::cache::Cache;
use ludwig_book::card::joined;
use ludwig_book::edit::{self, Edit, History, Stamp};
use ludwig_book::json::{Error, Fields, FromJson, Key, Value};
use ludwig_book::model::{Anchor, Book, ItemId, Meta, PartId, Sheet, SheetId};
use ludwig_book::used::UseDef;
use ludwig_book::views::VIEWS;
use ludwig_book::{placed, views};

/// What begins the name of a thing that an earlier row of the call makes.
const MADE: &str = "step:";

/// The arguments that are a person's words and never the name of a thing, and those that name things of their own.
const WORDS: [&str; 4] = ["text", "name", "rename", "steps"];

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

/// `{"id": "extrude", "args": {"outline": "step:0", "depth": 90}, "layer": "Walls", "sheet": "step:0"}`; a recipe says `row` for the
/// id, as an agent does.
impl FromJson for Step {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let (layer, look, sheet) = (f.opt("layer")?, f.opt("look")?, f.opt("sheet")?);
        let id = f.opt("row")?.map_or_else(|| f.req("id"), Ok)?;
        Ok(Step { id, args: f.or("args", Value::Null)?, layer, look, sheet })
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
            Edit::AddRecipe { id, .. } => (3, &id.0),
            _ => continue,
        });
    }
    (0..4).flat_map(|rank| all.iter().filter(move |(r, _)| *r == rank).map(|(_, id)| (*id).to_owned())).collect()
}

/// The lines, solids and drawings that come of a run, in turn: each run of the same steps makes as many. What the project has once, as a
/// layer or a view of its own, only the first one makes.
fn came(edits: &[Edit]) -> Vec<String> {
    let of = |edit: &Edit| match edit {
        Edit::Add { id, .. } => Some(id.0.clone()),
        Edit::AddPart { id, .. } => Some(id.0.clone()),
        Edit::AddSheet { id, .. } => Some(id.0.clone()),
        _ => None,
    };
    edits.iter().filter_map(of).collect()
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

/// Whether two books hold the same marks and solids. What a view shows of the lines of other drawings is none of its marks.
fn alike(a: &Book, b: &Book) -> bool {
    let marks = |b: &Book| -> Vec<_> {
        let items = b.sheets.iter().flat_map(Sheet::own);
        items.map(|i| (i.meta.id.clone(), i.body.clone(), i.place)).collect()
    };
    marks(a) == marks(b) && a.parts.iter().map(|p| &p.def).eq(b.parts.iter().map(|p| &p.def))
}

impl Pad {
    /// Runs the rows in turn and gives their edits as one step's.
    pub(super) fn run_steps(&mut self, steps: &Steps) -> Result<Ran, PadError> {
        let first = &steps.first;
        if steps.then.is_empty() {
            let mut ran = self.run_step(first.layer.as_deref(), steps.look.as_ref(), &first.id, &first.args)?;
            if ran.made.is_empty() {
                ran.made.push(made(&ran.edits, &self.book));
            }
            return Ok(ran);
        }
        let Request { id, args, layer, .. } = first.clone();
        let first = Step { id, args, layer, look: steps.look, sheet: None };
        self.run_list(&[&[first][..], &steps.then].concat(), &[])
    }

    /// The outcome of a tool that gives the arguments of its row in place of edits: what a program's call of it makes.
    pub(super) fn ran(&mut self, mut out: Outcome) -> Outcome {
        if let Some(args) = out.tries.take() {
            return self.as_tried(&args).unwrap_or(out);
        }
        let Some(args) = out.runs.take() else { return out };
        match self.run_step(None, None, self.entry.cmd.id, &args) {
            Ok(ran) => {
                let said: Vec<String> = out.said.into_iter().chain(ran.notes).collect();
                out.said = (!said.is_empty()).then(|| joined(&said, " · "));
                out.edits = ran.edits;
            }
            // The tool keeps what it holds, to be put right.
            Err(why) => (out.refusal, out.said, out.done) = (Some(why.to_string().into()), None, false),
        }
        out
    }

    /// What the tool shows of what its command would make. Of one that cannot be run it shows nothing: placed, it says why.
    fn as_tried(&mut self, args: &Value) -> Option<Outcome> {
        let book = self.apart(|pad| {
            let ran = pad.run_step(None, None, pad.entry.cmd.id, args).ok()?;
            let mut book = pad.book.clone();
            take_dry(&mut book, &ran).ok()?;
            Some(book)
        })?;
        let mut cache = Cache::default();
        Some(self.tool.tried(&mut tool::Cx { book: &book, cache: &mut cache, ..cx!(self, self.entry) }))
    }

    /// Runs the rows that a row stands for: a recipe's, or each list that one is tried with.
    pub(super) fn run_rows(&mut self, rows: Rows) -> Result<Ran, PadError> {
        // The step of a recipe is no step of the call.
        let of = |called: &str, e: PadError| match e {
            PadError::Step(_, why) | PadError::Call(why) => PadError::Call(format!("{called}: {why}")),
            e => e,
        };
        let read = |rows: &[Value]| {
            let rows: Result<Vec<Step>, Error> = rows.iter().map(Step::read).collect();
            rows.map_err(|e| PadError::Call(e.to_string()))
        };
        match rows {
            Rows::Run { called, steps, over, used } => {
                let steps = read(&steps)?;
                let mut ran = self.apart(|pad| pad.run_list(&steps, &over)).map_err(|e| of(&called, e))?;
                // For a row after it they are one row's.
                ran.made = vec![std::mem::take(&mut ran.stays)];
                // One that runs in another is made anew with that one.
                ran.edits.retain(|edit| !matches!(edit, Edit::AddUse { .. }));
                let def = UseDef { made: ran.things.iter().map(|(_, id)| id.clone()).collect(), ..used };
                ran.edits.push(Edit::AddUse { id: self.ids.used(&self.book), def });
                Ok(ran)
            }
            Rows::Try { each, edits, proof } => {
                let seen = self.standing_on();
                let (on, mut holds) = proof.map(|proof| (proof.on, proof.holds)).unzip();
                self.stand_on(on.unwrap_or_else(|| seen.sheet.clone()), &seen);
                let mut all = each.into_iter();
                let notes = all.try_fold(Vec::new(), |mut notes, (called, steps)| {
                    let steps = read(&steps)?;
                    let (book, made) = self.apart(|pad| pad.tried(&steps)).map_err(|e| of(&called, e))?;
                    notes.extend(holds.take().map(|holds| holds(&book, &made)).unwrap_or_default());
                    Ok(notes)
                });
                self.stand_on(seen.sheet.clone(), &seen);
                let notes = notes?;
                if edits.is_empty() {
                    return Err(PadError::Proposal(ProposalRefusal::Empty));
                }
                Ok(Ran { edits, notes, ..Ran::default() })
            }
            Rows::Again { called, on, runs: [was, now], mut over, mut settle } => {
                let (was, now) = (read(&was)?, read(&now)?);
                let seen = self.standing_on();
                let ran = |pad: &mut Self, steps: &[Step], over: &[Over]| {
                    pad.stand_on(on.clone(), &seen);
                    let came = pad.apart(|pad| pad.came(steps, over)).map_err(|e| of(&called, e));
                    pad.stand_on(seen.sheet.clone(), &seen);
                    came
                };
                let mut first = ran(self, &was, &over)?;
                if let Some(there) = settle.elsewhere(&self.book, &first).map_err(PadError::Call)? {
                    over = there;
                    first = ran(self, &was, &over)?;
                }
                let second = ran(self, &now, &over)?;
                let (edits, notes) = settle.edits(&self.book, [&first, &second]).map_err(PadError::Call)?;
                let told = "What you changed of it stays as it is. “As the recipe” takes that back.";
                let told = (!notes.is_empty()).then_some(told);
                Ok(Ran { deletes: self.takes_away(&edits), edits, notes, told, ..Ran::default() })
            }
        }
    }

    /// Does this where nothing is drawn or built yet: what lies there would lend a recipe its heights and its names.
    fn apart<T>(&mut self, what: impl FnOnce(&mut Self) -> T) -> T {
        let clear = self.book.cleared(&self.sheet);
        let book = std::mem::replace(&mut self.book, clear);
        let done = what(self);
        self.book = book;
        done
    }

    /// Runs rows for nothing: whether they can, and the solids that come of them. The project as it would be, and what each row made.
    fn tried(&mut self, rows: &[Step]) -> Result<(Book, Vec<Vec<String>>), PadError> {
        let ran = self.run_list(rows, &[])?;
        let mut copy = self.book.clone();
        take_dry(&mut copy, &ran)?;
        self.unbuilt(&copy, false, &[]).map_err(PadError::Call)?;
        Ok((copy, ran.made))
    }

    /// Runs rows for what comes of them, where `over` takes it.
    fn came(&mut self, rows: &[Step], over: &[Over]) -> Result<Came, PadError> {
        let ran = self.run_list(rows, over)?;
        let mut book = self.book.clone();
        take_dry(&mut book, &ran)?;
        Ok(Came { book, edits: ran.edits, things: ran.things })
    }

    /// Runs rows in turn, takes all that they made over, and gives their edits as one step's.
    fn run_list(&mut self, rows: &[Step], over: &[Over]) -> Result<Ran, PadError> {
        // Each row reads the book as the ones before left it: a copy, with what is derived from it.
        let (book, seen, cache) = (self.book.clone(), self.standing_on(), std::mem::take(&mut self.cache));
        let ran = self.run_each(rows, over, &seen);
        let left = std::mem::replace(&mut self.book, book);
        (self.sheet, self.view, self.mode, self.cache) = (seen.sheet, seen.view, seen.mode, cache);
        let ran = ran?;
        let mut whole = self.book.clone();
        take_dry(&mut whole, &ran)?;
        // What hangs on a mark follows at the end of a step, so a row that changed it in between would be overruled.
        if !alike(&left, &whole) {
            return Err(PadError::Call(
                "a step changes what follows a mark of an earlier step: send that one as a call of its own".into(),
            ));
        }
        Ok(ran)
    }

    fn run_each(&mut self, rows: &[Step], over: &[Over], seen: &InSight) -> Result<Ran, PadError> {
        let active = &seen.sheet;
        let mut all = Ran::default();
        let mut things: Vec<Vec<String>> = Vec::new();
        for (n, Step { id, args, layer, look, sheet: on }) in rows.iter().enumerate() {
            let fault = |why: String| PadError::Step(n, format!("step {n}, {id}: {why}"));
            let args = filled(args, &things).map_err(fault)?;
            let sheet = match on.as_deref() {
                None => active.clone(),
                Some(on) => match named(on, &things).map_err(fault)? {
                    Some(made) => SheetId(made),
                    None if on == active.0 => active.clone(),
                    None => self.default_view(on, &mut all).map_err(fault)?,
                },
            };
            if self.book.sheet(&sheet).is_none() {
                return Err(fault("`sheet` names no sheet".into()));
            }
            self.stand_on(sheet, seen);
            let mut ran = match self.run_step(layer.as_deref(), look.as_ref(), id, &args) {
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
            if ran.deletes && only_takes(&ran.edits, &things) {
                // What goes again was never there for the person: no question, and no word of it.
                ran.deletes = false;
                ran.notes.clear();
            }
            things.push(ran.made.pop().unwrap_or_else(|| made(&ran.edits, &self.book)));
            all.things.extend(match std::mem::take(&mut ran.things) {
                own if own.is_empty() => came(&ran.edits).into_iter().map(|id| (vec![n], id)).collect(),
                inner => inner.into_iter().map(|(way, id)| ([&[n], &*way].concat(), id)).collect::<Vec<_>>(),
            });
            take_dry(&mut self.book, &ran).map_err(|e| fault(e.to_string()))?;
            all.add(ran);
        }
        if all.edits.is_empty() {
            return Err(PadError::Proposal(ProposalRefusal::Empty));
        }
        self.stand_on(active.clone(), seen);
        all.stays = things.concat();
        all.stays.retain(|id| stands(&self.book, id));
        for over in over {
            self.take_over(&mut all, over, active)?;
        }
        if !over.is_empty() {
            // What its steps do to each other is no news to who places it, only what it leaves where it was drawn.
            all.notes = self.left_behind(&all.stays, active);
        }
        all.made = things;
        Ok(all)
    }

    /// The drawing of a view that every project has, by what a program calls it. One that nobody has looked at yet is opened.
    fn default_view(&mut self, name: &str, all: &mut Ran) -> Result<SheetId, String> {
        let drawn = VIEWS.iter().find(|view| view.id == name && view.stands().is_some());
        let view = drawn.ok_or("`sheet` names a figure of an earlier step, as step:0, or a view, as front")?;
        if view.of(&self.book).is_none() {
            let args = Value::Obj(vec![("standing".into(), Value::Str(name.to_owned()))]);
            let opened = self.run_step(None, None, "view", &args).map_err(|e| e.to_string())?;
            take_dry(&mut self.book, &opened).map_err(|e| e.to_string())?;
            all.add(opened);
        }
        view.of(&self.book).map(Sheet::id).ok_or_else(|| format!("{} can't be drawn on", view.name))
    }

    /// Takes all that rows made, and left, to where `over` says. The drawings of their own go first: then a solid that is drawn on one
    /// stands where its lines are, and they stay as they are on it.
    fn take_over(&mut self, all: &mut Ran, over: &Over, active: &SheetId) -> Result<(), PadError> {
        let own = self.book.sheets.iter().filter(|sheet| all.stays.contains(&sheet.id().0) && goes(sheet));
        let planes = own.filter_map(|sheet| match &sheet.head.anchor {
            Anchor::View { frame, .. } => Some(Edit::PlaceSheet { sheet: sheet.id(), frame: (over.plane)(frame)? }),
            _ => None,
        });
        let planes = Ran { edits: planes.collect(), ..Ran::default() };
        if !planes.edits.is_empty() {
            take_dry(&mut self.book, &planes)?;
            all.add(planes);
        }
        let Step { id, mut args, .. } = Step::read(&over.row).map_err(|e| PadError::Call(e.to_string()))?;
        let here = |id: &str| self.book.sheet(active).is_some_and(|sheet| lies_on(sheet, id));
        let solid = |id: &str| self.book.part(&PartId(id.to_owned())).is_some();
        for (field, is) in [("items", &here as &dyn Fn(&str) -> bool), ("parts", &solid)] {
            let ids: Vec<Value> = all.stays.iter().filter(|id| is(id)).cloned().map(Value::Str).collect();
            if !ids.is_empty() {
                args.put(field, Value::Arr(ids));
            }
        }
        let ran = self.run_step(None, None, &id, &args)?;
        take_dry(&mut self.book, &ran)?;
        all.add(ran);
        Ok(())
    }

    /// What is told of lines on drawings that every project has: those stay, and the lines with them.
    fn left_behind(&self, made: &[String], active: &SheetId) -> Vec<String> {
        let fresh = |sheet: &Sheet| made.contains(&sheet.id().0);
        let others = self.book.sheets.iter().filter(|s| s.id() != *active && !(fresh(s) && goes(s)));
        let on = others.map(|sheet| {
            let drawn = sheet.own().filter(|item| fresh(sheet) || made.contains(&item.meta.id));
            (&sheet.head.name, drawn.count())
        });
        on.filter(|(_, n)| *n > 0)
            .map(|(name, n)| match n {
                1 => format!("the line on {name} stays where the steps draw it"),
                n => format!("the {n} things on {name} stay where the steps draw them"),
            })
            .collect()
    }
}

fn lies_on(sheet: &Sheet, id: &str) -> bool {
    sheet.item(&ItemId(id.to_owned())).is_some()
}

/// Whether a drawing lies on a plane that is its own to leave.
fn goes(sheet: &Sheet) -> bool {
    placed::stands(sheet) && views::free(&sheet.head).is_ok()
}

/// Changes a copy of the book as rows would.
fn take_dry(book: &mut Book, ran: &Ran) -> Result<(), PadError> {
    let stamp = Stamp { nonce: 0, at_ms: 0 };
    let done = edit::commit(book, &mut History::default(), ran.edits.clone(), stamp);
    done.map(|_| ()).map_err(|e| PadError::Edit(e.to_string()))
}

/// Whether one that was made under this id, of whatever kind, is still there.
fn stands(book: &Book, id: &str) -> bool {
    let live = |meta: &Meta| meta.id == id && !meta.deleted;
    book.sheets.iter().any(|s| live(&s.head.meta) || s.items.iter().any(|i| live(&i.meta)))
        || book.parts.iter().any(|p| live(&p.meta))
}
