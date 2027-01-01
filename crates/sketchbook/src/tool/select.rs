//! Select and arrange: pick items, move them, copy them, delete them.
//!
//! A press on an item drags it (and the rest of the selection, if it is selected); a press on empty paper drags a
//! window ([`Window`]: dragged right it picks what lies inside, dragged left what it touches), or with Shift a
//! freehand loop that picks what it touches and adds it. A tap picks the topmost item under it; a second tap at the same spot, or Tab,
//! steps down through the items there. An item of a group is picked with all of it ([`group`]), and by itself at the next step. Shift adds to or takes from the selection; Alt while dragging leaves the
//! originals and moves copies; Shift held while moving keeps the move level, plumb or on a diagonal ([`held`]). A move
//! is one undo step. The selection shows in its own colour in the draft ([`picked`]) and lives only in
//! the tool: undo drops what no longer exists.
//!
//! A tap on a line of the building's grid takes that line, after the things that lie there, and the next tap there all of the
//! grid (DS6). Shift adds a line or takes it away again. A drag from a line moves it: the command Move takes over there.
//!
//! A press on the number of a dimension that is already the one thing selected opens it for typing, as the dimension tool does ([`Dimensioner`]).
//!
//! Solids are picked with the things, in 3D ([`Things`]): on the drawing the lines of each are lit, and Shift on its outline lets it go.
//!
//! A command that works on things, started with none selected, first has them picked by this same tool ([`Select::for_command`]):
//! each tap and each window adds, nothing moves, and Enter goes on.

use super::talk::{Talk, Where};
use super::{
    Act, Away, Cx, Dimensioner, Draft, Event, Outcome, Point, Pull, Spot, Status, Things, Tool, by_sheet, matcher,
    picked, region, under, within,
};
use crate::taps::{NEAR_PX, Pointer};
use crate::{Dir2, Point2, Vec2};
use ludwig_book::card::joined;
use ludwig_book::edit::Edit;
use ludwig_book::grid::{GridId, shown};
use ludwig_book::group;
use ludwig_book::hit::{self, Take, Window};
use ludwig_book::layer::Ink;
use ludwig_book::made;
use ludwig_book::model::{Book, Item, ItemId, Place, SheetId};
use ludwig_book::paint::{self, CASING, Geom, Part, SELECT};
use ludwig_book::pen::Pen;
use ludwig_book::scale::length;
use ludwig_book::section;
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
    Move { from: Point2, to: Point2, moved: bool, copy: bool, added: Things, along: Vec<ItemId> },
    /// Drawing a window.
    Window(Window),
    /// Drawing a freehand loop (Shift).
    Lasso(Vec<Point2>),
    /// On a line of the grid, not yet moved: from there on the command that moves lines has it.
    Line { from: Point2, of: OfGrid },
}

/// What there is to pick under one spot, topmost first, an item's group before it, and which the last tap there picked.
#[derive(Clone, Debug, PartialEq)]
struct Stack {
    at: Point2,
    choices: Vec<Things>,
    pick: usize,
}

/// What is chosen of a grid of the building: the lines with these keys, or all of it where there are none.
#[derive(Clone, Debug, PartialEq)]
struct OfGrid {
    grid: GridId,
    lines: Vec<u32>,
}

#[derive(Clone, Debug, Default)]
pub struct Select {
    picked: Things,
    /// A grid of the building is chosen, or lines of it, and nothing else.
    grid: Option<OfGrid>,
    /// The line whose name the pointer is on: what lies under the name is not picked.
    name: Option<OfGrid>,
    grip: Option<Grip>,
    /// Where the drag began of what a command moves: the chosen line of the grid, or a solid by its line in a section.
    drags: Option<Point2>,
    /// The point of the picked line that the press took hold of; Stretch or Move has it once it is dragged.
    pull: Option<Pull>,
    stack: Option<Stack>,
    /// It picks for a command: what is picked adds up, and is not moved, changed or deleted.
    gathers: bool,
    /// What was picked before each pick for that command, for undo.
    before: Vec<Things>,
    /// While just these are chosen, only those stay lit ([`Act::Light`]).
    light: Option<(Vec<ItemId>, Vec<ItemId>)>,
    /// The next thing clicked gives its look to those that are lit ([`Act::Like`]).
    likens: bool,
    /// The number of the selected dimension, while it is typed.
    number: Dimensioner,
}

