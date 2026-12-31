//! What a click or a window in a 3D view picks (2.22): the lines that show there and the solids behind them, one after the other, as
//! a click on a drawing goes down through what lies there. The page says where the pointer is and which solid it meets; which line
//! lies there is found here, among the pieces that 3D paints ([`figures::drawn`]).

use super::Pad;
use super::gather::{By, Solid, solid_things};
use super::sight::Sighted;
use crate::taps::Pointer;
use crate::tool::{Draft, GUIDE, InSpace, Seeks, Things};
use crate::{Point3, Vec3};
use ludwig_book::cache::Derived;
use ludwig_book::figures::{self, Drawn, Eye, Met, Pyramid};
use ludwig_book::group;
use ludwig_book::hit::Window;
use ludwig_book::json::{Error, Fields, FromJson, Value};
use ludwig_book::model::{Anchor, ItemId, SheetId};
use ludwig_book::paint::{Geom, Part};
use ludwig_book::section;
use ludwig_math::sorted::sort_by;
use ludwig_math::tol::RESOLUTION;
use ludwig_ops::REST;

/// A point of a 3D view, as the page tells it with the solid that lies there.
#[derive(Clone, Debug, PartialEq)]
pub struct Seen {
    pub(super) eye: Eye,
    /// The face that is met there: a point of it, and the way out of the solid.
    pub(super) face: Option<(Point3, Vec3)>,
    /// The view shows all that is drawn, and not only the lines that make no solid.
    pub(super) all: bool,
    /// The solids behind the one that lies there, where the view paints no faces: the next clicks take them.
    pub(super) behind: Vec<Solid>,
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
        Ok(Self { eye: Eye::read(v)?, face, all: f.or("all", false)?, behind: f.or("behind", Vec::new())? })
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

/// The lines that 3D shows, at this revision of the book, and what lay under the last click there.
#[derive(Debug, Default)]
pub(super) struct Lines {
    of: Option<(u64, bool)>,
    drawn: Vec<Drawn>,
    pub(super) under: Option<Stack>,
}

impl Pad {
    fn lines(&mut self, all: bool) -> &[Drawn] {
        let of = Some((self.revision, all));
        if self.lines.of != of {
            self.lines = Lines { of, drawn: figures::drawn(&self.book, all), under: self.lines.under.take() };
        }
        &self.lines.drawn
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
        self.life.current() != REST && !self.gathering && self.seeks == Seeks::Line
    }

    /// Whether a click there would pick a line.
    pub fn meets(&mut self, seen: &Seen) -> bool {
        (self.windows() || self.wants_line() && !self.aims()) && !self.lines_at(seen, self.places.hand()).is_empty()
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
        let met = if self.windows() { self.lines_at(seen, hand) } else { Vec::new() };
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
        // The solids that one click takes together are one.
        let mut taken: Vec<Solid> = Vec::new();
        for one in solid.into_iter().chain(seen.behind.iter().cloned()) {
            if !taken.contains(&one) {
                taken.extend(self.stair(&one));
                all.push(Under::Solid(one));
            }
        }
        let reach = hand.reach_px() * seen.eye.mm_per_px;
        let again = self.lines.under.as_ref().filter(|was| {
            was.all.len() == all.len()
                && was.all.iter().all(|one| all.contains(one))
                && (was.eye.through - seen.eye.through).length() <= reach
        });
        // The same things, whichever is nearer now: down through them as they were.
        let (all, now) = again.map_or((all, 0), |was| (was.all.clone(), (was.now + 1) % was.all.len().max(1)));
        self.lines.under = None;
        match all.get(now).cloned() {
            Some(Under::Things(sheet, items)) => self.pick_things(&sheet, items, by),
            Some(Under::Solid(solid)) => self.pick_solid(Some(solid), by),
            None => self.pick_solid(None, by),
        }
        // A solid alone has a next of its own: the step of its stair.
        self.lines.under = (all.len() > 1).then_some(Stack { eye: seen.eye, all, now });
    }

    /// Tab: the next of what lay under the last click in 3D, in place of the one that was picked; whether there is one.
    pub(super) fn next_there(&mut self) -> bool {
        let Some(mut stack) = self.lines.under.take().filter(|_| self.windows()) else { return false };
        let next = (stack.now + 1) % stack.all.len();
        if self.adds(By::default()) {
            // It was put beside the others: it goes, and they stay.
            self.pick_under(stack.all[stack.now].clone());
        }
        stack.now = next;
        self.pick_under(stack.all[next].clone());
        self.lines.under = Some(stack);
        true
    }

    fn pick_under(&mut self, one: Under) {
        match one {
            Under::Things(sheet, items) => self.pick_things(&sheet, items, By::default()),
            Under::Solid(solid) => self.pick_solid(Some(solid), By::default()),
        }
    }

    /// The things picked in 3D on this sheet, which comes in hand with them. With `more`, or for a command that asks for its things,
    /// beside what is picked, and once more lets them go.
    fn pick_things(&mut self, sheet: &SheetId, items: Vec<ItemId>, by: By) {
        self.pointed(by);
        self.changed.chrome = true;
        let more = self.adds(by);
        if self.comes_in_hand(sheet, more) {
            self.takes_things(Things { items, solids: Vec::new() }, more);
        }
    }

