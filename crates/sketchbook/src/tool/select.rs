//! Select and arrange: pick items, move them, copy them, delete them.
//!
//! A press on an item drags it (and the rest of the selection, if it is selected); a press on empty paper drags a
//! window ([`Window`]: dragged right it picks what lies inside, dragged left what it touches), or with Shift a
//! freehand loop that picks what it touches and adds it. A tap picks the topmost item under it; a second tap at the same spot, or Tab,
//! steps down through the items there. An item of a group is picked with all of it ([`group`]), and by itself at the next step. Shift adds to or takes from the selection; Alt while dragging leaves the
//! originals and moves copies; Shift held while moving keeps the move level, plumb or on a diagonal ([`held`]). A move
//! is one undo step. The selection is outlined in the draft and lives only in
//! the tool: undo drops what no longer exists.
//!
//! A tap on a line of the building's grid takes all of the grid, after the things that lie there: it is one thing until it is
//! taken apart (V231).
//!
//! A command that works on things, started with none selected, first has them picked by this same tool ([`Select::for_command`]):
//! each tap and each window adds, nothing moves, and Enter goes on.

use super::catalogue::LUDWIG;
use super::talk::{Talk, Where};
use super::{Act, Cx, Draft, Event, Outcome, Status, Tool, region, under, within};
use crate::taps::NEAR_PX;
use crate::{Dir2, Point2, Vec2};
use ludwig_book::edit::Edit;
use ludwig_book::grid::{GridId, shown};
use ludwig_book::group;
use ludwig_book::hit::{self, Take, Window};
use ludwig_book::layer::Ink;
use ludwig_book::model::{Item, ItemId, Place};
use ludwig_book::paint::{self, Geom, Part, SELECT};
use ludwig_book::pen::Pen;
use ludwig_math::angle;

/// A move held to the nearest of level, plumb and the two diagonals (Shift while moving), its length along it kept.
fn held(d: Vec2) -> Vec2 {
    let Some(dir) = Dir2::new(d) else { return d };
    let eight = angle::directions_15().into_iter().step_by(3);
    let best = eight.fold(Dir2::X, |b, u| if dir.dot(u) > dir.dot(b) { u } else { b });
    best * d.dot(best.vec())
}

#[derive(Clone, Debug, PartialEq)]
enum Grip {
    /// Dragging the selection from `from`; `added` is what the press itself put into the selection, `along` what goes
    /// with it once it moves.
    Move { from: Point2, to: Point2, moved: bool, copy: bool, added: Vec<ItemId>, along: Vec<ItemId> },
    /// Drawing a window.
    Window(Window),
    /// Drawing a freehand loop (Shift).
    Lasso(Vec<Point2>),
}

/// What there is to pick under one spot, topmost first, an item's group before it, and which the last tap there picked.
#[derive(Clone, Debug, PartialEq)]
struct Stack {
    at: Point2,
    choices: Vec<Vec<ItemId>>,
    pick: usize,
}

#[derive(Clone, Debug, Default)]
pub struct Select {
    selected: Vec<ItemId>,
    /// A grid of the building is chosen, and nothing else.
    grid: Option<GridId>,
    grip: Option<Grip>,
    stack: Option<Stack>,
    /// It picks for a command: what is picked adds up, and is not moved, changed or deleted.
    gathers: bool,
    /// What was picked before each pick for that command, for undo.
    before: Vec<Vec<ItemId>>,
}

/// What a tap at `p` can pick.
pub(crate) fn choices(cx: &mut Cx, p: Point2) -> Vec<Vec<ItemId>> {
    let ids = under(cx, p);
    let mut out: Vec<Vec<ItemId>> = Vec::new();
    for id in ids {
        let whole = cx.active().map(|s| group::whole(s, std::slice::from_ref(&id))).unwrap_or_default();
        if whole.len() > 1 && !out.contains(&whole) {
            out.push(whole);
        }
        out.push(vec![id]);
    }
    out
}