/// What a tap at `p` can pick.
pub(crate) fn choices(cx: &mut Cx, p: Point2) -> Vec<Things> {
    let mut out: Vec<Things> = Vec::new();
    for id in under(cx, p) {
        let one = Things::drawn(cx.book, cx.sheet, vec![id]);
        let whole = one.whole(cx.book, cx.sheet);
        for things in [whole, one] {
            if !out.contains(&things) {
                out.push(things);
            }
        }
    }
    out
}

/// What a tap at `p` can pick of the grids: each line seen there, then all of the grid that the first one is of.
fn of_grids(cx: &Cx, p: Point2) -> Vec<OfGrid> {
    let mut out = Vec::new();
    if !cx.layered {
        return out;
    }
    let Some(sheet) = cx.active() else { return out };
    for end in shown::lines_at(cx.book, sheet, p, cx.reach()) {
        out.push(OfGrid { grid: end.grid, lines: vec![end.line.key] });
    }
    if let Some(OfGrid { grid, .. }) = out.first() {
        out.push(OfGrid { grid: grid.clone(), lines: vec![] });
    }
    out
}

impl OfGrid {
    /// It without the lines that are gone; `None` where none of them is left, or the grid is not.
    fn left(mut self, book: &Book) -> Option<Self> {
        let grid = book.grid(&self.grid)?;
        let all = self.lines.is_empty();
        self.lines.retain(|key| grid.def.across.iter().chain(&grid.def.up).any(|l| l.key == *key));
        (all || !self.lines.is_empty()).then_some(self)
    }

    /// Whether its lines are all among those of `all`.
    fn in_all(&self, all: &Self) -> bool {
        self.grid == all.grid && (all.lines.is_empty() || self.lines.iter().all(|key| all.lines.contains(key)))
    }

    /// With the one line of `other` too, or without it where it was there. All of the lines are the grid.
    fn with(mut self, other: Self, book: &Book) -> Option<Self> {
        let grid = book.grid(&self.grid).filter(|_| self.grid == other.grid);
        let (Some(grid), [key]) = (grid, &other.lines[..]) else { return Some(other) };
        let all = || grid.def.across.iter().chain(&grid.def.up).map(|l| l.key);
        if self.lines.is_empty() {
            self.lines = all().collect();
        }
        if self.lines.contains(key) {
            self.lines.retain(|k| k != key);
            return (!self.lines.is_empty()).then_some(self);
        }
        self.lines.push(*key);
        if all().all(|k| self.lines.contains(&k)) {
            self.lines.clear();
        }
        Some(self)
    }

    /// The line after the last of them alone: the numbers, then the letters, then the numbers again.
    fn next(&mut self, book: &Book) {
        let Some(grid) = book.grid(&self.grid) else { return };
        let all: Vec<u32> = grid.def.across.iter().chain(&grid.def.up).map(|l| l.key).collect();
        let last = all.iter().rposition(|key| self.lines.contains(key));
        self.lines = all.get(last.map_or(0, |i| (i + 1) % all.len())).copied().into_iter().collect();
    }

    /// Takes its lines away; what stands on them stays. All of a grid goes in its window: too much hangs on it for one key (V241).
    fn delete(&self, book: &Book) -> Outcome {
        let Some(grid) = book.grid(&self.grid).filter(|_| !self.lines.is_empty()) else {
            return Outcome::default().saying("the grid stays: Delete in its window, under Look, takes it away");
        };
        let mut def = grid.def.clone();
        for line in grid.def.across.iter().chain(&grid.def.up).filter(|l| self.lines.contains(&l.key)) {
            if line.held {
                return Outcome::default().saying(format!("Line {} is locked", line.name));
            }
            def.remove(line.key);
        }
        Outcome::commit(vec![Edit::SetGrid { id: grid.id(), def }])
    }

