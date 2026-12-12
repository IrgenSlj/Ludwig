//! Edits: the only way to change a book.
//!
//! [`commit`] turns a batch of [`Edit`]s into one undo step, all or nothing. Every change writes a whole sheet head
//! or item with its version bumped and a fresh nonce from the caller's [`Stamp`]. Undo and redo write the earlier
//! state back as a new version, so a peer sees them as ordinary changes; an undo also overrides whatever a peer did
//! to the same item since. [`merge`] joins a copy from a peer and never touches local history.

use crate::V2;
use crate::fill;
use crate::model::{
    Anchor, Body, Book, DEFAULT_VEIL, Edge, Item, ItemId, MAX_VEIL, Meta, Place, Rect, Sheet, SheetHead, SheetId,
    SheetKind,
};
use crate::order::{OrderError, OrderKey};
use crate::pen::{Pen, Size};
use crate::view::Home;

/// Steps kept for undo.
const HISTORY_LIMIT: usize = 200;

/// The most text a note holds, in bytes.
const MAX_NOTE: usize = 4000;

/// Supplied by the caller for each commit, undo or redo: a random nonce and the clock.
#[derive(Clone, Copy, Debug)]
pub struct Stamp {
    pub nonce: u32,
    pub at_ms: u64,
}

/// One change a person (or the agent, through the same path) makes.
#[derive(Clone, Debug, PartialEq)]
pub enum Edit {
    AddSheet {
        id: SheetId,
        name: String,
        kind: SheetKind,
        anchor: Anchor,
    },
    RenameSheet {
        sheet: SheetId,
        name: String,
    },
    /// Keep (or clear) how the sheet is framed on screen.
    SetHome {
        sheet: SheetId,
        home: Option<Home>,
    },
    DeleteSheet {
        sheet: SheetId,
    },
    /// Show or hide a sheet; lock or unlock its items.
    SheetState {
        sheet: SheetId,
        hidden: bool,
        locked: bool,
    },
    /// Put a sheet directly above `above` in the stack, or at the bottom.
    MoveSheet {
        sheet: SheetId,
        above: Option<SheetId>,
    },
    /// A trace sheet's opacity, edge and extent (a client grows the extent in the same batch as a stroke past it).
    StyleSheet {
        sheet: SheetId,
        veil: f64,
        edge: Edge,
        rect: Option<Rect>,
    },
    /// A new stroke, line, fill or note, painted above everything on the sheet.
    Add {
        sheet: SheetId,
        id: ItemId,
        pen: Pen,
        body: Body,
    },
    Delete {
        sheet: SheetId,
        id: ItemId,
    },
    /// Set the item's placement (a lasso move or scale composes onto the current one with [`Place::after`]).
    Place {
        sheet: SheetId,
        id: ItemId,
        place: Place,
    },
    /// Draw the item with another pen.
    Restyle {
        sheet: SheetId,
        id: ItemId,
        pen: Pen,
    },
    /// Paint above everything else on the sheet.
    Raise {
        sheet: SheetId,
        id: ItemId,
    },
    /// Change a note's text and the box it takes.
    Retext {
        sheet: SheetId,
        id: ItemId,
        text: String,
        extent: V2,
    },
}