/// The grid that has a line seen at `p`.
fn on_grid(cx: &Cx, p: Point2) -> Option<GridId> {
    if LUDWIG && cx.layered { shown::at(cx.book, cx.active()?, p, cx.reach()) } else { None }
}

fn same(a: &[Vec<ItemId>], b: &[Vec<ItemId>]) -> bool {
    a.len() == b.len() && a.iter().all(|one| b.contains(one))
}

impl Select {
    pub fn new() -> Self {
        Self::default()
    }

    /// The same, for a command that waits for what it works on.
    pub(crate) fn for_command() -> Self {
        Self { gathers: true, ..Self::default() }
    }

    /// Only Ludwig has commands that wait for their things.
    fn gathers(&self) -> bool {
        LUDWIG && self.gathers
    }

    /// Drop selected ids that are no longer live (an undo, a peer's delete).
    fn prune(&mut self, cx: &Cx) {
        self.grid = self.grid.take().filter(|id| LUDWIG && cx.book.live_grids().any(|g| g.meta.id == id.0));
        let Some(sheet) = cx.active() else { return self.selected.clear() };
        self.selected.retain(|id| sheet.item(id).is_some_and(|i| !i.meta.deleted));
    }

    /// The selection outlined, and moved by `d` while it is dragged.
    fn draft(&self, cx: &mut Cx) -> Draft {
        let Some(sheet) = cx.book.sheet(cx.sheet) else { return Draft::default() };
        let mut draft = Draft::default();
        let (d, copy, along) = match &self.grip {
            Some(Grip::Move { from, to, moved: true, copy, along, .. }) => (*to - *from, *copy, &along[..]),
            _ => (Vec2::ZERO, false, &[][..]),
        };
        let moving = d != Vec2::ZERO;
        for item in sheet.live().filter(|i| self.selected.iter().chain(along).any(|s| s.0 == i.meta.id)) {
            let derived = cx.cache.get(cx.book, cx.sheet, item);
            if moving {
                draft.parts.extend(derived.parts.iter().map(|p| p.moved(d)));
                if !copy {
                    draft.hidden.push(ItemId(item.meta.id.clone()));
                }
            }
            // A line without end has no box: it is drawn again in the selection's colour.
            if derived.endless() {
                draft.parts.extend(derived.parts.iter().map(|p| Part { colour: SELECT, ..p.moved(d) }));
            }
            if let Some(b) = derived.extent() {
                let ring = hit::Bounds { min: b.min + d, max: b.max + d }.ring();
                draft.parts.push(Part { geom: Geom::Frame(ring), colour: SELECT });
            }
        }
        if LUDWIG && let Some(grid) = &self.grid {
            let segs = shown::lines(cx.book, sheet, grid);
            draft.parts.push(Part { geom: Geom::Lines { segs, width: 2.0 * cx.units_per_px }, colour: SELECT });
        }
        match &self.grip {
            Some(Grip::Lasso(path)) => draft.parts.push(Part { geom: Geom::Frame(path.clone()), colour: SELECT }),
            Some(Grip::Window(w)) => draft.parts.push(paint::window(w, cx.units_per_px, SELECT)),
            _ => {}
        }
        draft
    }

    fn show(&self, cx: &mut Cx) -> Outcome {
        Outcome::draft(self.draft(cx))
    }

