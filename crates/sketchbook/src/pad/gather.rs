//! What a command works on, picked once it has started (V219): lines and shapes on the drawing, by a tool of its own
//! ([`Select::for_command`]), or solids in 3D, which the command's own tool holds. Each click takes one more until Enter; what was
//! picked before the command goes in at once, and P brings back the things of the last one.

use super::Pad;
use super::life::Instant;
use crate::instrument::On;
use crate::taps::Pointer;
use crate::tool::catalogue::{Entry, Kind};
use crate::tool::talk::Talk;
use crate::tool::{Act, Select, Shift, Tool, under};
use ludwig_book::Point2;
use ludwig_book::extent;
use ludwig_book::flight;
use ludwig_book::grid::{Grid, shown};
use ludwig_book::group;
use ludwig_book::hit::innermost;
use ludwig_book::json::{Error, Fields, FromJson, Out, ToJson, Value};
use ludwig_book::model::{Anchor, Item, ItemId, PartId};
use ludwig_book::places::PlaceId;
use ludwig_ops::REST;
use ludwig_ops::table::ludwig as l;

/// P, beside the pad's own instants.
pub(super) static PREVIOUS: &[Instant] = &[(&l::PREVIOUS, Some(|p, _| p.previous()))];

/// What a click on the drawing would select, or hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Takes {
    Nothing,
    Things,
    /// A line of the building's grid, by its place among [`shown::ends`] of the drawing.
    Line(usize),
    /// An instrument on the desk, by this part of it: a press holds it.
    Held(On),
}

/// A solid picked in 3D, at one of its places.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Solid {
    pub part: PartId,
    /// None is all of them.
    pub place: Option<u32>,
}

impl ToJson for Solid {
    fn write(&self, out: &mut Out) {
        out.obj().field("part", &self.part.0).field("place", &self.place);
    }
}

impl FromJson for Solid {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Self { part: PartId(f.req("part")?), place: f.opt("place")? })
    }
}

/// How solids are picked in 3D.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct By {
    /// Beside those that are picked; one that is picked is let go.
    pub more: bool,
    /// With a finger, or not; none says nothing of it.
    pub touch: Option<bool>,
}

impl FromJson for By {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Self { more: f.or("more", false)?, touch: f.opt("touch")? })
    }
}

/// What a command worked on.
#[derive(Clone, Debug, Default)]
pub(super) struct Things {
    items: Vec<ItemId>,
    solids: Vec<(PartId, Option<PlaceId>)>,
}

impl Pad {
    /// Whether an entry's command has what it works on picked, when it starts with nothing selected.
    pub(super) fn gathers(entry: &Entry) -> bool {
        entry.cmd.needs.selection && matches!(entry.kind, Kind::Plug(_))
    }

    /// Puts the tool of a command in hand, with the lines that are selected, or in 3D the solid that is picked. With none it asks
    /// for them first; in 3D lines are none, for they are not in sight. Returns the tool it replaces.
    pub(super) fn begin(&mut self, entry: &'static Entry, op: Box<dyn Tool>, handed: Vec<ItemId>) -> Box<dyn Tool> {
        let of_solids = !self.profile().on_drawing() && op.solids().is_some();
        let handed = if Self::gathers(entry) && !of_solids { self.only_free(handed) } else { handed };
        if !Self::gathers(entry) || !of_solids && !handed.is_empty() {
            let under = self.swap(entry, op, handed);
            if !self.profile().on_drawing() {
                self.gives_picked();
            }
            return under;
        }
        let under = self.swap(entry, Box::new(Select::for_command()), Vec::new());
        self.gathering = true;
        if of_solids && !self.picked.is_empty() {
            let mut picked = self.picked.clone();
            picked.retain(|s| self.book.part(&s.part).is_some_and(|p| !p.meta.deleted));
            self.hold_more(picked);
            self.go_on();
        }
        under
    }

    /// Those of these items that a command can work on; what is said of the rest shows as a notice.
    fn only_free(&mut self, mut items: Vec<ItemId>) -> Vec<ItemId> {
        let sheet = self.book.sheet(&self.sheet);
        if let Some(said) = sheet.and_then(|s| group::free(&self.book, s, &mut items)) {
            self.refuse(said);
        }
        items
    }

    /// The solids picked at rest go to the command that starts, where it works on parts; what it changed is picked no more.
    pub(super) fn gives_picked(&mut self) {
        if self.picked.is_empty() {
            return;
        }
        let there = |s: &&Solid| self.book.part(&s.part).is_some_and(|p| !p.meta.deleted);
        let parts = self.picked.iter().filter(there).map(|s| (s.part.clone(), s.place.map(PlaceId))).collect();
        let out = self.tell(&Act::Parts(parts));
        if !out.edits.is_empty() {
            self.picked.clear();
        }
        self.apply(out);
    }

