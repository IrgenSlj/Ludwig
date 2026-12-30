//! Calls: a command row's batch run by a program as one call (decision D5).
//!
//! A call is dry. Its edits are committed to a copy of the book, so the proposal knows they will be taken, and the
//! session keeps it. The proposal gives:
//! - the items the call would make;
//! - their exact lengths;
//! - a verdict on each check sent with it.
//!
//! The commit is a second call naming the proposal and its base revision. Once the book has changed it is refused as
//! stale, and the program calls again on the book as it is.
//!
//! A reading's row (area) is not proposed: [`Pad::measure`] gives its exact values and keeps nothing.

use super::agent::Stand;
use super::checks::{Check, Outcome, Verdict};
use super::layers::closed;
use super::steps::Steps;
use super::{Effects, Look, Pad, PadError};
use crate::taps::Pointer;
use crate::tool::Cx;
use crate::tool::catalogue::{Entry, Measure, Run};
use ludwig_book::card::joined;
use ludwig_book::edit::{self, Edit, History, Stamp};
use ludwig_book::gone;
use ludwig_book::inspect::Changes;
use ludwig_book::inspect::Shape;
use ludwig_book::json::{Error, Fields, FromJson, Out, ToJson, Value};
use ludwig_book::layer::Own;
use ludwig_book::model::{
    Anchor, Body, Book, Definition, GroupId, Item, ItemId, PartId, Place, Rect, Sheet, SheetId, SheetKind,
};
use ludwig_book::placed::{is_block, is_outlines};
use ludwig_book::reach::Reach;
use ludwig_book::section::Bulk;
use ludwig_book::solids;
use ludwig_book::view::Viewport;
use ludwig_book::wide::Wide;
use ludwig_ops::modes::Mode;

/// How many commits a session remembers by their proposal, for a program that lost the answer.
const RECEIPTS: usize = 64;

/// A refusal raised by the proposal lifecycle, with a stable code for machine callers.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProposalRefusal {
    NotCallable,
    /// A reading's row was proposed.
    Reads,
    /// A row that makes was read.
    NotReading,
    Empty,
    Exhausted,
    /// The program read an earlier session of this pad, another pad, or the book that was open here before.
    OtherSession,
    Stale,
    SheetChanged,
    /// The call would edit more than the active sheet.
    OutOfScope,
    Missing,
    Superseded,
    CheckFailed,
    BookRefused,
    /// The person answered one that no longer waits for them.
    Gone,
}

/// The sheet in the window, how it is seen and in which mode: what a call on another sheet leaves and comes back to.
pub(super) struct InSight {
    pub(super) sheet: SheetId,
    pub(super) view: Viewport,
    pub(super) mode: Mode,
}

impl ProposalRefusal {
    pub const fn code(self) -> &'static str {
        self.detail().0
    }

    const fn detail(self) -> (&'static str, &'static str) {
        match self {
            Self::NotCallable => ("row_not_callable", "the row takes no call"),
            Self::Reads => ("row_reads", "the row keeps nothing: measure it"),
            Self::NotReading => ("row_not_reading", "the row reads nothing: propose it"),
            Self::Empty => ("empty_proposal", "the call makes nothing"),
            Self::Exhausted => ("proposal_ids_exhausted", "proposal ids exhausted"),
            Self::OtherSession => ("wrong_session", "the drawing was opened anew: inspect it first"),
            Self::Stale => ("stale", "stale: the book has changed since inspection"),
            Self::SheetChanged => ("sheet_changed", "the active sheet has changed since inspection"),
            Self::OutOfScope => ("out_of_scope", "the call attempted edits outside the scoped drafting operation"),
            Self::Missing => ("nothing_proposed", "nothing proposed"),
            Self::Superseded => ("superseded", "proposal superseded or belongs to another session"),
            Self::CheckFailed => ("check_failed", "required measurement check failed"),
            Self::BookRefused => ("refused_by_book", "refused by the book"),
            Self::Gone => ("gone", "this proposal no longer stands: the drawing has changed since"),
        }
    }
}

impl std::fmt::Display for ProposalRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.detail().1)
    }
}

