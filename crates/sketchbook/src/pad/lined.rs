//! What a click or a window in a 3D view picks (2.22): the lines that show there and the solids behind them, one after the other, as
//! a click on a drawing goes down through what lies there. The page says where the pointer is and which solid it meets; which line
//! lies there is found here, among the pieces that 3D paints ([`figures::drawn`]).

use super::Pad;
use super::gather::{By, Solid};
use super::sight::Sighted;
use crate::taps::Pointer;
use crate::tool::{Act, InSpace, Seeks};
use crate::{Point3, Vec3};
use ludwig_book::figures::{self, Drawn, Eye, Met, Pyramid};
use ludwig_book::group;
use ludwig_book::hit::Window;
use ludwig_book::json::{Error, Fields, FromJson, Value};
use ludwig_book::model::{Anchor, ItemId, SheetId};
use ludwig_book::paint::Part;
use ludwig_ops::REST;

/// A point of a 3D view, as the page tells it with the solid that lies there.
#[derive(Clone, Debug, PartialEq)]
pub struct Seen {
    pub(super) eye: Eye,
    /// The face that is met there: a point of it, and the way out of the solid.
    pub(super) face: Option<(Point3, Vec3)>,
    /// The view shows all that is drawn, and not only the lines that make no solid.
    pub(super) all: bool,
}

impl Seen {
    /// Whether a place there is before the face that is met, or on it: by half a px, or by what the rounding of the mesh leaves.
    pub(super) fn shows(&self, at: Point3) -> bool {
        self.face.is_none_or(|(on, out)| (at - on).dot(out) >= -(0.5 * self.eye.mm_per_px).max(0.01))
    }
}

impl FromJson for Seen {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let out: Option<Point3> = f.opt("out")?;
        let face = f.opt("at")?.zip(out.map(Point3::to_vec));
        Ok(Self { eye: Eye::read(v)?, face, all: f.or("all", false)? })
    }
}

/// A window drawn over a 3D view.
#[derive(Clone, Debug, PartialEq)]
pub struct Framed {
    window: Window,
    /// The lines of sight at its corners, going round.
    corners: [Eye; 4],
    all: bool,
}

impl FromJson for Framed {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let corners: Vec<Eye> = f.req("corners")?;
        let corners = corners.try_into().map_err(|_| Error::new("a window has four corners"))?;
        Ok(Self { window: Window { from: f.req("from")?, to: f.req("to")? }, corners, all: f.or("all", false)? })
    }
}

/// One of the things under a point of a 3D view.
#[derive(Clone, Debug, PartialEq)]
enum Under {
    Things(SheetId, Vec<ItemId>),
    Solid(Solid),
}

/// What lay under the last click, and which of it was picked.
#[derive(Clone, Debug)]
pub(super) struct Stack {
    eye: Eye,
    all: Vec<Under>,
    now: usize,
}

/// The lines that 3D shows, at this revision of the book.
#[derive(Debug, Default)]
pub(super) struct Lines {
    of: Option<(u64, bool)>,
    drawn: Vec<Drawn>,
}

impl Pad {
    fn lines(&mut self, all: bool) -> &[Drawn] {
        let of = Some((self.revision, all));
        if self.lines.of != of {
            self.lines = Lines { of, drawn: figures::drawn(&self.book, all) };
        }
        &self.lines.drawn
    }

    /// Whether a line is an answer to a click in 3D now: with nothing in hand, or for a command that asks for its things and holds
    /// no solids yet.
    fn takes_lines(&self) -> bool {
        self.windows() && !self.holds_solids() && !self.layer_waits()
    }

    /// The lines at a point of the view, but for those behind the face that is met there.
    pub(super) fn lines_at(&mut self, seen: &Seen, hand: Pointer) -> Vec<Met> {
        self.lines(seen.all);
        let mut met = figures::under(&self.book, &self.lines.drawn, &seen.eye, hand.reach_px());
        met.retain(|m| seen.shows(m.at));
        met
    }