    /// Escape at rest lets the solids go, and what is chosen of the grid; says whether there were any.
    pub(super) fn lets_go(&mut self) -> bool {
        self.idle() && (!std::mem::take(&mut self.picked).is_empty() | self.leaves_grid())
    }

    /// Lets go what is chosen of the grid; whether there was any.
    fn leaves_grid(&mut self) -> bool {
        let some = self.life.current() == REST && self.status.grid.is_some();
        if some {
            let out = self.tool.hand(Vec::new(), &mut cx!(self, self.entry));
            self.apply(out);
        }
        some
    }

    /// Undo while a command asks for its solids lets the one picked last go; whether there was one.
    pub(super) fn lets_last_go(&mut self) -> bool {
        if self.profile().on_drawing() {
            return false;
        }
        self.changed.chrome = true;
        if self.layer_waits() {
            return self.picked.pop().is_some();
        }
        let held = self.tool.solids().filter(|_| self.gathering).unwrap_or_default();
        let Some((part, place)) = held.last().cloned() else { return false };
        let last = self.stair(&Solid { part, place: place.map(|p| p.0) });
        let there = |s: &Solid| held.iter().any(|(part, place)| *part == s.part && place.map(|p| p.0) == s.place);
        let last: Vec<Solid> = last.into_iter().filter(there).collect();
        self.picked.clear();
        if held.len() > last.len() {
            // Once more on a solid that is held lets it go.
            last.into_iter().for_each(|s| self.act(&Act::Part(s.part, s.place.map(PlaceId))));
        } else {
            // With none it asks as it did at first.
            self.swap(self.entry, Box::new(Select::for_command()), Vec::new());
            self.gathering = true;
        }
        true
    }

    /// Whether nothing is in hand for the solids: a tool of the drawing waits for it to be back in sight.
    fn idle(&self) -> bool {
        self.life.current() == REST || !self.works()
    }

    /// Whether the solids are in sight with no command in hand for them.
    pub(super) fn solids_rest(&self) -> bool {
        !self.profile().on_drawing() && self.idle()
    }

    pub(super) fn has_solids(&self) -> bool {
        !self.picked.is_empty()
    }

    /// Whether a window over the solids picks now.
    pub(super) fn windows(&self) -> bool {
        !self.profile().on_drawing() && (self.gathering || self.idle())
    }

    /// The solids that show as picked: those the command in hand works on, or those that wait for one.
    pub(super) fn lit(&self) -> Vec<Solid> {
        if !self.holds_solids() {
            return self.picked.clone();
        }
        let held = self.tool.solids().unwrap_or_default();
        held.into_iter().map(|(part, place)| Solid { part, place: place.map(|p| p.0) }).collect()
    }

    /// A click on a solid, or on none. In hand of a command it goes to that; at rest it is picked in place of the others, or
    /// with `more` beside them, and once more lets it go. A step takes its whole stair, and one more click at rest the step alone.
    pub(super) fn pick_solid(&mut self, solid: Option<Solid>, by: By) {
        self.pointed(by);
        let more = (by.more || self.layer_waits()) && self.idle();
        self.changed.chrome = true;
        let Some(solid) = solid else {
            if !more {
                self.picked.clear();
            }
            return;
        };
        let mut all = self.stair(&solid);
        let known = all.iter().all(|s| self.picked.contains(s));
        if !more {
            if known && self.idle() && all.len() == self.picked.len() {
                all = vec![solid.clone()];
            }
            self.picked.clear();
        }
        self.picked.retain(|s| !all.contains(s));
        if !(more && known) {
            self.picked.extend(all.iter().cloned());
        }
        if all.len() == 1 {
            return self.act(&Act::Part(solid.part, solid.place.map(PlaceId)));
        }
        self.takes_stair(all);
    }

    /// The solids that one click takes with this one: all of its stair.
    fn stair(&self, solid: &Solid) -> Vec<Solid> {
        let Some(place) = solid.place.map(PlaceId) else { return vec![solid.clone()] };
        let whole = flight::whole(&self.book, &solid.part, place);
        whole.into_iter().map(|(part, place)| Solid { part, place: Some(place.0) }).collect()
    }