/// Why an edit was refused. A refused batch changes nothing.
#[derive(Clone, Debug, PartialEq)]
pub enum EditError {
    NoSheet(SheetId),
    NoItem(ItemId),
    /// The sheet is locked: its items do not change.
    Locked(String),
    /// The id is taken (deleted things keep their ids).
    Exists(String),
    Invalid(&'static str),
    Order(OrderError),
}

impl std::fmt::Display for EditError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EditError::NoSheet(s) => write!(f, "no sheet {:?}", s.0),
            EditError::NoItem(i) => write!(f, "no item {:?}", i.0),
            EditError::Locked(name) => write!(f, "{name} is locked"),
            EditError::Exists(id) => write!(f, "id {id:?} is taken"),
            EditError::Invalid(why) => write!(f, "invalid edit: {why}"),
            EditError::Order(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for EditError {}

impl From<OrderError> for EditError {
    fn from(e: OrderError) -> Self {
        EditError::Order(e)
    }
}

/// A whole versioned thing: a sheet head, or an item on a sheet.
#[derive(Clone, Debug, PartialEq)]
enum State {
    Head(SheetHead),
    Item(SheetId, Item),
}

impl State {
    fn meta(&self) -> &Meta {
        match self {
            State::Head(h) => &h.meta,
            State::Item(_, i) => &i.meta,
        }
    }
    fn meta_mut(&mut self) -> &mut Meta {
        match self {
            State::Head(h) => &mut h.meta,
            State::Item(_, i) => &mut i.meta,
        }
    }
}

#[derive(Clone, Debug)]
struct Change {
    before: Option<State>,
    after: State,
}

/// Local undo and redo stacks, one step per commit.
#[derive(Clone, Debug, Default)]
pub struct History {
    undo: Vec<Vec<Change>>,
    redo: Vec<Vec<Change>>,
}

impl History {
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
}

fn find(book: &Book, like: &State) -> Option<State> {
    match like {
        State::Head(h) => book.sheet(&SheetId(h.meta.id.clone())).map(|s| State::Head(s.head.clone())),
        State::Item(sheet, i) => book
            .sheet(sheet)
            .and_then(|s| s.item(&ItemId(i.meta.id.clone())))
            .map(|i| State::Item(sheet.clone(), i.clone())),
    }
}

fn put(book: &mut Book, state: State) {
    match state {
        State::Head(head) => match book.sheet_mut(&SheetId(head.meta.id.clone())) {
            Some(s) => s.head = head,
            None => book.sheets.push(Sheet { head, items: Vec::new() }),
        },
        State::Item(sheet, item) => {
            let s = book.sheet_mut(&sheet).expect("items are put only on existing sheets");
            match s.items.iter_mut().find(|i| i.meta.id == item.meta.id) {
                Some(slot) => *slot = item,
                None => s.items.push(item),
            }
        }
    }
    book.sort();
}

/// Takes a thing out again; only for rolling back a refused batch.
fn remove(book: &mut Book, state: &State) {
    match state {
        State::Head(h) => book.sheets.retain(|s| s.head.meta.id != h.meta.id),
        State::Item(sheet, item) => {
            if let Some(s) = book.sheet_mut(sheet) {
                s.items.retain(|i| i.meta.id != item.meta.id);
            }
        }
    }
}

fn fresh(id: &str, order: OrderKey, stamp: Stamp) -> Meta {
    Meta { id: id.to_owned(), version: 1, nonce: stamp.nonce, deleted: false, order, at_ms: stamp.at_ms }
}

fn bump(meta: &mut Meta, stamp: Stamp) {
    meta.version += 1;
    meta.nonce = stamp.nonce;
    meta.at_ms = stamp.at_ms;
}

fn live_sheet<'a>(book: &'a Book, id: &SheetId) -> Result<&'a Sheet, EditError> {
    book.sheet(id).filter(|s| !s.head.meta.deleted).ok_or_else(|| EditError::NoSheet(id.clone()))
}

/// A live sheet whose items may change.
fn open_sheet<'a>(book: &'a Book, id: &SheetId) -> Result<&'a Sheet, EditError> {
    let s = live_sheet(book, id)?;
    if s.head.locked { Err(EditError::Locked(s.head.name.clone())) } else { Ok(s) }
}

fn live_item(book: &Book, sheet: &SheetId, id: &ItemId) -> Result<Item, EditError> {
    open_sheet(book, sheet)?.item(id).filter(|i| !i.meta.deleted).cloned().ok_or_else(|| EditError::NoItem(id.clone()))
}

fn top(sheet: &Sheet) -> Result<OrderKey, EditError> {
    Ok(OrderKey::between(sheet.items.last().map(|i| &i.meta.order), None)?)
}

fn check_place(p: &Place) -> Result<(), EditError> {
    let ok = p.a.is_finite() && p.b.is_finite() && p.t.is_finite() && p.scale() > 1e-9;
    if ok { Ok(()) } else { Err(EditError::Invalid("placement must be finite with a non-zero scale")) }
}