    /// A tap at `p`: the topmost item there, or the next one down on a second tap at the same spot.
    fn tap(&mut self, p: Point2, shift: bool, cx: &mut Cx) {
        let mut choices = choices(cx, p);
        self.grid = None;
        let grid = if shift || self.gathers() { None } else { on_grid(cx, p) };
        if grid.is_some() {
            choices.push(vec![]); // no item: the grid itself
        }
        if choices.is_empty() {
            self.stack = None;
            if !shift {
                self.selected.clear();
            }
            return;
        }
        let near = cx.reach();
        let pick = match &self.stack {
            // The same things, whichever is nearer now: down the stack as it was.
            Some(s) if s.at.distance(p) <= near && same(&s.choices, &choices) => {
                choices.clone_from(&s.choices);
                (s.pick + 1) % choices.len()
            }
            _ => 0,
        };
        let ids = choices[pick].clone();
        self.stack = Some(Stack { at: p, choices, pick });
        self.grid = grid.filter(|_| LUDWIG && ids.is_empty());
        if !shift {
            self.selected = ids;
        } else if ids.iter().all(|id| self.selected.contains(id)) {
            self.selected.retain(|s| !ids.contains(s));
        } else {
            self.add(ids);
        }
    }

    fn add(&mut self, ids: Vec<ItemId>) {
        for id in ids {
            if !self.selected.contains(&id) {
                self.selected.push(id);
            }
        }
    }

    /// Picks what a window or loop took: in place of the selection, or added to it with Shift.
    fn pick<'a>(&mut self, items: impl IntoIterator<Item = &'a Item>, add: bool, cx: &Cx) {
        let ids: Vec<ItemId> = items.into_iter().map(|i| ItemId(i.meta.id.clone())).collect();
        let ids = cx.active().map(|s| group::whole(s, &ids)).unwrap_or_default();
        if add {
            self.add(ids);
        } else {
            self.selected = ids;
        }
        self.grid = None;
        self.stack = None;
    }

    /// The edits that move the selection by `d`, with what goes `along`, or move copies of them.
    fn moves(&mut self, d: Vec2, copy: bool, along: &[ItemId], cx: &mut Cx) -> Outcome {
        let Some(sheet) = cx.book.sheet(cx.sheet) else { return Outcome::default() };
        let shift = Place::translate(d);
        let mut edits = Vec::new();
        let mut all = self.selected.clone();
        all.extend_from_slice(along);
        let said = cx.free(&mut all);
        let mut copies: Vec<(&Item, ItemId)> = Vec::new();
        for item in sheet.live().filter(|i| all.iter().any(|s| s.0 == i.meta.id)) {
            let place = shift.after(&item.place);
            let id = if copy {
                let id = cx.ids.item(Some(sheet));
                let Ink { pen, layer } = cx.book.ink(item);
                let body = item.body.clone();
                edits.push(Edit::Add { sheet: cx.sheet.clone(), id: id.clone(), pen, layer, body });
                copies.push((item, id.clone()));
                id
            } else {
                ItemId(item.meta.id.clone())
            };
            edits.push(Edit::Place { sheet: cx.sheet.clone(), id, place });
        }
        if copy {
            edits.extend(group::copied(cx.sheet, &copies));
            self.selected = copies.into_iter().map(|(_, id)| id).collect();
        }
        Outcome { edits, said, ..Outcome::default() }
    }

    /// The selection restyled by `f`, one edit per item it changes (a stroke has no outline to change).
    fn restyle(&mut self, cx: &mut Cx, f: &dyn Fn(Pen) -> Pen) -> Outcome {
        let Some(sheet) = cx.book.sheet(cx.sheet) else { return Outcome::default() };
        let mut free = self.selected.clone();
        let said = cx.free(&mut free);
        let edits = sheet
            .live()
            .filter(|i| free.iter().any(|s| s.0 == i.meta.id))
            .filter_map(|i| {
                let was = cx.book.pen(i);
                let pen = i.body.keeps(f(was));
                (pen != was).then(|| Edit::Restyle { sheet: cx.sheet.clone(), id: ItemId(i.meta.id.clone()), pen })
            })
            .collect();
        Outcome { edits, said, ..self.show(cx) }
    }
}