/// A dry call's answer, kept by the session until it is committed or the book changes.
#[derive(Clone, Debug, PartialEq)]
pub struct Proposal {
    /// The revision used to evaluate the proposal.
    pub base: u64,
    /// Opaque identifier scoped to the issuing session.
    pub id: String,
    pub edits: Vec<Edit>,
    /// Final records for geometry or placement edits, then for the items that follow them, such as a dimension kept
    /// on a curve that moved. A placed copy also appears in `made`.
    pub changed: Vec<ProposedChange>,
    /// The active page's setup after applying paper edits to the candidate.
    pub paper: Option<ProposedPaper>,
    pub verdicts: Vec<Verdict>,
    /// The edges it moves, and the parts and other sheets that follow.
    pub reach: Reach,
    /// The solids it makes or changes, where an engine built them.
    pub solids: Vec<Bulk>,
    /// The layer its new marks go on, by name.
    pub layer: Option<String>,
    /// What the row says beside its edits: what of a file it could not read.
    pub notes: Vec<String>,
    /// It takes something out of the project, judged row by row.
    deletes: bool,
    /// It changes a sheet other than the one it is made on, makes a figure of its own, or is wide ([`Wide::matters`]).
    matters: bool,
    /// It has no edits: it takes back the last step.
    pub back: bool,
    /// It has no edits: it takes back every step from this one on ([`Pad::ask_back`]).
    pub(super) to: Option<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProposedPaper {
    pub rect: Option<Rect>,
    pub anchor: Anchor,
}

impl ToJson for ProposedPaper {
    fn write(&self, out: &mut Out) {
        out.obj().field("rect", &self.rect).field("anchor", &self.anchor);
    }
}

/// Geometry and placement of an affected item after validating the dry edit.
#[derive(Clone, Debug, PartialEq)]
pub struct ProposedChange {
    pub id: ItemId,
    pub body: Body,
    pub place: Place,
    /// The box round it before, where it is another.
    pub was: Option<[f64; 4]>,
}

impl Proposal {
    /// One without edits: `back` or `to` says what it takes back.
    pub(super) fn back(id: String, base: u64) -> Self {
        Self {
            base,
            id,
            edits: Vec::new(),
            changed: Vec::new(),
            paper: None,
            verdicts: Vec::new(),
            reach: Reach::default(),
            solids: Vec::new(),
            layer: None,
            notes: Vec::new(),
            deletes: false,
            matters: false,
            back: false,
            to: None,
        }
    }

    /// The items it makes on the sheets there are, in order, with their bodies. Those on a figure of its own are only
    /// counted ([`Proposal::items_on`]): a file read in may hold any number.
    pub fn made(&self) -> impl Iterator<Item = (&ItemId, &Body)> {
        let new: Vec<_> = self.figures().map(|(id, _)| id).collect();
        self.edits.iter().filter_map(move |e| match e {
            Edit::Add { sheet, id, body, .. } if !new.contains(&sheet) => Some((id, body)),
            _ => None,
        })
    }

    /// The parts it makes, in order.
    pub fn parts(&self) -> impl Iterator<Item = (&PartId, &Definition)> {
        self.edits.iter().filter_map(|e| match e {
            Edit::AddPart { id, def } => Some((id, def)),
            _ => None,
        })
    }

    /// The parts it changes, as they will be.
    pub fn reset(&self) -> impl Iterator<Item = (&PartId, &Definition)> {
        self.edits.iter().filter_map(|e| if let Edit::SetPart { id, def } = e { Some((id, def)) } else { None })
    }

    /// The figures it makes, by id and name.
    pub fn figures(&self) -> impl Iterator<Item = (&SheetId, &str)> {
        self.edits.iter().filter_map(|e| match e {
            Edit::AddSheet { id, name, .. } | Edit::AddView { id, name, .. } => Some((id, name.as_str())),
            _ => None,
        })
    }

    /// All it makes on `book`, by id, in the order in which later steps name them (`"step:0.1"`).
    pub fn things(&self, book: &Book) -> Vec<String> {
        super::steps::made(&self.edits, book)
    }

    /// How many items it makes on `on`.
    pub fn items_on(&self, on: &SheetId) -> usize {
        self.edits.iter().filter(|e| matches!(e, Edit::Add { sheet, .. } if sheet == on)).count()
    }

    /// Items the validated edit removes, in edit order.
    pub fn removed(&self) -> impl Iterator<Item = &ItemId> {
        self.edits.iter().filter_map(|edit| match edit {
            Edit::Delete { id, .. } => Some(id),
            _ => None,
        })
    }

    /// Whether it takes something out of the project: then a person says yes to it first, whatever a host allows (V146).
    /// An item that gives way to another on its sheet, as two lines joined into one, is no deletion.
    pub fn deletes(&self) -> bool {
        self.deletes
    }