    fn talk(&self, book: &Book) -> Talk {
        let Some(grid) = book.grid(&self.grid).filter(|_| !self.lines.is_empty()) else {
            return Talk::new("The grid · its window has its lines, Properties its look");
        };
        let rows = [&grid.def.across, &grid.def.up];
        let lines: Vec<_> = rows.into_iter().flatten().filter(|l| self.lines.contains(&l.key)).collect();
        let names: Vec<&str> = lines.iter().map(|l| l.name.as_str()).collect();
        let (s, them) = if names.len() == 1 { ("", "it") } else { ("s", "them") };
        // One line says where it is too, for who does not see the numbers on it.
        let mut said = format!("Grid line{s} {}", joined(&names, ", "));
        if let [one] = lines[..]
            && let Some(row) = rows.into_iter().find(|row| row.iter().any(|l| l.key == one.key))
            && let Some(i) = row.iter().position(|l| l.key == one.key)
            && let Some(by) = row.get(if i == 0 { 1 } else { i - 1 })
        {
            said += &format!(", {} from line {}", length((one.place - by.place).abs()), by.name);
        }
        if lines.iter().any(|l| l.held) {
            said += ", locked";
        } else {
            said += &format!(" · Enter or an arrow key moves {them}");
        }
        Talk::new(format!("{said} · Delete removes {them}"))
    }
}