impl Tool for Select {
    fn on(&mut self, ev: &Event, cx: &mut Cx) -> Outcome {
        self.prune(cx);
        match *ev {
            Event::Begin { p, .. } if self.gathers() => {
                self.grip = Some(Grip::Window(Window { from: p.at, to: p.at }));
                self.show(cx)
            }
            Event::Begin { p, .. } => {
                self.grid = None;
                // What is selected is dragged from as far as a hand reaches, anything else only from right under it, so a finger
                // still draws a window between lines; a tap picks from as far as it reaches.
                let held = under(cx, p.at).iter().any(|id| self.selected.contains(id));
                let ids = within(cx, p.at, NEAR_PX * cx.units_per_px);
                self.grip = match held {
                    true => Some(Grip::Move {
                        from: p.at,
                        to: p.at,
                        moved: false,
                        copy: p.mods.alt,
                        added: vec![],
                        along: vec![],
                    }),
                    false => match ids.first() {
                        Some(top) => {
                            if !p.mods.shift {
                                self.selected.clear();
                            }
                            let all = cx.active().map(|s| group::whole(s, std::slice::from_ref(top)));
                            let mut added = all.unwrap_or_default();
                            added.retain(|id| !self.selected.contains(id));
                            self.selected.extend(added.iter().cloned());
                            Some(Grip::Move {
                                from: p.at,
                                to: p.at,
                                moved: false,
                                copy: p.mods.alt,
                                added,
                                along: vec![],
                            })
                        }
                        None if p.mods.shift => Some(Grip::Lasso(vec![p.at])),
                        None => Some(Grip::Window(Window { from: p.at, to: p.at })),
                    },
                };
                self.show(cx)
            }
            Event::Move { p } => {
                let slop = cx.pointer.slop_px() * cx.units_per_px;
                match &mut self.grip {
                    Some(Grip::Move { from, to, moved, along, .. }) => {
                        *to = if p.mods.shift { *from + held(p.at - *from) } else { p.at };
                        if !*moved && p.at.distance(*from) > slop {
                            *moved = true;
                            *along = region::along(cx, &self.selected);
                        }
                    }
                    Some(Grip::Lasso(path)) => path.push(p.at),
                    Some(Grip::Window(w)) => w.to = p.at,
                    None => return Outcome::default(),
                }
                self.show(cx)
            }
            Event::End { p, .. } => {
                let shift = p.mods.shift || self.gathers();
                let was = self.gathers().then(|| self.selected.clone());
                match self.grip.take() {
                    Some(Grip::Move { from, moved: true, copy, along, .. }) => {
                        let d = if shift { held(p.at - from) } else { p.at - from };
                        let moved = self.moves(d, copy, &along, cx);
                        self.stack = None;
                        return Outcome { edits: moved.edits, said: moved.said, ..self.show(cx) };
                    }
                    Some(Grip::Move { added, .. }) => {
                        // A tap: undo what the press assumed, then pick as a tap does.
                        self.selected.retain(|s| !added.contains(s));
                        self.tap(p.at, shift, cx);
                    }
                    Some(Grip::Lasso(path)) => {
                        let ink = path.windows(2).map(|w| w[1].distance(w[0])).sum::<f64>();
                        if ink <= cx.pointer.slop_px() * cx.units_per_px {
                            self.tap(p.at, shift, cx);
                        } else if let Some(sheet) = cx.book.sheet(cx.sheet) {
                            self.pick(hit::lasso(cx.book, sheet, &path, Take::Touch), shift, cx);
                        }
                    }
                    Some(Grip::Window(w)) => {
                        let b = w.bounds();
                        if (b.max - b.min).x.max((b.max - b.min).y) <= cx.pointer.slop_px() * cx.units_per_px {
                            self.tap(p.at, shift, cx);
                        } else if let Some(sheet) = cx.book.sheet(cx.sheet) {
                            self.pick(w.items(cx.book, sheet), shift, cx);
                        }
                    }
                    None => {}
                }
                self.before.extend(was.filter(|was| *was != self.selected));
                self.show(cx)
            }
            Event::Cancel => {
                self.grip = None;
                self.show(cx)
            }
            Event::Settled { .. } | Event::Hover { .. } => Outcome::default(),
        }
    }