    /// Has the sheet in hand, for lines that are picked on it; beside lines of another one it says why not.
    fn comes_in_hand(&mut self, sheet: &SheetId, more: bool) -> bool {
        if *sheet == self.sheet {
            return true;
        }
        if more && !self.tool.selection().is_empty() {
            let name = self.book.sheet(&self.sheet).map(|s| s.head.name.clone()).unwrap_or_default();
            self.refuse(format!("That line lies on another drawing: what is picked is on {name}"));
            return false;
        }
        self.turn_to(sheet.clone());
        true
    }

    /// What a window over a 3D view takes: the solids that the page found in it, and the lines. Of lines on several drawings those of
    /// the one in hand are taken, or else of the one that has most.
    pub(super) fn pick_window(&mut self, solids: Vec<Solid>, by: By, framed: &Framed) {
        self.lines.under = None;
        if !self.windows() {
            return;
        }
        self.pointed(by);
        self.changed.chrome = true;
        let mut sheets: Vec<(SheetId, Vec<ItemId>)> = Vec::new();
        if let Some(window) = Pyramid::new(&framed.corners, framed.window.take()) {
            for line in figures::within(self.lines(framed.all), &window) {
                match sheets.iter_mut().find(|(on, _)| *on == line.sheet) {
                    Some((_, items)) => items.push(line.item.clone()),
                    None => sheets.push((line.sheet.clone(), vec![line.item.clone()])),
                }
            }
        }
        let (more, left) = (self.adds(by), sheets.len().saturating_sub(1));
        let mut things = solid_things(solids);
        let most = sheets.into_iter().max_by_key(|(on, items)| (*on == self.sheet, items.len()));
        if let Some((sheet, items)) = most
            && self.comes_in_hand(&sheet, more)
        {
            things.items = self.book.sheet(&sheet).map(|on| group::whole(on, &items)).unwrap_or_default();
        }
        self.adds_things(things, more);
        if left > 0 {
            self.refuse("Lines on other drawings lie there too: they are not picked".into());
        }
    }

    /// What a tool shows in the model: what it says itself, and where that is no line, its draft, as high as what is drawn lies.
    pub(super) fn drafted(&self, parts: &[Part], said: Option<Box<InSpace>>) -> Option<Box<InSpace>> {
        let bare = |s: &InSpace| s.edges.is_empty() && s.was.is_empty() && s.went.is_empty();
        if parts.is_empty() || self.picks() || !self.in_space || said.as_ref().is_some_and(|s| !bare(s)) {
            return said;
        }
        let high = if self.tool.busy() { self.places.level() } else { self.places.high().unwrap_or_default() };
        let Some(plane) = self.figure().and_then(|zero| section::level(&zero, high)) else { return said };
        Some(Box::new(InSpace { edges: figures::shown(&plane, parts), ..said.map(|s| *s).unwrap_or_default() }))
    }

    /// The other way round: what a tool shows in the model, as the section, elevation or floor plan in hand sees it (V412): the lines
    /// of the solids that go as they are, moved, and the edges of those that turn or change.
    pub(super) fn seen_flat(&self, draft: &mut Draft, space: Option<&InSpace>) {
        let Some(space) = space.filter(|_| !self.in_space) else { return };
        let Some(sheet) = self.book.sheet(&self.sheet).filter(|s| section::follows(s)) else { return };
        let Anchor::View { frame, .. } = &sheet.head.anchor else { return };
        let on = |p: Vec3| Some(frame.from_world(Point3::default() + p)? - frame.from_world(Point3::default())?);
        if !space.went.is_empty() {
            let mut lines: Vec<_> = sheet.live().filter_map(|i| Some((section::solid_of(sheet, i)?, i))).collect();
            sort_by(&mut lines, |a, b| a.0.cmp(&b.0));
            for (part, place, [x, y, z]) in &space.went {
                let Some(by) = on(Vec3::new(*x, *y, *z)) else { continue };
                let key = (part.clone(), *place);
                let first = lines.partition_point(|(of, _)| *of < key);
                for (_, item) in lines[first..].iter().take_while(|(of, _)| *of == key) {
                    let shown = Derived::on(&self.book, self.book.print_on(&self.sheet), item);
                    draft.parts.extend(shown.parts.iter().map(|part| part.moved(by)));
                    if !space.copies {
                        draft.hidden.push(ItemId(item.meta.id.clone()));
                    }
                }
            }
        }
        let flat = |edge: &[Point3; 2]| {
            let [a, b] = edge.map(|p| frame.from_world(p));
            Some([a?, b?]).filter(|[a, b]| (*b - *a).length() > RESOLUTION)
        };
        let segs: Vec<_> = space.edges.iter().filter_map(flat).collect();
        if !segs.is_empty() {
            let width = 1.0 / self.view.px_per_unit;
            draft.parts.push(Part { geom: Geom::Lines { segs, width }, colour: GUIDE });
        }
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
}