    /// Whether the tool in hand, which picks solids, takes a line as well: one that shows comes before the solid behind it.
    fn wants_line(&self) -> bool {
        self.life.current() != REST && !self.gathering && self.works() && self.seeks == Seeks::Line
    }

    /// Whether a click there would pick a line.
    pub fn meets(&mut self, seen: &Seen) -> bool {
        (self.takes_lines() || self.wants_line() && !self.aims())
            && !self.lines_at(seen, self.places.hand()).is_empty()
    }

    /// A click in a 3D view, where this solid lies or none: it picks the line that shows there before the face behind it. Once more
    /// at the same place picks the next.
    pub(super) fn pick_there(&mut self, solid: Option<Solid>, by: By, seen: &Seen) {
        let hand = if by.touch == Some(true) { Pointer::Touch } else { Pointer::Mouse };
        if !self.windows() && self.life.current() != REST && !self.aims() {
            // A tool that picks solids: beside them the click is for its step, as on the drawing.
            if solid.is_none() || self.wants_line() && !self.lines_at(seen, hand).is_empty() {
                return self.points_at(&Sighted::of(seen, hand));
            }
            return self.pick_solid(solid, by);
        }
        let met = if self.takes_lines() { self.lines_at(seen, hand) } else { Vec::new() };
        let mut all = Vec::new();
        for Met { sheet, item, .. } in met {
            let Some(on) = self.book.sheet(&sheet) else { continue };
            let whole = Under::Things(sheet.clone(), group::whole(on, std::slice::from_ref(&item)));
            let alone = Under::Things(sheet, vec![item]);
            [whole, alone].into_iter().for_each(|one| {
                if !all.contains(&one) {
                    all.push(one);
                }
            });
        }
        all.extend(solid.clone().map(Under::Solid));
        let reach = hand.reach_px() * seen.eye.mm_per_px;
        let again = self.under.as_ref().filter(|was| {
            was.all.len() == all.len()
                && was.all.iter().all(|one| all.contains(one))
                && (was.eye.through - seen.eye.through).length() <= reach
        });
        // The same things, whichever is nearer now: down through them as they were.
        let (all, now) = again.map_or((all, 0), |was| (was.all.clone(), (was.now + 1) % was.all.len().max(1)));
        self.under = None;
        match all.get(now).cloned() {
            Some(Under::Things(sheet, items)) => self.pick_things(&sheet, items, by),
            _ => self.pick_solid(solid, by),
        }
        // A solid alone has a next of its own: the step of its stair.
        self.under = (all.len() > 1).then(|| Stack { eye: seen.eye, all, now });
    }

    /// Tab: the next of what lay under the last click in 3D, in place of the one that was picked; whether there is one.
    pub(super) fn next_there(&mut self) -> bool {
        let Some(mut stack) = self.under.take().filter(|_| self.in_space && self.takes_lines()) else { return false };
        if self.gathering && let Under::Things(_, items) = &stack.all[stack.now] {
            // It was put beside the others: it goes, and they stay.
            let out = self.tell(&Act::Things(items.clone(), true));
            self.apply(out);
        }
        stack.now = (stack.now + 1) % stack.all.len();
        match stack.all[stack.now].clone() {
            Under::Things(sheet, items) => self.pick_things(&sheet, items, By::default()),
            Under::Solid(solid) => self.pick_solid(Some(solid), By::default()),
        }
        self.under = Some(stack);
        true
    }

    /// The things picked in 3D on this sheet, which comes in hand with them. With `more`, or for a command that asks for its things,
    /// beside those that are picked, and once more lets them go.
    fn pick_things(&mut self, sheet: &SheetId, items: Vec<ItemId>, by: By) {
        self.pointed(by);
        self.changed.chrome = true;
        let more = by.more || self.gathering;
        if *sheet != self.sheet {
            if more && !self.tool.selection().is_empty() {
                let name = self.book.sheet(&self.sheet).map(|s| s.head.name.clone()).unwrap_or_default();
                return self.refuse(format!("That line lies on another drawing: what is picked is on {name}"));
            }
            self.turn_to(sheet.clone());
        }
        if !more {
            self.picked.clear();
        }
        let out = self.tell(&Act::Things(items, more));
        self.apply(out);
    }

