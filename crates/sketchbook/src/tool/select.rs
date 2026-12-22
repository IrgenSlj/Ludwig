//! Select and arrange: pick items, move them, copy them, delete them.
//!
//! A press on an item drags it (and the rest of the selection, if it is selected); a press on empty paper drags a
//! window ([`Window`]: dragged right it picks what lies inside, dragged left what it touches), or with Shift a
//! freehand loop that picks what it touches and adds it. A tap picks the topmost item under it; a second tap at the same spot, or Tab,
//! steps down through the items there. Shift adds to or takes from the selection; Alt while dragging leaves the
//! originals and moves copies; Shift held while moving keeps the move level, plumb or on a diagonal ([`held`]). A move
//! is one undo step. The selection is outlined in the draft and lives only in
//! the tool: undo drops what no longer exists.

use super::{Act, Cx, Draft, Event, Outcome, Status, Tool, under};
use crate::{Dir2, Point2, Vec2};
use ludwig_book::edit::Edit;
use ludwig_book::hit::{self, Take, Window};
use ludwig_book::layer::Ink;
use ludwig_book::model::{ItemId, Place};
use ludwig_book::paint::{self, Geom, Part, SELECT};
use ludwig_book::pen::Pen;
use ludwig_math::angle;

/// How far past an item's ink a press still takes it, screen px.
const REACH_PX: f64 = 6.0;
/// A second tap this close to the first steps down through the stack, screen px.
const SAME_PX: f64 = 6.0;
/// A press that moves less than this is a tap, screen px.
const SLOP_PX: f64 = 3.0;

/// A move held to the nearest of level, plumb and the two diagonals (Shift while moving), its length along it kept.
fn held(d: Vec2) -> Vec2 {
    let Some(dir) = Dir2::new(d) else { return d };
    let eight = angle::directions_15().into_iter().step_by(3);
    let best = eight.fold(Dir2::X, |b, u| if dir.dot(u) > dir.dot(b) { u } else { b });
    best * d.dot(best.vec())
}

#[derive(Clone, Debug, PartialEq)]
enum Grip {
    /// Dragging the selection from `from`; `added` when the press itself put the item into the selection.
    Move { from: Point2, to: Point2, moved: bool, copy: bool, added: Option<ItemId> },
    /// Drawing a window.
    Window(Window),
    /// Drawing a freehand loop (Shift).
    Lasso(Vec<Point2>),
}

/// The items under one spot, topmost first, and which of them the last tap there picked.
#[derive(Clone, Debug, PartialEq)]
struct Stack {
    at: Point2,
    ids: Vec<ItemId>,
    pick: usize,
}

#[derive(Clone, Debug, Default)]
pub struct Select {
    selected: Vec<ItemId>,
    grip: Option<Grip>,
    stack: Option<Stack>,
}

impl Select {
    pub fn new() -> Self {
        Self::default()
    }

    /// Drop selected ids that are no longer live (an undo, a peer's delete).
    fn prune(&mut self, cx: &Cx) {
        let Some(sheet) = cx.active() else { return self.selected.clear() };
        self.selected.retain(|id| sheet.item(id).is_some_and(|i| !i.meta.deleted));
    }