    /// Every check met.
    pub fn ok(&self) -> bool {
        self.verdicts.iter().all(Verdict::ok)
    }
}

/// What one row's call gives.
#[derive(Default)]
pub(super) struct Ran {
    pub edits: Vec<Edit>,
    pub notes: Vec<String>,
    /// The layers its new marks go on, by name.
    pub layers: Vec<String>,
    pub deletes: bool,
    /// What each step made, as `step:0` names it.
    pub made: Vec<Vec<String>>,
}

impl Ran {
    /// The next row's after its own.
    pub fn add(&mut self, next: Ran) {
        self.edits.extend(next.edits);
        self.notes.extend(next.notes);
        self.layers.extend(next.layers.into_iter().filter(|l| !self.layers.contains(l)).collect::<Vec<_>>());
        self.deletes |= next.deletes;
    }
}

/// Whether one row's edits take something out ([`Proposal::deletes`]).
fn deletes(edits: &[Edit]) -> bool {
    let gives_way = |on: &SheetId| {
        let makes = |e: &Edit| matches!(e, Edit::Add { sheet, .. } | Edit::RebuildPath { sheet, .. } if sheet == on);
        edits.iter().any(makes)
    };
    edits.iter().any(|e| match e {
        Edit::Delete { sheet, .. } => !gives_way(sheet),
        Edit::DeletePart { .. }
        | Edit::DeleteSheet { .. }
        | Edit::KeepOutlines { .. }
        | Edit::DeleteLayer { .. }
        | Edit::DeletePrint { .. }
        | Edit::DeleteEye { .. }
        | Edit::DeleteLevel { .. }
        | Edit::DeleteGrid { .. } => true,
        _ => false,
    })
}

/// A path's exact length: the sum of its curves'.
pub(super) fn length(body: &Body) -> Option<f64> {
    match body {
        Body::Path(p) => Some(
            p.path.circle().map_or_else(|| p.path.curves().iter().map(|c| c.length()).sum(), |circle| circle.length()),
        ),
        _ => None,
    }
}

/// The same where it is placed, which may be larger or smaller than it was drawn.
fn long(body: &Body, place: Place) -> Option<f64> {
    length(body)?;
    Shape { body, place: &place }.measure().ok().map(|m| m.length)
}

impl Pad {
    /// Runs the row `id`'s call on the active sheet, dry: the book stays as it is. The answer is kept for
    /// [`Pad::commit_proposal`], in place of any earlier one.
    pub fn call(&mut self, id: &str, args: &Value, checks: Vec<Check>) -> Result<&Proposal, PadError> {
        self.weigh(&Request { id: id.to_owned(), args: args.clone(), checks, layer: None }.into())
    }

    /// Runs the row `id`'s call on `sheet` and commits what it makes, for a window of the page: the hand's settings and a
    /// program's call are one. Nothing to change is no step.
    pub(super) fn run_row(&mut self, id: &str, sheet: &str, args: &Value) -> Result<(), PadError> {
        let sheet = self.live_sheet(sheet)?.id();
        let (entry, Run::Make(run)) = self.batch(id)? else { return Err(PadError::Proposal(ProposalRefusal::Reads)) };
        let all = args.as_array().unwrap_or(std::slice::from_ref(args));
        // Of several, each reads the book as the ones before left it, a copy, and all of them are one step.
        let kept = (all.len() > 1).then(|| (self.book.clone(), std::mem::take(&mut self.cache)));
        let copied = kept.is_some();
        let mut one = |args: &Value| {
            let edits = run(args, &mut Cx { sheet: &sheet, ..self.call_cx(entry) }).map_err(PadError::Call)?;
            if copied {
                let stamp = Stamp { nonce: 0, at_ms: 0 };
                edit::commit(&mut self.book, &mut History::default(), edits.clone(), stamp)
                    .map_err(|e| PadError::Edit(e.to_string()))?;
            }
            Ok(edits)
        };
        let edits: Result<Vec<_>, PadError> = all.iter().map(&mut one).collect();
        if let Some(kept) = kept {
            (self.book, self.cache) = kept;
        }
        let edits = edits?.concat();
        if edits.is_empty() { Ok(()) } else { self.commit_or_refuse(edits) }
    }