fn finite(points: &[V2]) -> bool {
    points.iter().all(|p| p.is_finite())
}

fn check_scale(scale: f64) -> Result<(), EditError> {
    if scale.is_finite() && scale > 0.0 { Ok(()) } else { Err(EditError::Invalid("scale must be positive")) }
}

fn check_body(body: &Body, size: Size) -> Result<(), EditError> {
    match body {
        Body::Stroke(s) => {
            if s.samples.is_empty() {
                return Err(EditError::Invalid("a stroke needs a sample"));
            }
            check_scale(s.scale)?;
            let ok = s.samples.iter().all(|x| {
                x.at.is_finite() && (0.0..=1.0).contains(&x.pressure) && x.tilt_deg.is_finite() && x.t_ms.is_finite()
            });
            if ok { Ok(()) } else { Err(EditError::Invalid("samples must be finite, pressure within 0..=1")) }
        }
        Body::Line(l) => {
            check_scale(l.scale)?;
            let least = if l.closed { 3 } else { 2 };
            if l.vertices.len() < least || !finite(&l.vertices) {
                return Err(EditError::Invalid("a line needs two finite vertices, a closed one three"));
            }
            Ok(())
        }
        Body::Fill(f) => {
            check_scale(f.scale)?;
            if fill::rings(f).any(|r| r.len() < 3 || !finite(r)) {
                return Err(EditError::Invalid("every fill ring needs three finite points"));
            }
            if fill::area(f).partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater) {
                return Err(EditError::Invalid("a fill must enclose an area"));
            }
            let fine = f
                .pattern
                .families()
                .iter()
                .any(|fam| fill::line_count(f, size, fam).is_none_or(|c| c > fill::MAX_LINES));
            if fine {
                return Err(EditError::Invalid("the hatch is too fine for the fill's size"));
            }
            Ok(())
        }
        Body::Note(n) => {
            let ok = n.at.is_finite() && n.extent.is_finite() && n.extent.x >= 0.0 && n.extent.y >= 0.0;
            if !(ok && n.em.is_finite() && n.em > 0.0) {
                return Err(EditError::Invalid("a note's position and size must be finite, its size not negative"));
            }
            if n.text.trim().is_empty() || n.text.len() > MAX_NOTE {
                return Err(EditError::Invalid("a note holds some text, at most 4000 bytes"));
            }
            Ok(())
        }
    }
}