    fn finish(&mut self, _cx: &mut Cx) -> Outcome {
        self.abort()
    }

    fn abort(&mut self) -> Outcome {
        self.selected.clear();
        self.grid = None;
        self.before.clear();
        self.grip = None;
        self.stack = None;
        Outcome::clear()
    }

    fn busy(&self) -> bool {
        !self.selected.is_empty() || self.grid.is_some() || self.grip.is_some()
    }

    fn backs(&self) -> bool {
        self.gathers() && !self.before.is_empty()
    }

    fn follow(&mut self, cx: &mut Cx) -> Option<Draft> {
        self.grip.is_none().then(|| self.draft(cx))
    }

    fn act(&mut self, act: &Act, cx: &mut Cx) -> Outcome {
        self.prune(cx);
        match act {
            Act::Part(..) | Act::Parts(_) | Act::Grid(_) | Act::Dress(_) => Outcome::default(),
            Act::Delete if self.gathers() => Outcome::default(),
            Act::Cycle => {
                let Some(s) = &self.stack else { return Outcome::default() };
                let at = s.at;
                if s.choices.len() < 2
                    || !s.choices.iter().flatten().all(|id| cx.active().is_some_and(|sh| sh.item(id).is_some()))
                {
                    return Outcome::default();
                }
                if self.gathers() {
                    // The next one in place of this one, beside what was picked elsewhere.
                    let last = s.choices[s.pick].clone();
                    self.selected.retain(|id| !last.contains(id));
                }
                self.tap(at, self.gathers(), cx);
                self.show(cx)
            }
            // Too much hangs on it for one key (V241).
            Act::Delete if LUDWIG && self.grid.is_some() => Outcome {
                said: Some("the grid stays: Delete at the foot of its window, Properties, takes it away".into()),
                ..Outcome::default()
            },
            Act::Delete => {
                let mut free = std::mem::take(&mut self.selected);
                let said = cx.free(&mut free);
                self.stack = None;
                let edits = free.into_iter().map(|id| Edit::Delete { sheet: cx.sheet.clone(), id }).collect();
                Outcome { said, ..Outcome::commit(edits) }
            }
            Act::Restyle(change) => self.restyle(cx, &|p| change.apply(p)),
            Act::Back => {
                self.selected = self.before.pop().unwrap_or_default();
                self.stack = None;
                self.prune(cx);
                self.show(cx)
            }
            Act::Text { .. } | Act::Close | Act::Reference | Act::Measure(_) | Act::Steps(_) => Outcome::default(),
        }
    }

    fn status(&self) -> Status {
        let choice = self.stack.as_ref().filter(|s| s.choices.len() > 1).map(|s| [s.pick, s.choices.len()]);
        Status { selected: self.selected.len(), choice, grid: self.grid.clone(), ..Status::default() }
    }

    fn talk(&self, _at: &Where) -> Talk {
        let talk = match self.selected.len() {
            0 if self.gathers() => Talk::new("Pick what to work on, or drag a window round it · Esc cancels"),
            n if self.gathers() => Talk::picked(n),
            0 if LUDWIG && self.grid.is_some() => {
                Talk::new("The grid · Properties tells it, and changes or deletes it")
            }
            0 => Talk::default(),
            n => Talk::new(format!("{n} selected · Delete removes · Alt drag copies")),
        };
        talk.of_several(self.status().choice)
    }

    fn latching(&self) -> bool {
        false
    }

    fn aided(&self) -> bool {
        false
    }

    fn selection(&self) -> Vec<ItemId> {
        self.selected.clone()
    }

    fn held(&self) -> Option<&ItemId> {
        self.selected.first().filter(|_| !self.gathers())
    }

    fn hand(&mut self, items: Vec<ItemId>, cx: &mut Cx) -> Outcome {
        self.selected = items;
        self.grid = None;
        self.stack = None;
        self.prune(cx);
        Outcome::draft(self.draft(cx))
    }
}