    /// A stair goes to the command in hand: one that collects solids takes it beside the others or lets it go, any other has it
    /// at once.
    fn takes_stair(&mut self, all: Vec<Solid>) {
        if !self.gathering && !self.holds_solids() {
            let parts = all.into_iter().map(|s| (s.part, s.place.map(PlaceId))).collect();
            return self.act(&Act::Parts(parts));
        }
        let held = if self.holds_solids() { self.lit() } else { Vec::new() };
        if !held.is_empty() && all.iter().all(|s| held.contains(s)) {
            // The one that is left is not let go.
            if held.len() > all.len() {
                all.into_iter().for_each(|s| self.act(&Act::Part(s.part, s.place.map(PlaceId))));
            }
            return;
        }
        self.hold_more(all);
    }

    /// The solids in a window: a command that asks for its solids holds them too, and at rest they are picked.
    pub(super) fn pick_solids(&mut self, solids: Vec<Solid>, by: By) {
        if !self.windows() {
            return;
        }
        self.pointed(by);
        self.changed.chrome = true;
        if self.gathering {
            return self.hold_more(solids);
        }
        if !by.more && !self.layer_waits() {
            self.picked.clear();
        }
        let new: Vec<_> = solids.into_iter().filter(|s| !self.picked.contains(s)).collect();
        self.picked.extend(new);
    }

    /// A press in 3D that is on no line of the grid.
    fn pointed(&mut self, by: By) {
        self.leaves_grid();
        if let Some(touch) = by.touch {
            self.places.picks(if touch { Pointer::Touch } else { Pointer::Mouse });
        }
    }

    /// The command in hand takes these solids too, but for those it holds.
    fn hold_more(&mut self, solids: Vec<Solid>) {
        for Solid { part, place } in solids {
            let place = place.map(PlaceId);
            let held = self.tool.solids().unwrap_or_default();
            if !held.iter().any(|(p, at)| *p == part && (at.is_none() || *at == place)) {
                self.act(&Act::Part(part, place));
            }
        }
    }

    /// What Enter says where the command in hand still waits for its things and so ends with nothing done.
    pub(super) fn none_picked(&self) -> Option<String> {
        self.gathering.then(|| format!("Nothing was picked for {}", self.current().name))
    }

    /// The command in hand goes on with what was picked for it, when it waits for that and something is.
    /// With nothing free among it the command says why and still waits.
    pub(super) fn go_on(&mut self) -> bool {
        if !self.gathering || self.tool.selection().is_empty() {
            return false;
        }
        self.changed.chrome = true;
        if self.tool.aims() {
            self.gathering = false;
            return true;
        }
        let items = self.tool.selection();
        let items = self.only_free(items);
        if items.is_empty() {
            let mut cx = cx!(self, self.entry);
            let out = self.tool.hand(items, &mut cx);
            self.apply(out);
            return true;
        }
        let Some(tool) = self.entry.make() else { return false };
        self.swap(self.entry, tool, items);
        self.recall();
        self.surface();
        true
    }

    /// The first solid picked in 3D for the command that waits, where it takes solids: its own tool holds it, and those after it.
    pub(super) fn takes_solid(&mut self, act: &Act) -> bool {
        if !self.gathering || self.tool.aims() {
            return false;
        }
        let Some(tool) = self.entry.make() else { return false };
        let waits = self.swap(self.entry, tool, Vec::new());
        let out = self.tell(act);
        let takes = !self.tool.selection().is_empty();
        if takes {
            self.gathering = self.tool.aims();
            self.apply(out);
            self.recall();
        } else {
            self.swap(self.entry, waits, Vec::new());
            self.gathering = true;
        }
        takes
    }

    /// A solid was picked in place of the lines a command started with: more are asked for, as with none.
    pub(super) fn asks_more(&mut self) {
        self.gathering |= Self::gathers(self.entry) && self.tool.aims() && !self.tool.busy();
    }

    /// Whether a click on the drawing selects: with nothing in hand, or for the command that waits for its things.
    pub(super) fn picks(&self) -> bool {
        self.gathering || self.life.current() == REST
    }

    /// What such a click at this point of the screen takes there: the page's pointer shows it.
    pub fn takes_at(&mut self, at: Point2) -> Takes {
        let at = self.view.to_sheet(at);
        if let Some(on) = self.holds_at(at) {
            return Takes::Held(on);
        }
        if !self.picks() {
            return Takes::Nothing;
        }
        let gathers = self.gathering;
        let mut cx = self.call_cx(self.entry);
        if !under(&mut cx, at).is_empty() {
            return Takes::Things;
        }
        let Some(sheet) = cx.active().filter(|_| cx.layered && !gathers) else { return Takes::Nothing };
        let line = shown::lines_at(cx.book, sheet, at, cx.reach()).into_iter().next();
        let place = |line| shown::ends(cx.book, sheet).iter().position(|end| *end == line);
        line.and_then(place).map_or(Takes::Nothing, Takes::Line)
    }