    /// One row run on the active sheet, its new marks on the layer named `on`, in that layer's look but for what `look` gives them.
    pub(super) fn run_step(
        &mut self,
        on: Option<&str>,
        look: Option<&Look>,
        id: &str,
        args: &Value,
    ) -> Result<Ran, PadError> {
        let (entry, run) = match self.batch(id)? {
            (entry, Run::Make(run)) => (entry, run),
            (_, Run::Back) => return Err(PadError::Call("it is a call of its own".into())),
            (_, Run::Read(_)) => return Err(PadError::Proposal(ProposalRefusal::Reads)),
        };
        if on.is_some() && self.mode == Mode::Sketch {
            return Err(PadError::Call("a sketch has no layers: its marks take a `look` instead".into()));
        }
        let named = on.map(|name| self.named(name)).transpose()?;
        let mut cx = self.call_cx(entry);
        if let Some(layer) = &named {
            cx.style.pen = layer.def.onto(cx.style.pen, entry.kind.rules(), Own::default());
            cx.layer = Some(layer.id());
        }
        let mut edits = run(args, &mut cx).map_err(PadError::Call)?;
        let (mut notes, layer) = (cx.notes, cx.layer);
        if let Some(look) = look {
            look.dress(&mut edits, id).map_err(PadError::Call)?;
        }
        let bodiless = gone::bodiless(&self.book, &edits);
        if !bodiless.is_empty() {
            let whose = if bodiless.len() == 1 { "its solid goes" } else { "their solids go" };
            notes.push(format!("{whose} too: {}", solids::said(bodiless.iter().copied(), true)));
            edits.extend(gone::delete(&self.book, &bodiless));
        }
        let laid = |e: &Edit| matches!(e, Edit::Add { layer: Some(on), .. } if Some(on) == layer.as_ref());
        let layer = layer.as_ref().filter(|_| edits.iter().any(laid)).and_then(|id| self.book.layer(id));
        if named.is_some() && layer.is_none() {
            return Err(PadError::Call(format!("{id} puts no new mark on a layer; the row `layer` lays items on one")));
        }
        if let Some(why) = layer.and_then(|l| closed(&l.def)) {
            return Err(PadError::Call(why));
        }
        if edits.is_empty() {
            return Err(PadError::Proposal(ProposalRefusal::Empty));
        }
        // One place of a solid that is taken away is a deletion as well.
        let leaves = |e: &Edit| match e {
            Edit::SetPart { id, def } => {
                self.book.part(id).is_some_and(|p| p.def.places.iter().any(|at| def.places.find(at.id).is_none()))
            }
            _ => false,
        };
        let deletes = deletes(&edits) || edits.iter().any(leaves);
        let layers = layer.map(|l| l.def.name.clone()).into_iter().collect();
        Ok(Ran { layers, edits, notes, deletes, made: Vec::new() })
    }

    /// Runs a call's rows dry and keeps the answer.
    fn weigh(&mut self, steps: &Steps) -> Result<&Proposal, PadError> {
        self.proposal = None;
        if steps.then.is_empty() && matches!(self.batch(&steps.first.id)?.1, Run::Back) {
            return self.propose_back();
        }
        let Ran { edits, mut notes, layers, deletes, made: things } = self.run_steps(steps)?;
        let layer = (!layers.is_empty()).then(|| joined(&layers, ", "));
        // The same commit the proposal's will be, on a copy.
        let (mut copy, mut history) = (self.book.clone(), History::default());
        edit::commit(&mut copy, &mut history, edits.clone(), Stamp { nonce: 0, at_ms: 0 })
            .map_err(|e| PadError::Edit(e.to_string()))?;
        let checks = &steps.first.checks[..];
        let no_solid = |why| PadError::Call(format!("no solid comes of it. {why}"));
        let points: Vec<[f64; 3]> = checks.iter().filter_map(Check::point).collect();
        let tried = self.unbuilt(&copy, checks.iter().any(Check::of_solids), &points).map_err(no_solid)?;
        notes.extend(tried.note);
        if let Some(names) = solids::flat(&self.book, &copy, &self.sheet) {
            notes.push(format!("flat, where most outlines here make solids ({names}): extrude makes it one"));
        }
        // As they are at the end: a later row may have changed what an earlier one made.
        let now = |e: &Edit| match e {
            Edit::Add { sheet, id, .. } => Some(copy.sheet(sheet)?.item(id).and_then(|i| long(&i.body, i.place))),
            _ => None,
        };
        let made: Vec<Option<f64>> = edits.iter().filter_map(now).collect();
        let id = self.next_proposal()?;
        let mut changed = self.changed_by(&edits, &copy);
        let (does, lengths) = if made.is_empty() {
            ("changes", changed.iter().map(|c| long(&c.body, c.place)).collect())
        } else {
            ("makes", made)
        };
        let outcome =
            Outcome { does, lengths: &lengths, made: &things, solids: tried.solids.as_deref(), held: &tried.held };
        let verdicts = outcome.judge(checks);
        for (_, item) in history.followed(edits.len()) {
            changed.push(ProposedChange {
                id: ItemId(item.meta.id.clone()),
                body: item.body.clone(),
                place: item.place,
                was: None,
            });
        }
        let paper = edits
            .iter()
            .find_map(|e| match e {
                Edit::StyleSheet { sheet, .. } | Edit::ScaleSheet { sheet, .. } | Edit::SetShows { sheet, .. } => {
                    copy.sheet(sheet)
                }
                _ => None,
            })
            .map(|s| ProposedPaper { rect: s.head.rect, anchor: s.head.anchor.clone() });
        let reach = Reach::between(&self.book, &copy, &self.sheet);
        let mut solids = tried.solids.unwrap_or_default();
        let new = |s: &Bulk| edits.iter().any(|e| matches!(e, Edit::AddPart { id, .. } if *id == s.part));
        solids.retain(|s| new(s) || reach.parts.iter().any(|p| p.id == s.part));
        // An answer is kept short: Measure tells the surface.
        solids.iter_mut().for_each(|s| s.surface = None);
        let figure = edits.iter().any(|e| match e {
            Edit::AddSheet { id, .. } => copy.sheet(id).is_none_or(|s| !is_block(s)),
            _ => false,
        });
        let matters = figure || Wide::between(&self.book, &copy, &reach).matters();
        let mut proposal = Proposal {
            id,
            base: self.revision,
            edits,
            changed,
            paper,
            verdicts,
            reach,
            solids,
            layer,
            notes,
            deletes,
            matters,
            back: false,
            to: None,
        };
        proposal.warn(&copy, &self.sheet, tried.missed);
        Ok(self.proposal.insert(proposal))
    }