    /// The selection outlined, and moved by `d` while it is dragged.
    fn draft(&self, cx: &mut Cx) -> Draft {
        let Some(sheet) = cx.book.sheet(cx.sheet) else { return Draft::default() };
        let mut draft = Draft::default();
        let (d, copy) = match &self.grip {
            Some(Grip::Move { from, to, moved: true, copy, .. }) => (*to - *from, *copy),
            _ => (Vec2::ZERO, false),
        };
        let moving = d != Vec2::ZERO;
        for item in sheet.live().filter(|i| self.selected.iter().any(|s| s.0 == i.meta.id)) {
            let derived = cx.cache.get(cx.book, cx.sheet, item);
            if moving {
                draft.parts.extend(derived.parts.iter().map(|p| p.moved(d)));
                if !copy {
                    draft.hidden.push(ItemId(item.meta.id.clone()));
                }
            }
            if let Some(b) = derived.bounds {
                let ring = hit::Bounds { min: b.min + d, max: b.max + d }.ring();
                draft.parts.push(Part { geom: Geom::Frame(ring), colour: SELECT });
            }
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
        let ids = under(cx, p, REACH_PX * cx.units_per_px);
        if ids.is_empty() {
            self.stack = None;
            if !shift {
                self.selected.clear();
            }
            return;
        }
        let near = SAME_PX * cx.units_per_px;
        let pick = match &self.stack {
            Some(s) if s.ids == ids && s.at.distance(p) <= near => (s.pick + 1) % ids.len(),
            _ => 0,
        };
        let id = ids[pick].clone();
        self.stack = Some(Stack { at: p, ids, pick });
        if shift {
            match self.selected.iter().position(|s| *s == id) {
                Some(i) => drop(self.selected.remove(i)),
                None => self.selected.push(id),
            }
        } else {
            self.selected = vec![id];
        }
    }

    /// Picks what a window or loop took: in place of the selection, or added to it with Shift.
    fn pick(&mut self, ids: Vec<ItemId>, add: bool) {
        if !add {
            self.selected.clear();
        }
        for id in ids {
            if !self.selected.contains(&id) {
                self.selected.push(id);
            }
        }
        self.stack = None;
    }

    /// The edits that move the selection by `d`, or move copies of it.
    fn moves(&mut self, d: Vec2, copy: bool, cx: &mut Cx) -> Vec<Edit> {
        let Some(sheet) = cx.book.sheet(cx.sheet) else { return Vec::new() };
        let shift = Place::translate(d);
        let mut edits = Vec::new();
        let mut copies = Vec::new();
        for item in sheet.live().filter(|i| self.selected.iter().any(|s| s.0 == i.meta.id)) {
            let place = shift.after(&item.place);
            let id = if copy {
                let id = cx.ids.item(Some(sheet));
                let Ink { pen, layer } = cx.book.ink(item);
                let body = item.body.clone();
                edits.push(Edit::Add { sheet: cx.sheet.clone(), id: id.clone(), pen, layer, body });
                copies.push(id.clone());
                id
            } else {
                ItemId(item.meta.id.clone())
            };
            edits.push(Edit::Place { sheet: cx.sheet.clone(), id, place });
        }
        if copy {
            self.selected = copies;
        }
        edits
    }

    /// The selection restyled by `f`, one edit per item it changes (a stroke has no outline to change).
    fn restyle(&mut self, cx: &mut Cx, f: &dyn Fn(Pen) -> Pen) -> Outcome {
        let Some(sheet) = cx.book.sheet(cx.sheet) else { return Outcome::default() };
        let edits = sheet
            .live()
            .filter(|i| self.selected.iter().any(|s| s.0 == i.meta.id))
            .filter_map(|i| {
                let was = cx.book.pen(i);
                let pen = i.body.keeps(f(was));
                (pen != was).then(|| Edit::Restyle { sheet: cx.sheet.clone(), id: ItemId(i.meta.id.clone()), pen })
            })
            .collect();
        Outcome { edits, ..self.show(cx) }
    }
}

impl Tool for Select {
    fn on(&mut self, ev: &Event, cx: &mut Cx) -> Outcome {
        self.prune(cx);
        match *ev {
            Event::Begin { p, .. } => {
                let ids = under(cx, p.at, REACH_PX * cx.units_per_px);
                self.grip = match ids.iter().find(|id| self.selected.contains(id)) {
                    Some(_) => Some(Grip::Move { from: p.at, to: p.at, moved: false, copy: p.mods.alt, added: None }),
                    None => match ids.first() {
                        Some(top) => {
                            if !p.mods.shift {
                                self.selected.clear();
                            }
                            self.selected.push(top.clone());
                            let added = Some(top.clone());
                            Some(Grip::Move { from: p.at, to: p.at, moved: false, copy: p.mods.alt, added })
                        }
                        None if p.mods.shift => Some(Grip::Lasso(vec![p.at])),
                        None => Some(Grip::Window(Window { from: p.at, to: p.at })),
                    },
                };
                self.show(cx)
            }
            Event::Move { p } => {
                let slop = SLOP_PX * cx.units_per_px;
                match &mut self.grip {
                    Some(Grip::Move { from, to, moved, .. }) => {
                        *to = if p.mods.shift { *from + held(p.at - *from) } else { p.at };
                        *moved |= p.at.distance(*from) > slop;
                    }
                    Some(Grip::Lasso(path)) => path.push(p.at),
                    Some(Grip::Window(w)) => w.to = p.at,
                    None => return Outcome::default(),
                }
                self.show(cx)
            }
            Event::End { p, .. } => {
                let shift = p.mods.shift;
                match self.grip.take() {
                    Some(Grip::Move { from, moved: true, copy, .. }) => {
                        let d = if shift { held(p.at - from) } else { p.at - from };
                        let edits = self.moves(d, copy, cx);
                        self.stack = None;
                        return Outcome { edits, ..self.show(cx) };
                    }
                    Some(Grip::Move { added, .. }) => {
                        // A tap: undo what the press assumed, then pick as a tap does.
                        if let Some(id) = added {
                            self.selected.retain(|s| *s != id);
                        }
                        self.tap(p.at, shift, cx);
                    }
                    Some(Grip::Lasso(path)) => {
                        let ink = path.windows(2).map(|w| w[1].distance(w[0])).sum::<f64>();
                        if ink <= SLOP_PX * cx.units_per_px {
                            self.tap(p.at, shift, cx);
                        } else if let Some(sheet) = cx.book.sheet(cx.sheet) {
                            let ids = hit::lasso(cx.book, sheet, &path, Take::Touch)
                                .into_iter()
                                .map(|i| ItemId(i.meta.id.clone()));
                            self.pick(ids.collect(), shift);
                        }
                    }
                    Some(Grip::Window(w)) => {
                        let b = w.bounds();
                        if (b.max - b.min).x.max((b.max - b.min).y) <= SLOP_PX * cx.units_per_px {
                            self.tap(p.at, shift, cx);
                        } else if let Some(sheet) = cx.book.sheet(cx.sheet) {
                            let ids = w.items(cx.book, sheet).into_iter().map(|i| ItemId(i.meta.id.clone()));
                            self.pick(ids.collect(), shift);
                        }
                    }
                    None => {}
                }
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
        self.grip = None;
        self.stack = None;
        Outcome::clear()
    }

    fn busy(&self) -> bool {
        !self.selected.is_empty() || self.grip.is_some()
    }

    fn act(&mut self, act: &Act, cx: &mut Cx) -> Outcome {
        self.prune(cx);
        match act {
            Act::Cycle => {
                let Some(s) = &self.stack else { return Outcome::default() };
                let (at, ids) = (s.at, s.ids.clone());
                if ids.len() < 2 || !ids.iter().all(|id| cx.active().is_some_and(|sh| sh.item(id).is_some())) {
                    return Outcome::default();
                }
                self.tap(at, false, cx);
                self.show(cx)
            }
            Act::Delete => {
                let edits =
                    self.selected.drain(..).map(|id| Edit::Delete { sheet: cx.sheet.clone(), id }).collect::<Vec<_>>();
                self.stack = None;
                Outcome::commit(edits)
            }
            Act::Restyle(change) => self.restyle(cx, &|p| change.apply(p)),
            Act::Text { .. } => Outcome::default(),
        }
    }

    fn status(&self) -> Status {
        let choice = self.stack.as_ref().filter(|s| s.ids.len() > 1).map(|s| [s.pick, s.ids.len()]);
        Status { selected: self.selected.len(), choice, ..Status::default() }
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

    fn hand(&mut self, items: Vec<ItemId>, cx: &mut Cx) -> Outcome {
        self.selected = items;
        self.stack = None;
        self.prune(cx);
        Outcome::draft(self.draft(cx))
    }
}