fn change_for(book: &Book, edit: Edit, stamp: Stamp) -> Result<Change, EditError> {
    let item_change = |sheet: SheetId, mut item: Item, f: &dyn Fn(&mut Item)| {
        let before = Some(State::Item(sheet.clone(), item.clone()));
        f(&mut item);
        bump(&mut item.meta, stamp);
        Change { before, after: State::Item(sheet, item) }
    };
    Ok(match edit {
        Edit::AddSheet { id, name, kind, anchor } => {
            if book.sheet(&id).is_some() {
                return Err(EditError::Exists(id.0));
            }
            anchor.check().map_err(EditError::Invalid)?;
            let order = OrderKey::between(book.sheets.last().map(|s| &s.head.meta.order), None)?;
            Change {
                before: None,
                after: State::Head(SheetHead {
                    meta: fresh(&id.0, order, stamp),
                    name,
                    kind,
                    anchor,
                    veil: DEFAULT_VEIL,
                    edge: Edge::Cut,
                    rect: None,
                    home: None,
                    hidden: false,
                    locked: false,
                }),
            }
        }
        Edit::SetHome { sheet, home } => {
            if let Some(h) = &home {
                h.check().map_err(EditError::Invalid)?;
            }
            let mut head = live_sheet(book, &sheet)?.head.clone();
            let before = Some(State::Head(head.clone()));
            head.home = home;
            bump(&mut head.meta, stamp);
            Change { before, after: State::Head(head) }
        }
        Edit::RenameSheet { sheet, name } => {
            let mut head = live_sheet(book, &sheet)?.head.clone();
            let before = Some(State::Head(head.clone()));
            head.name = name;
            bump(&mut head.meta, stamp);
            Change { before, after: State::Head(head) }
        }
        Edit::DeleteSheet { sheet } => {
            let mut head = live_sheet(book, &sheet)?.head.clone();
            let before = Some(State::Head(head.clone()));
            head.meta.deleted = true;
            bump(&mut head.meta, stamp);
            Change { before, after: State::Head(head) }
        }
        Edit::SheetState { sheet, hidden, locked } => {
            let mut head = live_sheet(book, &sheet)?.head.clone();
            let before = Some(State::Head(head.clone()));
            (head.hidden, head.locked) = (hidden, locked);
            bump(&mut head.meta, stamp);
            Change { before, after: State::Head(head) }
        }
        Edit::MoveSheet { sheet, above } => {
            let mut head = live_sheet(book, &sheet)?.head.clone();
            let others: Vec<&OrderKey> =
                book.sheets.iter().filter(|s| s.head.meta.id != sheet.0).map(|s| &s.head.meta.order).collect();
            let at = match &above {
                Some(a) if *a == sheet => return Err(EditError::Invalid("a sheet cannot go above itself")),
                Some(a) => {
                    let lo = &live_sheet(book, a)?.head.meta.order;
                    others.iter().position(|o| *o == lo).map_or(others.len(), |i| i + 1)
                }
                None => 0,
            };
            let order = OrderKey::between(at.checked_sub(1).map(|i| others[i]), others.get(at).copied())?;
            let before = Some(State::Head(head.clone()));
            head.meta.order = order;
            bump(&mut head.meta, stamp);
            Change { before, after: State::Head(head) }
        }
        Edit::StyleSheet { sheet, veil, edge, rect } => {
            if !(0.0..=MAX_VEIL).contains(&veil) {
                return Err(EditError::Invalid("veil must lie within 0..=0.9"));
            }
            if rect.is_some_and(|r| !(r.min.is_finite() && r.max.is_finite() && r.min.x < r.max.x && r.min.y < r.max.y))
            {
                return Err(EditError::Invalid("a sheet's rectangle must be finite and not empty"));
            }
            let mut head = live_sheet(book, &sheet)?.head.clone();
            let before = Some(State::Head(head.clone()));
            (head.veil, head.edge, head.rect) = (veil, edge, rect);
            bump(&mut head.meta, stamp);
            Change { before, after: State::Head(head) }
        }
        Edit::Add { sheet, id, pen, body } => {
            let s = open_sheet(book, &sheet)?;
            if s.item(&id).is_some() {
                return Err(EditError::Exists(id.0));
            }
            check_body(&body, pen.size)?;
            let Pen { medium, size, dash, colour } = pen;
            let meta = fresh(&id.0, top(s)?, stamp);
            let item = Item { meta, medium, size, dash, colour, place: Place::IDENTITY, body };
            Change { before: None, after: State::Item(sheet, item) }
        }
        Edit::Delete { sheet, id } => {
            let item = live_item(book, &sheet, &id)?;
            item_change(sheet, item, &|i| i.meta.deleted = true)
        }
        Edit::Place { sheet, id, place } => {
            check_place(&place)?;
            let item = live_item(book, &sheet, &id)?;
            item_change(sheet, item, &|i| i.place = place)
        }
        Edit::Restyle { sheet, id, pen } => {
            let item = live_item(book, &sheet, &id)?;
            check_body(&item.body, pen.size)?;
            item_change(sheet, item, &|i| {
                i.medium = pen.medium;
                i.size = pen.size;
                i.dash = pen.dash;
                i.colour = pen.colour;
            })
        }
        Edit::Raise { sheet, id } => {
            let item = live_item(book, &sheet, &id)?;
            let order = top(live_sheet(book, &sheet)?)?;
            item_change(sheet, item, &|i| i.meta.order = order.clone())
        }
        Edit::Retext { sheet, id, text, extent } => {
            let item = live_item(book, &sheet, &id)?;
            let Body::Note(mut note) = item.body.clone() else {
                return Err(EditError::Invalid("only a note has text"));
            };
            note.text = text;
            note.extent = extent;
            check_body(&Body::Note(note.clone()), item.size)?;
            item_change(sheet, item, &|i| i.body = Body::Note(note.clone()))
        }
    })
}