    /// What a window over a 3D view takes: the solids that the page found in it, and the lines. Of lines on several drawings those of
    /// the one in hand are taken, or else of the one that has most.
    pub(super) fn pick_window(&mut self, solids: Vec<Solid>, by: By, framed: &Framed) {
        self.under = None;
        let some = !solids.is_empty();
        self.pick_solids(solids, by);
        if !self.takes_lines() || self.gathering && some {
            return;
        }
        let mut sheets: Vec<(SheetId, Vec<ItemId>)> = Vec::new();
        if let Some(window) = Pyramid::new(&framed.corners, framed.window.take()) {
            for line in figures::within(self.lines(framed.all), &window) {
                match sheets.iter_mut().find(|(on, _)| *on == line.sheet) {
                    Some((_, items)) => items.push(line.item.clone()),
                    None => sheets.push((line.sheet.clone(), vec![line.item.clone()])),
                }
            }
        }
        let (more, left) = (by.more || self.gathering, sheets.len().saturating_sub(1));
        let most = sheets.into_iter().max_by_key(|(on, items)| (*on == self.sheet, items.len()));
        let Some((sheet, mut items)) = most else {
            if !more && !self.tool.selection().is_empty() {
                self.lets_things_go();
            }
            return;
        };
        if let Some(on) = self.book.sheet(&sheet) {
            items = group::whole(on, &items);
        }
        if more && sheet == self.sheet {
            // A window adds; it takes nothing away.
            let held = self.tool.selection();
            items.retain(|id| !held.contains(id));
        }
        let picked = std::mem::take(&mut self.picked);
        self.pick_things(&sheet, items, by);
        self.picked = picked;
        if left > 0 {
            self.refuse("Lines on other drawings lie there too: they are not picked".into());
        }
    }

    /// The things that are selected are so no more.
    pub(super) fn lets_things_go(&mut self) {
        let out = self.tool.hand(Vec::new(), &mut cx!(self, self.entry));
        self.apply(out);
    }

    /// What a tool shows in the model: what it says itself, and where that is no line, its draft on the drawing as it lies there.
    pub(super) fn drafted(&self, parts: &[Part], said: Option<Box<InSpace>>) -> Option<Box<InSpace>> {
        let bare = |s: &InSpace| s.edges.is_empty() && s.was.is_empty() && s.went.is_empty();
        if parts.is_empty() || self.picks() || !self.in_space || said.as_ref().is_some_and(|s| !bare(s)) {
            return said;
        }
        let Some(Anchor::View { frame, .. }) = self.book.sheet(&self.sheet).map(|s| &s.head.anchor) else {
            return said;
        };
        Some(Box::new(InSpace { edges: figures::shown(frame, parts), ..said.map(|s| *s).unwrap_or_default() }))
    }

    /// What shows in the model of what is in hand: what the tool says, or else what is selected.
    pub fn space(&self) -> Option<InSpace> {
        if let Some(space) = &self.space {
            return Some((**space).clone());
        }
        let ids = self.tool.selection();
        let sheet = self.book.sheet(&self.sheet).filter(|_| !ids.is_empty())?;
        let items = sheet.live().filter(|i| ids.iter().any(|id| id.0 == i.meta.id));
        let edges: Vec<_> = items.flat_map(|item| figures::edges(&self.book, sheet, item)).collect();
        (!edges.is_empty()).then(|| InSpace { edges, ..InSpace::default() })
    }

    /// Whether lines are what is picked in 3D, and no solid is.
    pub(super) fn has_things_alone(&self) -> bool {
        self.picked.is_empty() && !self.tool.selection().is_empty()
    }
}