fn same(a: &[Things], b: &[Things]) -> bool {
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

    /// Drop selected ids that are no longer live (an undo, a peer's delete).
    fn prune(&mut self, cx: &Cx) {
        self.grid = self.grid.take().and_then(|of| of.left(cx.book));
        self.picked.prune(cx.book, cx.sheet);
        if self.picked.items.is_empty() {
            self.number = Dimensioner::new();
        }
    }

    /// Takes the next of what lies where the hand pointed in place of the one that is picked.
    fn cycle(&mut self, cx: &mut Cx) -> Outcome {
        if !self.things_there()
            && let Some(of) = &mut self.grid
        {
            of.next(cx.book);
            self.stack = None;
            return self.show(cx);
        }
        let Some(s) = &self.stack else { return Outcome::default() };
        let at = s.at;
        let there = |things: &Things| {
            let mut left = things.clone();
            left.prune(cx.book, cx.sheet);
            left == *things
        };
        if s.choices.len() < 2 || !s.choices.iter().all(there) {
            return Outcome::default();
        }
        if self.gathers {
            // The next one in place of this one, beside what was picked elsewhere.
            let last = s.choices[s.pick].clone();
            self.picked = std::mem::take(&mut self.picked).less(&last);
        }
        self.tap(at, self.gathers, cx);
        self.show(cx)
    }

    /// Another drawing came in hand in place of `from`: what is picked stays so, and what belongs to that one alone is let go.
    fn turned(&mut self, from: &SheetId, cx: &mut Cx) -> Outcome {
        if self.picked.is_empty() && self.grid.is_none() {
            return Outcome::default();
        }
        for things in std::iter::once(&mut self.picked).chain(&mut self.before) {
            *things = std::mem::take(things).on(cx.book, from, cx.sheet);
        }
        (self.grid, self.stack, self.grip, self.light) = (None, None, None, None);
        self.prune(cx);
        self.show(cx)
    }

    /// Those of the selected that a change is for: all of them, or those that alone stay lit.
    fn lit(&self) -> &[ItemId] {
        let light = self.light.as_ref().filter(|(of, _)| *of == self.picked.items);
        light.map_or(&self.picked.items, |(_, lit)| lit)
    }

    /// While the look is asked for: the thing clicked gives it to those that are lit, as one step, and all stay selected.
    fn liken(&mut self, ev: &Event, cx: &mut Cx) -> Outcome {
        let Event::End { p, tap: Some(_) } = ev else { return Outcome::default() };
        let mut lit = Things { items: self.lit().to_vec(), away: self.picked.away.clone(), ..Things::default() };
        let said = lit.free(cx.book, cx.sheet);
        let Some(edits) = matcher::from(p.at, &lit, cx) else {
            return Outcome {
                refusal: Some("nothing lies there: click the thing to copy from".into()),
                ..self.show(cx)
            };
        };
        self.likens = false;
        let why = || said.clone().map_or("they look like that already".into(), Into::into);
        let refusal = edits.is_empty().then(why);
        Outcome { edits, said, refusal, ..self.show(cx) }
    }

    /// The number of the one dimension selected, where `p` is on it; a locked one is refused.
    fn opens(&mut self, p: Point2, cx: &mut Cx) -> Option<Outcome> {
        let [id] = &self.picked.items[..] else { return None };
        if self.picked.len() > 1 {
            return None;
        }
        let opened = self.number.open_number(id, p, cx)?;
        let mut free = vec![id.clone()];
        let locked = group::free(cx.book, cx.active()?, &mut free);
        if free.is_empty() {
            self.number = Dimensioner::new();
            return Some(Outcome { refusal: locked.map(Into::into), ..self.show(cx) });
        }
        self.stack = None;
        Some(opened)
    }

    /// What a drag from here moves of the grid, where nothing else lies there: the line, and with it the picked ones of its row where
    /// it is one of them. A finger takes only a picked line: with it one also draws a window.
    fn grasped(&self, p: Point2, cx: &Cx) -> Option<OfGrid> {
        let sheet = cx.active().filter(|_| cx.layered)?;
        let picked = |of: &OfGrid| self.grid.as_ref().is_some_and(|all| of.in_all(all));
        let line = match &self.name {
            Some(line) => Some(line.clone()),
            None => shown::lines_at(cx.book, sheet, p, cx.reach()).into_iter().find_map(|end| {
                let near = shown::lines_at(cx.book, sheet, p, NEAR_PX * cx.units_per_px).contains(&end);
                Some(OfGrid { grid: end.grid, lines: vec![end.line.key] }).filter(|of| near || picked(of))
            }),
        }?;
        let Some(all) = self.grid.as_ref().filter(|_| picked(&line)) else {
            return Some(line).filter(|_| cx.pointer != Pointer::Touch);
        };
        let def = &cx.book.grid(&line.grid)?.def;
        let row = if def.across.iter().any(|l| line.lines.contains(&l.key)) { &def.across } else { &def.up };
        let with = |key: &u32| all.lines.contains(key) || line.lines.contains(key);
        Some(OfGrid { lines: row.iter().map(|l| l.key).filter(with).collect(), ..line })
    }

    /// What a drag on this drawing carries: the things that are selected, and the outlines of the solids that go whole.
    fn carried(&self, cx: &Cx) -> Vec<ItemId> {
        let mut all = Things { items: self.picked.items.clone(), ..Things::default() };
        all.add(Things { items: self.picked.outlines(cx.book, cx.sheet), ..Things::default() });
        all.items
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
        let mut lit = if moving { self.carried(cx) } else { self.lit().to_vec() };
        lit.extend(along.iter().cloned());
        if moving && !copy {
            draft.hidden = lit.iter().filter(|id| sheet.item(id).is_some_and(|i| !i.meta.deleted)).cloned().collect();
        }
        let Things { away, solids, .. } = if moving { Things::default() } else { self.picked.clone() };
        let points = (!self.gathers && self.grid.is_none()).then(|| cx.points_of(&self.picked)).flatten();
        draft.parts = picked::parts(cx.book, cx.sheet, &Things { items: lit, away, solids }, d, points, cx.cache);
        if let Some(of) = &self.grid {
            // On a light casing, which carries it on a dark sheet.
            let segs = shown::lines(cx.book, sheet, &of.grid, &of.lines);
            for (px, colour) in [(5.0, CASING), (2.0, SELECT)] {
                let geom = Geom::Lines { segs: segs.clone(), width: px * cx.units_per_px };
                draft.parts.push(Part { geom, colour });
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
        let (mut choices, mut grids) = match &self.name {
            Some(line) => (Vec::new(), vec![line.clone(), OfGrid { lines: vec![], ..line.clone() }]),
            _ if self.gathers => (choices(cx, p), Vec::new()),
            _ => (choices(cx, p), of_grids(cx, p)),
        };
        let was = self.grid.take();
        if shift {
            // With Shift lines are added to lines, and things to things.
            if choices.is_empty() && self.picked.is_empty() && !grids.is_empty() {
                let one = grids.swap_remove(0);
                self.grid = if let Some(was) = was { was.with(one, cx.book) } else { Some(one) };
                self.stack = None;
                return;
            }
            grids.clear();
        }
        let items = choices.len();
        choices.extend(grids.iter().map(|_| Things::default())); // nothing: what is of a grid
        if choices.is_empty() {
            self.stack = None;
            if !shift {
                self.picked = Things::default();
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
        let things = choices[pick].clone();
        self.stack = Some(Stack { at: p, choices, pick });
        self.grid = pick.checked_sub(items).and_then(|i| grids.into_iter().nth(i));
        if shift && self.picked.lets_go_by(&things.items, cx.book, cx.sheet) {
            return;
        }
        self.picked.takes(things, shift);
    }

    /// Whether the last tap was on things too, and not on the grid alone.
    fn things_there(&self) -> bool {
        self.stack.as_ref().is_some_and(|s| s.choices.iter().any(|things| !things.is_empty()))
    }

    /// Picks what a window or loop took: in place of the selection, or added to it with Shift.
    fn pick<'a>(&mut self, items: impl IntoIterator<Item = &'a Item>, add: bool, cx: &Cx) {
        let ids = items.into_iter().map(|i| ItemId(i.meta.id.clone())).collect();
        let picks = Things::drawn(cx.book, cx.sheet, ids).whole(cx.book, cx.sheet);
        if add {
            self.picked.add(picks);
        } else {
            self.picked = picks;
        }
        self.grid = None;
        self.stack = None;
    }

    /// The edits that move the selection by `d`, with what goes `along`, or move copies of them.
    fn moves(&mut self, d: Vec2, copy: bool, along: &[ItemId], cx: &mut Cx) -> Outcome {
        let Some(sheet) = cx.book.sheet(cx.sheet) else { return Outcome::default() };
        let shift = Place::translate(d);
        let mut edits = Vec::new();
        let own = self.carried(cx);
        let mut all = own.clone();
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
            edits.extend(made::copies(sheet, &copies));
            self.picked = Things { items: copies.into_iter().map(|(_, id)| id).collect(), ..Things::default() };
        } else {
            edits.extend(cx.along(&own, d).1);
        }
        let stay = |n: usize, what: &str| match n {
            0 => None,
            1 => Some(format!("one {what} stays: Move takes it along")),
            n => Some(format!("{n} {what}s stay: Move takes them along")),
        };
        let solids = stay(self.picked.not_whole(cx.book, cx.sheet), "solid");
        let lines = stay(self.picked.away.len(), "line of another drawing");
        let said = said.into_iter().chain(solids).chain(lines).reduce(|a, b| format!("{a}, {b}"));
        Outcome { edits, said, ..Outcome::default() }
    }

    /// The selection restyled by `f`, one edit per item it changes (a stroke has no outline to change).
    fn restyle(&mut self, cx: &mut Cx, f: &dyn Fn(Pen) -> Pen) -> Outcome {
        let mut free = self.picked.clone();
        let said = free.free(cx.book, cx.sheet);
        let mut edits = Vec::new();
        for (on, ids) in std::iter::once((cx.sheet.clone(), free.items)).chain(by_sheet(&free.away)) {
            let Some(sheet) = cx.book.sheet(&on) else { continue };
            for item in sheet.live().filter(|i| ids.iter().any(|s| s.0 == i.meta.id)) {
                let was = cx.book.pen(item);
                let pen = item.body.keeps(f(was));
                if pen != was {
                    edits.push(Edit::Restyle { sheet: on.clone(), id: ItemId(item.meta.id.clone()), pen });
                }
            }
        }
        Outcome { edits, said, ..self.show(cx) }
    }

    /// A press takes hold of what is selected, of what lies under it, of a line of the grid, or begins a window or a loop.
    fn press(&mut self, p: Point, cx: &mut Cx) -> Outcome {
        self.drags = None;
        self.pull = self.pulled(p, cx);
        let line = if !p.mods.shift { self.grasped(p.at, cx) } else { None };
        let stays = |of: &OfGrid| p.mods.shift || line.as_ref().is_some_and(|l| l.in_all(of));
        self.grid = self.grid.take().filter(stays);
        // What is selected is dragged from as far as a hand reaches, anything else only from right under it, so a finger
        // still draws a window between lines; a tap picks from as far as it reaches.
        let named = self.name.is_some();
        let own = self.carried(cx);
        let held = |id: &ItemId| {
            own.contains(id)
                || Things::drawn(cx.book, cx.sheet, vec![id.clone()]).away.iter().any(|l| self.picked.away.contains(l))
        };
        let held = self.pull.is_some() || !named && under(cx, p.at).iter().any(held);
        let ids = if named { Vec::new() } else { within(cx, p.at, NEAR_PX * cx.units_per_px) };
        self.grip = match held {
            true => {
                let added = Things::default();
                Some(Grip::Move { from: p.at, to: p.at, moved: false, copy: p.mods.alt, added, along: vec![] })
            }
            false => match ids.first() {
                Some(top) => {
                    if !p.mods.shift {
                        self.picked = Things::default();
                    }
                    let whole = Things::drawn(cx.book, cx.sheet, vec![top.clone()]).whole(cx.book, cx.sheet);
                    let added = whole.less(&self.picked);
                    self.picked.add(added.clone());
                    Some(Grip::Move { from: p.at, to: p.at, moved: false, copy: p.mods.alt, added, along: vec![] })
                }
                None if p.mods.shift => Some(Grip::Lasso(vec![p.at])),
                None if let Some(of) = line => Some(Grip::Line { from: p.at, of }),
                None => Some(Grip::Window(Window { from: p.at, to: p.at })),
            },
        };
        self.show(cx)
    }

    /// The point that shows of the one line picked here, where a press lies on it; with Alt the line is copied as it is.
    fn pulled(&self, p: Point, cx: &Cx) -> Option<Pull> {
        let [id] = &self.picked.items[..] else { return None };
        let units_per_px = cx.points_of(&self.picked).filter(|_| !p.mods.alt && !p.mods.shift)?;
        Pull::of(cx.active()?.item(id)?, p.at, cx.pointer.reach_px() * units_per_px, units_per_px)
    }

    /// What is held goes with the pointer.
    fn carry(&mut self, p: Point, cx: &mut Cx) -> Outcome {
        let slop = cx.pointer.slop_px() * cx.units_per_px;
        let own =
            if matches!(self.grip, Some(Grip::Move { moved: false, .. })) { self.carried(cx) } else { Vec::new() };
        // In a view of all drawings what is not its own goes by the command, which takes it along where it lies.
        let others = !self.picked.away.is_empty() && cx.active().is_some_and(|s| s.head.stands.is_some());
        let of_solid = |id| cx.active().and_then(|s| section::solid_of(s, s.item(id)?)).is_some();
        match &mut self.grip {
            Some(Grip::Move { from, .. }) if p.at.distance(*from) > slop && self.pull.is_some() => {
                (self.drags, self.stack, self.grip) = (Some(*from), None, None);
            }
            Some(Grip::Move { from, .. }) if p.at.distance(*from) > slop && (others || own.iter().any(of_solid)) => {
                (self.drags, self.stack, self.grip) = (Some(*from), None, None);
            }
            Some(Grip::Move { from, to, moved, copy, along, .. }) => {
                *to = if p.mods.shift { *from + held(p.at - *from) } else { p.at };
                if !*moved && p.at.distance(*from) > slop {
                    *moved = true;
                    *along = region::along(cx, &own);
                    if !*copy {
                        along.extend(cx.along(&own, Vec2::ZERO).0);
                        along.retain(|id| !own.contains(id));
                    }
                }
            }
            Some(Grip::Lasso(path)) => path.push(p.at),
            Some(Grip::Window(w)) => w.to = p.at,
            Some(Grip::Line { from, .. }) if p.at.distance(*from) <= slop => {}
            Some(Grip::Line { from, of }) => {
                (self.drags, self.grid) = (Some(*from), Some(of.clone()));
                (self.picked, self.stack, self.grip) = (Things::default(), None, None);
            }
            None => return Outcome::default(),
        }
        self.show(cx)
    }

    /// What was carried stays there, a window or a loop picks, and what never moved was a tap.
    fn let_go(&mut self, p: Point, cx: &mut Cx) -> Outcome {
        let shift = p.mods.shift || self.gathers;
        let was = self.gathers.then(|| self.picked.clone());
        match self.grip.take() {
            Some(Grip::Move { from, moved: true, copy, along, .. }) => {
                let d = if shift { held(p.at - from) } else { p.at - from };
                let moved = self.moves(d, copy, &along, cx);
                self.stack = None;
                return Outcome { edits: moved.edits, said: moved.said, ..self.show(cx) };
            }
            Some(Grip::Move { added, .. }) => {
                if added.is_empty()
                    && !shift
                    && let Some(opened) = self.opens(p.at, cx)
                {
                    return opened;
                }
                // A tap: undo what the press assumed, then pick as a tap does.
                self.picked = std::mem::take(&mut self.picked).less(&added);
                self.tap(p.at, shift, cx);
            }
            Some(Grip::Line { .. }) => self.tap(p.at, shift, cx),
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
        self.before.extend(was.filter(|was| *was != self.picked));
        self.show(cx)
    }
}

impl Tool for Select {
    fn on(&mut self, ev: &Event, cx: &mut Cx) -> Outcome {
        self.prune(cx);
        if self.likens {
            return self.liken(ev, cx);
        }
        if self.number.busy() {
            // A press away keeps what was typed, and nothing else.
            return if matches!(ev, Event::Begin { .. }) { self.finish(cx) } else { Outcome::default() };
        }
        match *ev {
            Event::Begin { p, .. } if self.gathers => {
                self.grip = Some(Grip::Window(Window { from: p.at, to: p.at }));
                self.show(cx)
            }
            Event::Begin { p, .. } => self.press(p, cx),
            Event::Move { p } => self.carry(p, cx),
            Event::End { p, .. } => self.let_go(p, cx),
            Event::Cancel => {
                self.grip = None;
                self.show(cx)
            }
            Event::Settled { .. } | Event::Hover { .. } => Outcome::default(),
        }
    }

    fn finish(&mut self, cx: &mut Cx) -> Outcome {
        if self.number.busy() {
            let kept = self.number.finish(cx);
            return Outcome { edits: kept.edits, ..self.show(cx) };
        }
        self.abort()
    }

    fn abort(&mut self) -> Outcome {
        if self.number.busy() {
            return self.number.abort(); // the dimension stays selected
        }
        if std::mem::take(&mut self.likens) {
            return Outcome::default(); // what is selected stays
        }
        self.picked = Things::default();
        self.grid = None;
        self.before.clear();
        self.grip = None;
        self.stack = None;
        Outcome::clear()
    }

    fn busy(&self) -> bool {
        !self.picked.is_empty() || self.grid.is_some() || self.grip.is_some()
    }

    fn backs(&self) -> bool {
        self.gathers && !self.before.is_empty()
    }

    fn drags(&self) -> Option<Point2> {
        self.drags
    }

    fn pulls(&self) -> Option<&Pull> {
        self.pull.as_ref().filter(|_| self.drags.is_some())
    }

    fn follow(&mut self, cx: &mut Cx) -> Option<Draft> {
        (self.grip.is_none() && !self.number.busy()).then(|| self.draft(cx))
    }

    fn act(&mut self, act: &Act, cx: &mut Cx) -> Outcome {
        if let Act::Turned(from) = act {
            return self.turned(from, cx);
        }
        self.prune(cx);
        match act {
            Act::Text { .. } => self.number.act(act, cx),
            Act::Light(lit) => {
                self.light = Some((self.picked.items.clone(), lit.clone()));
                self.show(cx)
            }
            Act::Like(on) if !self.gathers => {
                self.likens = *on && self.picked.len() > self.picked.solids.len();
                Outcome::default()
            }
            Act::Name(on) => {
                let line = |(grid, key): (GridId, u32)| OfGrid { grid, lines: vec![key] };
                self.name = on.clone().map(line).filter(|_| !self.gathers);
                Outcome::default()
            }
            // Back from the command that moved them.
            Act::Grid(grid, lines) if !self.gathers => {
                self.grid = Some(OfGrid { grid: grid.clone(), lines: lines.clone() });
                self.prune(cx);
                self.show(cx)
            }
            Act::Things(things, more) => {
                let was = self.picked.clone();
                self.picked.takes(things.clone(), *more || self.gathers);
                (self.grid, self.stack) = (None, None);
                self.prune(cx);
                self.before.extend(Some(was).filter(|was| self.gathers && *was != self.picked));
                self.show(cx)
            }
            Act::Parts(solids) => {
                self.picked.add(Things { solids: solids.clone(), ..Things::default() });
                self.prune(cx);
                self.show(cx)
            }
            Act::Away(away) => {
                self.picked.add(Things { away: away.clone(), ..Things::default() });
                self.prune(cx);
                self.show(cx)
            }
            Act::Turned(_)
            | Act::Part(..)
            | Act::Grid(..)
            | Act::Arrow(_)
            | Act::Dress(_)
            | Act::Like(_)
            | Act::Pull(_) => Outcome::default(),
            Act::Delete if self.gathers => Outcome::default(),
            Act::Cycle => self.cycle(cx),
            Act::Delete if let Some(of) = &self.grid => {
                let gone = of.delete(cx.book);
                if !gone.edits.is_empty() {
                    (self.grid, self.stack) = (None, None);
                }
                gone
            }
            Act::Delete => {
                let solids = self.picked.solids.clone();
                let gone = std::mem::replace(&mut self.picked, Things { solids, ..Things::default() });
                self.stack = None;
                let (edits, said) = gone.erased(cx.book, cx.sheet, cx.ids);
                Outcome { said, ..Outcome::commit(edits) }
            }
            Act::Restyle(change) => self.restyle(cx, &|p| change.apply(p)),
            Act::Back => {
                self.picked = self.before.pop().unwrap_or_default();
                self.stack = None;
                self.prune(cx);
                self.show(cx)
            }
            Act::Plane(_)
            | Act::Edge(_)
            | Act::Position(_)
            | Act::Close
            | Act::Reference
            | Act::Measure(_)
            | Act::Steps(_) => Outcome::default(),
        }
    }

    fn status(&self) -> Status {
        let choice = self.stack.as_ref().filter(|s| s.choices.len() > 1).map(|s| [s.pick, s.choices.len()]);
        let mut status =
            Status { selected: self.picked.items.len() + self.picked.away.len(), choice, ..Status::default() };
        if let Some(of) = &self.grid {
            (status.grid, status.grid_lines) = (Some(of.grid.clone()), of.lines.clone());
        }
        status.likens = self.likens;
        status.editing = self.number.status().editing;
        status
    }

    fn talk(&self, at: &Where) -> Talk {
        if self.number.busy() {
            return self.number.talk(at);
        }
        let lines = self.picked.items.len() + self.picked.away.len();
        let talk = match (lines, self.picked.solids.len()) {
            (0, 0) if self.gathers => Talk::new("Pick what to work on, or drag a window round it · Esc cancels"),
            (n, m) if self.gathers => Talk::picked(n + m, n == 0),
            (0, _) if let Some(of) = &self.grid => of.talk(at.book),
            (0, _) => Talk::default(),
            _ if self.likens => Talk::new("Click the thing to copy from · Esc lets it go"),
            (n, 0) => Talk::new(format!("{n} selected · Delete removes · Alt drag copies")),
            (n, m) => Talk::new(format!("{} selected · Delete removes", n + m)),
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
        self.picked.items.clone()
    }

    fn solids(&self) -> Option<Vec<Spot>> {
        Some(self.picked.solids.clone())
    }

    fn away(&self) -> Option<Vec<Away>> {
        Some(self.picked.away.clone())
    }

    fn held(&self, on: &SheetId) -> Option<Away> {
        let here = self.picked.items.first().map(|id| (on.clone(), id.clone()));
        here.or_else(|| self.picked.away.first().cloned()).filter(|_| !self.gathers)
    }

    fn hand(&mut self, items: Vec<ItemId>, cx: &mut Cx) -> Outcome {
        self.picked = Things { items, ..Things::default() };
        (self.grid, self.stack, self.drags, self.likens) = (None, None, None, false);
        self.number = Dimensioner::new();
        self.prune(cx);
        Outcome::draft(self.draft(cx))
    }
}