    /// The items on the sheets there are that `edits` change, as `copy` has them after.
    fn changed_by(&self, edits: &[Edit], copy: &Book) -> Vec<ProposedChange> {
        let mut changed = Vec::new();
        for edit in edits {
            let (Edit::Reshape { sheet, id, .. } | Edit::RebuildPath { sheet, id, .. } | Edit::Place { sheet, id, .. }) =
                edit
            else {
                continue;
            };
            // What lies on a sheet of its own making is told by its count.
            if self.book.sheet(sheet).is_none() {
                continue;
            }
            if changed.iter().any(|c: &ProposedChange| c.id == *id) {
                continue;
            }
            if let Some(item) = copy.sheet(sheet).and_then(|s| s.item(id)) {
                let round = |i: &Item| Shape { body: &i.body, place: &i.place }.measure().ok().map(|m| m.bounds);
                let was = self.book.sheet(sheet).and_then(|s| s.item(id)).and_then(round);
                let was = was.filter(|was| Some(*was) != round(item));
                changed.push(ProposedChange { id: id.clone(), body: item.body.clone(), place: item.place, was });
            }
        }
        changed
    }

    /// The last step taken back, dry, where a program made it and nothing has changed since: a person's own work is theirs
    /// to undo.
    fn propose_back(&mut self) -> Result<&Proposal, PadError> {
        let (mut copy, mut history) = (self.book.clone(), self.history.clone());
        if self.own_steps == 0 || !edit::undo(&mut copy, &mut history, Stamp { nonce: 0, at_ms: 0 }) {
            return Err(PadError::Call("the last change is not yours to take back".into()));
        }
        let reach = Reach::between(&self.book, &copy, &self.sheet);
        let other = |s: &&Sheet| s.id() != self.sheet && !is_block(s);
        let matters = !self.book.sheets.iter().filter(other).eq(copy.sheets.iter().filter(other));
        let id = self.next_proposal()?;
        let mut back = Proposal::back(id, self.revision);
        back.notes.extend(named(&Changes::between(&self.book, &copy, &self.sheet.0), reach.edges.is_empty()));
        if copy.parts.iter().any(|p| !p.def.with.is_empty())
            && let Ok(tried) = self.unbuilt(&copy, false, &[])
        {
            back.notes.extend(tried.note);
            back.warn(&copy, &self.sheet, tried.missed);
        }
        (back.reach, back.matters, back.back) = (reach, matters, true);
        Ok(self.proposal.insert(back))
    }