    /// The grid as the tool in hand would have it now ([`Tool::grid_now`]).
    pub fn grid_now(&self) -> Option<(&Grid, &Shift)> {
        self.tool.grid_now()
    }

    /// Whether the tool in hand works on solids now, and not on lines.
    pub(super) fn holds_solids(&self) -> bool {
        self.tool.solids().is_some_and(|held| !held.is_empty())
    }

    /// What a command says while its own tool holds the solids that are picked for it.
    pub(super) fn gathers_solids(&self) -> Option<Talk> {
        let held = self.tool.solids().filter(|_| self.gathering && self.tool.aims())?;
        Some(Talk::picked(held.len(), true))
    }

    /// The words of a command that asks for its things name P, once there was a command before.
    pub(super) fn offers_previous(&self, mut talk: Talk) -> Talk {
        if self.gathering && !self.profile().on_drawing() && self.tool.selection().is_empty() && !self.tool.aims() {
            talk.wants = "Pick what to work on, or click beside it for a window · Esc cancels".into();
        }
        if self.gathering && !self.things.items.is_empty() {
            talk.wants = format!("{} · P the last ones", talk.wants).into();
        }
        talk
    }

    /// Keeps what the command in hand works on, as its tool goes down.
    pub(super) fn keep_things(&mut self) {
        if !Self::gathers(self.entry) || self.gathering && !self.tool.aims() {
            return;
        }
        let things = Things { items: self.tool.selection(), solids: self.tool.solids().unwrap_or_default() };
        if !things.items.is_empty() {
            self.things = things;
        }
    }

    /// A place typed in 3D, or with its height, for the command that asks for solids: it takes the one that stands there, as a
    /// click on it does. What that says, where there is one.
    pub(super) fn takes_standing(&mut self, at: Point2, high: Option<f64>) -> Option<String> {
        let flat = self.profile().on_drawing();
        let picks = self.tool.picks_solids();
        if !(self.gathering && !flat || picks && (!flat || high.is_some())) {
            return None;
        }
        let Some(Anchor::View { frame, .. }) = self.book.sheet(&self.sheet).map(|s| &s.head.anchor) else {
            return None;
        };
        let (part, place) = extent::at(&self.book, frame, at, high)?;
        if picks {
            return Some(self.heard(|pad| pad.act(&Act::Part(part, Some(place)))));
        }
        let held = self.tool.solids().map_or(0, |held| held.len());
        self.hold_more(vec![Solid { part, place: Some(place.0) }]);
        self.changed.chrome = true;
        self.tool.solids().is_some_and(|now| now.len() > held).then(String::new)
    }

    /// A place typed where no line is, for the command that asks for its things: it takes the innermost closed path round it,
    /// and with that the solid that is made of it. Whether there was one.
    pub(super) fn takes_round(&mut self, at: Point2) -> bool {
        let Some(sheet) = self.book.sheet(&self.sheet).filter(|_| self.gathering) else { return false };
        let mut all = self.tool.selection();
        let free = |i: &&Item| !self.book.passes(i) && all.iter().all(|id| id.0 != i.meta.id);
        let Some(item) = innermost(sheet.live().filter(free), at) else { return false };
        all.extend(group::whole(sheet, &[ItemId(item.meta.id.clone())]));
        let out = self.tool.hand(all, &mut cx!(self, self.entry));
        self.apply(out);
        self.changed.chrome = true;
        true
    }

    /// P: the things of the last command that are still there, beside those that are picked already.
    fn previous(&mut self) {
        if !self.gathering {
            return self.refuse("P is for a command that asks what it works on".into());
        }
        let Things { items, solids } = self.things.clone();
        let held = self.tool.solids().unwrap_or_default();
        let before = self.tool.selection().len().max(held.len());
        if !solids.is_empty() {
            for (part, place) in solids.into_iter().filter(|s| !held.contains(s)) {
                self.act(&Act::Part(part, place));
            }
        } else if !self.tool.aims() && self.profile().on_drawing() {
            let mut all = self.tool.selection();
            all.extend(items.into_iter().filter(|id| !all.contains(id)).collect::<Vec<_>>());
            let mut cx = cx!(self, self.entry);
            let out = self.tool.hand(all, &mut cx);
            self.apply(out);
        }
        if before == 0 && self.tool.selection().is_empty() {
            self.refuse("nothing was picked before".into());
        }
        self.changed.chrome = true;
    }
}