/// Applies a batch as one undo step; on any refusal nothing changes.
pub fn commit(book: &mut Book, history: &mut History, edits: Vec<Edit>, stamp: Stamp) -> Result<(), EditError> {
    let mut done: Vec<Change> = Vec::new();
    for edit in edits {
        match change_for(book, edit, stamp) {
            Ok(c) => {
                put(book, c.after.clone());
                done.push(c);
            }
            Err(e) => {
                for c in done.iter().rev() {
                    match &c.before {
                        Some(b) => put(book, b.clone()),
                        None => remove(book, &c.after),
                    }
                }
                return Err(e);
            }
        }
    }
    if !done.is_empty() {
        history.undo.push(done);
        if history.undo.len() > HISTORY_LIMIT {
            history.undo.remove(0);
        }
        history.redo.clear();
    }
    Ok(())
}

/// Writes each change's earlier state back as a new version; returns the step for the opposite stack.
fn rewind(book: &mut Book, step: Vec<Change>, stamp: Stamp) -> Vec<Change> {
    let mut back = Vec::new();
    for c in step.into_iter().rev() {
        let Some(current) = find(book, &c.after) else { continue };
        let mut target = match c.before {
            Some(b) => b,
            None => {
                let mut gone = c.after;
                gone.meta_mut().deleted = true;
                gone
            }
        };
        let version = current.meta().version;
        let m = target.meta_mut();
        m.version = version;
        bump(m, stamp);
        put(book, target.clone());
        back.push(Change { before: Some(current), after: target });
    }
    back
}

/// Undoes the last local step. Returns false when there is nothing to undo.
pub fn undo(book: &mut Book, history: &mut History, stamp: Stamp) -> bool {
    let Some(step) = history.undo.pop() else { return false };
    let back = rewind(book, step, stamp);
    history.redo.push(back);
    true
}

/// Redoes the last undone step. Returns false when there is nothing to redo.
pub fn redo(book: &mut Book, history: &mut History, stamp: Stamp) -> bool {
    let Some(step) = history.redo.pop() else { return false };
    let back = rewind(book, step, stamp);
    history.undo.push(back);
    true
}

/// Which of two states of the same thing a merge keeps: by [`Meta::wins_over`], then (equal version and nonce,
/// different content) the smaller JSON, so every peer chooses the same.
fn remote_wins<T: serde::Serialize + PartialEq>(local: &T, lm: &Meta, remote: &T, rm: &Meta) -> bool {
    match rm.wins_over(lm) {
        Some(w) => w,
        None if local == remote => false,
        None => serde_json::to_string(remote).ok() < serde_json::to_string(local).ok(),
    }
}

/// Joins a peer's copy into `local`, thing by thing. Commutative, associative and idempotent over the book's
/// contents. Returns how many sheet heads and items were taken from `remote`.
pub fn merge(local: &mut Book, remote: &Book) -> usize {
    let mut taken = 0;
    for rs in &remote.sheets {
        let Some(ls) = local.sheet_mut(&rs.id()) else {
            local.sheets.push(rs.clone());
            taken += 1 + rs.items.len();
            continue;
        };
        if remote_wins(&ls.head, &ls.head.meta, &rs.head, &rs.head.meta) {
            ls.head = rs.head.clone();
            taken += 1;
        }
        for ri in &rs.items {
            match ls.items.iter_mut().find(|i| i.meta.id == ri.meta.id) {
                Some(li) => {
                    if remote_wins(li, &li.meta, ri, &ri.meta) {
                        *li = ri.clone();
                        taken += 1;
                    }
                }
                None => {
                    ls.items.push(ri.clone());
                    taken += 1;
                }
            }
        }
    }
    local.sort();
    taken
}