    /// [`Pad::propose_steps`] on `sheet`, which need not be the one that is open, and whether the person says yes to it
    /// first: for a deletion, a wide change, and a change on a sheet that they did not open themselves (V146, V157, V256).
    pub(super) fn propose_on(&mut self, steps: &Steps, sheet: &str) -> Result<(&Proposal, bool), PadError> {
        let on = self.live_sheet(sheet)?.id();
        let elsewhere = on != *self.theirs();
        let seen = self.standing_on();
        self.stand_on(on, &seen);
        let done = self.propose_steps(steps).map(|p| elsewhere || p.matters || p.deletes);
        (self.sheet, self.view, self.mode) = (seen.sheet, seen.view, seen.mode);
        let asks = done?;
        Ok((self.proposal.as_ref().expect("the call just answered"), asks))
    }

    pub(super) fn standing_on(&self) -> InSight {
        InSight { sheet: self.sheet.clone(), view: self.view, mode: self.mode }
    }

    /// Turns to `sheet` for a call. One that is not in sight is taken as it would open: its lines have the width of its own
    /// scale, and only a drawing has layers.
    pub(super) fn stand_on(&mut self, sheet: SheetId, seen: &InSight) {
        (self.view, self.mode) = (seen.view, seen.mode);
        if sheet != seen.sheet {
            self.view = self.home_of(&sheet, seen.view.at);
            let sketch = self.book.sheet(&sheet).is_some_and(|s| s.head.kind == SheetKind::Trace);
            if sketch != (self.mode == Mode::Sketch) {
                self.mode = if sketch { Mode::Sketch } else { Mode::Design };
            }
        }
        self.sheet = sheet;
    }

    pub(super) fn next_proposal(&mut self) -> Result<String, PadError> {
        self.proposal_sequence =
            self.proposal_sequence.checked_add(1).ok_or(PadError::Proposal(ProposalRefusal::Exhausted))?;
        Ok(format!("{}-{}", self.session(), self.proposal_sequence))
    }

    /// [`Pad::call`] for a program that works beside the hand: refused when it would edit more than the active sheet.
    pub fn propose(&mut self, request: Request) -> Result<&Proposal, PadError> {
        self.propose_steps(&request.into())
    }

    /// The same for a call of several rows.
    pub fn propose_steps(&mut self, steps: &Steps) -> Result<&Proposal, PadError> {
        let sheet = self.sheet.clone();
        self.weigh(steps)?;
        let within = |p: &Proposal| {
            let new = p.figures().map(|(id, _)| id.clone());
            // What solids are made from and no drawing shows is the model's, as the solids are.
            let kept = self.book.sheets.iter().filter(|s| is_outlines(s)).map(|s| s.id());
            let more: Vec<_> = new.chain(kept).collect();
            let there = |e| drafts_on(e, &sheet) || more.iter().any(|id| drafts_on(e, id));
            p.edits.iter().all(|e| there(e) || of_a_grid(e, &p.edits) || back_to_a_grid(e, &p.edits, &self.book))
        };
        if self.proposal.as_ref().is_some_and(within) {
            return Ok(self.proposal.as_ref().expect("the call just answered"));
        }
        self.proposal = None;
        Err(PadError::Proposal(ProposalRefusal::OutOfScope))
    }

    /// Whether the book is still as a program read it: at `revision`, with `sheet` the active one.
    pub fn is_at(&self, revision: u64, sheet: &str) -> Result<(), PadError> {
        let refusal = if revision != self.revision {
            ProposalRefusal::Stale
        } else if sheet != self.sheet.0 {
            ProposalRefusal::SheetChanged
        } else {
            return Ok(());
        };
        Err(PadError::Proposal(refusal))
    }

    /// Reads the row `id` on the active sheet: its exact values in the sheet's units. The book, the revision and
    /// any proposal stay as they are.
    pub fn measure(&mut self, id: &str, args: &Value) -> Result<Vec<Measure>, PadError> {
        let (entry, Run::Read(read)) = self.batch(id)? else {
            return Err(PadError::Proposal(ProposalRefusal::NotReading));
        };
        read(args, &mut self.call_cx(entry)).map_err(PadError::Call)
    }

    /// The row `id`'s entry and batch.
    fn batch(&self, id: &str) -> Result<(&'static Entry, Run), PadError> {
        let entry = self.catalogue.find(id).ok_or_else(|| PadError::UnknownTool(id.to_owned()))?;
        Ok((entry, entry.call().ok_or(PadError::Proposal(ProposalRefusal::NotCallable))?.run))
    }

    /// What a program's call reads: the active sheet at this zoom, in the hand's guide.
    pub(super) fn call_cx(&mut self, entry: &Entry) -> Cx<'_> {
        // A call points with nothing: what a hand did before it changes no answer.
        let units_per_px = 1.0 / self.view.px_per_unit;
        Cx {
            pointer: Pointer::Mouse,
            units_per_px,
            high: None,
            lock: None,
            assist: Default::default(),
            ..cx!(self, entry)
        }
    }

    /// The latest dry call's answer on the current revision.
    pub fn proposal(&self) -> Option<&Proposal> {
        self.proposal.as_ref().filter(|p| p.base == self.revision)
    }

    /// The revision the proposal `id` made, if this session committed it.
    pub fn receipt(&self, id: &str) -> Option<u64> {
        self.committed.iter().rev().find(|(made, _)| made == id).map(|&(_, revision)| revision)
    }

    /// Commits the identified proposal if it is current and all requested checks passed.
    pub fn commit_proposal(&mut self, base: u64, id: &str) -> Result<Effects, PadError> {
        if base != self.revision {
            return Err(PadError::Proposal(ProposalRefusal::Stale));
        }
        self.commit_standing(id)?;
        Ok(self.finish_call())
    }

    /// Commits the proposal that stands, if it is this one and all its checks passed.
    pub(super) fn commit_standing(&mut self, id: &str) -> Result<(), PadError> {
        let p = self.proposal().ok_or(PadError::Proposal(ProposalRefusal::Missing))?;
        if p.id != id {
            return Err(PadError::Proposal(ProposalRefusal::Superseded));
        }
        if !p.ok() {
            return Err(PadError::Proposal(ProposalRefusal::CheckFailed));
        }
        let p = self.proposal.take().expect("checked above");
        let (own, steps, drawing) = (self.own_steps, self.history.depth(), self.on_a_drawing());
        if p.back {
            self.undo(true);
            self.own_steps = own.saturating_sub(1);
        } else if let Some(to) = p.to {
            self.go_back(to);
            self.mark(&p.id, steps, Some(to));
        } else if self.commit(p.edits) {
            self.own_steps = own + 1;
            self.mark(&p.id, steps, None);
        } else {
            return Err(PadError::Proposal(ProposalRefusal::BookRefused));
        }
        if self.committed.len() == RECEIPTS {
            self.committed.remove(0);
        }
        // A proposal may have deleted the sheet it was made on.
        self.stay(drawing);
        self.stands(&p.id, Stand::Saved);
        self.committed.push((p.id, self.revision));
        Ok(())
    }
}

/// Whether an edit lays a mark that a grid leaves on another sheet as it ends (G9): a new one, in the group of that grid's id.
/// That sheet showed the same mark before.
fn of_a_grid(edit: &Edit, edits: &[Edit]) -> bool {
    let (Edit::Add { sheet, id, .. } | Edit::Place { sheet, id, .. } | Edit::Tie { sheet, id, .. }) = edit else {
        return false;
    };
    let ended = |group: &GroupId| edits.iter().any(|e| matches!(e, Edit::DeleteGrid { id } if id.0 == group.0));
    let new = edits.iter().any(|e| matches!(e, Edit::Add { sheet: s, id: i, .. } if s == sheet && i == id));
    let mut ties = edits.iter().filter_map(|e| match e {
        Edit::Tie { sheet: s, id: i, group } if s == sheet && i == id => Some(group.as_ref()),
        _ => None,
    });
    new && ties.next().is_some_and(|g| g.is_some_and(ended)) && ties.next().is_none()
}

/// Whether an edit takes such a mark off another sheet again, as the grid that it was of comes back (G10).
fn back_to_a_grid(edit: &Edit, edits: &[Edit], book: &Book) -> bool {
    let Edit::Delete { sheet, id } = edit else { return false };
    let of = |group: &GroupId| book.grids.iter().any(|g| g.meta.deleted && g.meta.id == group.0);
    let item = book.sheet(sheet).and_then(|s| s.item(id));
    item.and_then(|i| i.tied.as_ref()).is_some_and(of) && edits.iter().any(|e| matches!(e, Edit::AddGrid { .. }))
}

/// What a step taken back is about: its marks by their number, with `count`, the rest by name. Its solids and the edges it
/// moves are told elsewhere.
fn named(changes: &Changes, count: bool) -> Option<String> {
    let lists = [
        ("kept view", &changes.views),
        ("layer", &changes.layers),
        ("level", &changes.levels),
        ("grid line", &changes.grid),
        ("print look", &changes.prints),
    ];
    let marks = changes.drawn.len() + changes.changed.len() + changes.removed.len();
    let marks = (count && marks > 0).then(|| format!("{marks} item{}", if marks == 1 { "" } else { "s" }));
    let lists = lists.iter().filter(|(_, names)| !names.is_empty());
    let lists = lists.map(|(what, names)| format!("{what} {}", joined(names, ", ")));
    let said: Vec<String> = marks.into_iter().chain(lists).collect();
    (!said.is_empty()).then(|| format!("it was about {}", joined(&said, "; ")))
}

/// Whether an edit makes, moves or restyles marks on `sheet`, sets that sheet up, or makes a new part of it, a new
/// figure, a layer, a print look or a kept view. Every edit is named, so the compiler asks about a new one.
fn drafts_on(edit: &Edit, on: &SheetId) -> bool {
    match edit {
        Edit::Add { sheet, .. }
        | Edit::Place { sheet, .. }
        | Edit::Delete { sheet, .. }
        | Edit::MoveSheet { sheet, .. }
        | Edit::DeleteSheet { sheet }
        | Edit::KeepOutlines { sheet }
        | Edit::SheetState { sheet, .. }
        | Edit::Reshape { sheet, .. }
        | Edit::RebuildPath { sheet, .. }
        | Edit::Restyle { sheet, .. }
        | Edit::Refill { sheet, .. }
        | Edit::Recut { sheet, .. }
        | Edit::Retext { sheet, .. }
        | Edit::Above { sheet, .. }
        | Edit::Raise { sheet, .. }
        | Edit::Lower { sheet, .. }
        | Edit::StyleSheet { sheet, .. }
        | Edit::ScaleSheet { sheet, .. }
        | Edit::SetShows { sheet, .. }
        | Edit::RenameSheet { sheet, .. }
        | Edit::TitleSheet { sheet, .. }
        | Edit::Lay { sheet, .. }
        | Edit::Tie { sheet, .. }
        | Edit::LeaveOut { sheet, .. }
        | Edit::ShowWithin { sheet, .. }
        | Edit::TitleView { sheet, .. }
        | Edit::Resize { sheet, .. }
        | Edit::TurnOver { sheet, .. }
        | Edit::LegendSheet { sheet, .. }
        | Edit::ListParts { sheet, .. }
        | Edit::SetFamily { sheet, .. }
        | Edit::FitView { sheet, .. }
        | Edit::PrintIn { sheet, .. } => sheet == on,
        // A new part leaves every sheet as it is, and so does a new figure or page.
        Edit::AddPart { def, .. } => def.of == *on,
        // A part made with others may be of another figure than they are.
        Edit::SetPart { .. } | Edit::DeletePart { .. } => true,
        Edit::AddSheet { .. } | Edit::AddView { .. } => true,
        // The layers and the print looks are the project's: what their look reaches is told ([`Reach`]).
        Edit::AddLayer { .. } | Edit::SetLayer { .. } | Edit::DeleteLayer { .. } => true,
        Edit::AddPrint { .. } | Edit::SetPrint { .. } | Edit::DeletePrint { .. } => true,
        // So are the kept views, which no sheet shows.
        Edit::AddEye { .. } | Edit::SetEye { .. } | Edit::DeleteEye { .. } | Edit::MoveEye { .. } => true,
        Edit::AddType { .. } | Edit::SetType { .. } => true,
        // And the materials, which the hatch of a cut goes by.
        Edit::AddMaterial { .. } | Edit::SetMaterial { .. } | Edit::DeleteMaterial { .. } => true,
        // And the levels, which the parts stand on.
        Edit::AddLevel { .. } | Edit::SetLevel { .. } | Edit::DeleteLevel { .. } => true,
        // And the grid, which every plan shows.
        Edit::AddGrid { .. } | Edit::SetGrid { .. } | Edit::DeleteGrid { .. } => true,
        // A drawing goes to another plane with the tracing paper over it.
        Edit::PlaceSheet { .. } => true,
        // How a sheet is framed on the screen, and whether it is paper or a trace, is the person's.
        Edit::SetHome { .. } | Edit::TurnSheet { .. } => false,
    }
}

/// A program's call as it sends it: the row, its arguments, the checks, and the layer its new marks go on, by name.
#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    pub id: String,
    pub args: Value,
    pub checks: Vec<Check>,
    pub layer: Option<String>,
}

/// `{"id": "line", "args": {...}, "checks": [...], "layer": "Walls"}`; no arguments read as null, no checks as none, no
/// layer as the one the hand would draw on.
impl FromJson for Request {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Request {
            id: f.req("id")?,
            args: f.or("args", Value::Null)?,
            checks: f.or("checks", Vec::new())?,
            layer: f.opt("layer")?,
        })
    }
}
