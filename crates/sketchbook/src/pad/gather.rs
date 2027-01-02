//! What a command works on: one set of lines and solids ([`Things`]), whichever view they were picked in (V219, V412). The select
//! tool holds it, at rest and for a command that asks for its things ([`Select::for_command`]). Each click takes one more until
//! Enter; what was picked before the command goes in at once, and P brings back the things of the last one.

use super::Pad;
use super::life::Instant;
use super::line::Told;
use crate::instrument::On;
use crate::taps::Pointer;
pub(super) use crate::tool::Things;
use crate::tool::catalogue::{Entry, Kind};
use crate::tool::talk::Talk;
use crate::tool::{Act, Outcome, Select, Shift, Spot, Tool, under};
use ludwig_book::Point2;
use ludwig_book::extent;
use ludwig_book::flight;
use ludwig_book::grid::{Grid, shown};
use ludwig_book::group;
use ludwig_book::hit::innermost;
use ludwig_book::json::{Error, Fields, FromJson, Out, ToJson, Value};
use ludwig_book::model::{Anchor, Item, ItemId, PartId, SheetId};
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

impl From<Solid> for Spot {
    fn from(Solid { part, place }: Solid) -> Self {
        (part, place.map(PlaceId))
    }
}

impl From<Spot> for Solid {
    fn from((part, place): Spot) -> Self {
        Self { part, place: place.map(|p| p.0) }
    }
}

/// These solids and no line.
pub(super) fn solid_things(solids: impl IntoIterator<Item = Solid>) -> Things {
    Things { solids: solids.into_iter().map(Spot::from).collect(), ..Things::default() }
}

/// What a command that works on the lines of one drawing says of so many solids that it cannot.
pub(super) fn left_out(solids: usize) -> Option<String> {
    let what = if solids == 1 { "One solid is".to_owned() } else { format!("{solids} solids are") };
    (solids > 0).then(|| format!("{what} left out: this works on lines of the drawing in hand"))
}

impl Pad {
    /// Whether what is picked lies where the entry's command can work on it (2.25). One that knows no more than one drawing gets that in
    /// hand, from 3D, where all lies on one; of things that lie on several it says so, and they stay picked.
    pub(super) fn lies_on_one(&mut self, entry: &'static Entry) -> bool {
        let tool = entry.make();
        if self.erases(entry.id) || tool.as_ref().is_some_and(|t| t.away().is_some()) {
            return true;
        }
        let (things, solids) = (self.leaves(), tool.as_ref().is_some_and(|t| t.solids().is_some()));
        let on = things.drawings(&self.book, &self.sheet, !solids);
        if on.iter().all(|one| *one == self.sheet) || !self.begins_with(entry, tool, things.items) {
            return true;
        }
        if let [one] = &on[..] {
            if self.in_space && self.picks() {
                self.turn_to(one.clone());
            }
            return true;
        }
        self.refuse(format!("They lie on {} drawings: {} works on one", on.len(), entry.name));
        false
    }

    /// Whether the entry's command works on these. One that draws something new says nothing of them, and one that has no use for them says so
    /// itself (V219).
    fn begins_with(&mut self, entry: &'static Entry, tool: Option<Box<dyn Tool>>, items: Vec<ItemId>) -> bool {
        entry.cmd.needs.selection
            || tool.is_some_and(|mut tool| {
                let out = tool.hand(items, &mut cx!(self, entry));
                out.refusal.is_none() && out != Outcome::default()
            })
    }

    /// Whether an entry's command has what it works on picked, when it starts with nothing selected.
    pub(super) fn gathers(entry: &Entry) -> bool {
        entry.cmd.needs.selection && matches!(entry.kind, Kind::Plug(_))
    }

    /// Puts the tool of a command in hand, with what is picked. With nothing it can work on it asks for that first. Returns the tool
    /// it replaces.
    pub(super) fn begin(&mut self, entry: &'static Entry, op: Box<dyn Tool>, mut handed: Things) -> Box<dyn Tool> {
        if Self::gathers(entry) {
            handed = self.usable(&*op, handed);
        }
        if !Self::gathers(entry) || !handed.is_empty() {
            return self.swap(entry, op, handed);
        }
        let under = self.swap(entry, Box::new(Select::for_command()), Things::default());
        self.gathering = true;
        under
    }

    /// Those of these things that a command can work on; what is said of the rest shows as a notice. For one that knows no solids a
    /// solid is its outline, where that lies on the drawing in hand.
    fn usable(&mut self, op: &dyn Tool, mut things: Things) -> Things {
        if op.solids().is_some() {
            things = things.of_model(&self.book, &self.sheet);
        } else if !things.solids.is_empty() {
            let left = things.not_whole(&self.book, &self.sheet);
            let outlines = things.outlines(&self.book, &self.sheet);
            things.solids.clear();
            things.add(Things { items: outlines, ..Things::default() });
            if let Some(said) = left_out(left) {
                self.report(said);
            }
        }
        if op.away().is_none() && !things.away.is_empty() {
            let left = std::mem::take(&mut things.away).len();
            let what = if left == 1 { "One line is".to_owned() } else { format!("{left} lines are") };
            self.report(format!("{what} left out: this works on lines of the drawing in hand"));
        }
        if let Some(said) = things.free(&self.book, &self.sheet) {
            self.notes(said, things.is_empty());
        }
        things
    }

    /// The tool in hand has these now, and nothing else.
    pub(super) fn hold(&mut self, Things { items, away, solids }: Things) {
        let mut out = self.tool.hand(items, &mut cx!(self, self.entry));
        if !(away.is_empty() && solids.is_empty()) {
            // What it cannot use of the lines is no matter where the rest is what it is for.
            out.refusal = None;
        }
        self.apply(out);
        if !away.is_empty() {
            let out = self.tell(&Act::Away(away));
            self.apply(out);
        }
        if solids.is_empty() {
            return;
        }
        self.lit = solids.iter().cloned().map(Solid::from).collect();
        let out = self.tell(&Act::Parts(solids));
        if !out.edits.is_empty() {
            self.lit.clear();
        }
        self.apply(out);
    }

    /// What is picked, or what the command in hand works on.
    pub(super) fn held_things(&self) -> Things {
        let solids = self.lit().into_iter().map(Spot::from).collect();
        Things { items: self.tool.selection(), away: self.tool.away().unwrap_or_default(), solids }
    }

    /// The same, with the solid in place of each line that shows it.
    pub(super) fn modelled(&self) -> Things {
        self.held_things().of_model(&self.book, &self.sheet)
    }

    /// What stays picked as the tool in hand goes down: a command that is done lets its solids go, and the lines with them.
    pub(super) fn leaves(&self) -> Things {
        // The line of a point that is pulled goes along with the point.
        let pulls = self.tool.pulls().is_some_and(|pull| pull.takes.is_some());
        if pulls || self.spent && self.entry.cmd != REST && !self.lit().is_empty() {
            Things::default()
        } else {
            self.held_things()
        }
    }

    /// Whether there is nothing that a command could work on.
    pub(super) fn holds_none(&self) -> bool {
        self.tool.selection().is_empty() && self.tool.away().is_none_or(|a| a.is_empty()) && !self.holds_solids()
    }

    /// The lines that are picked and the outlines there of the solids that are, with the drawing they lie on ([`Self::laid_on`]).
    pub(super) fn drawn_things(&self) -> (SheetId, Vec<ItemId>) {
        let (on, items) = self.laid_on();
        let mut all = Things { items, ..Things::default() };
        all.add(Things { items: self.held_things().outlines(&self.book, &on), ..Things::default() });
        (on, all.items)
    }

    /// What of the sheet in hand shows the lines that are picked: they themselves, or what stands there for those of other drawings.
    pub(super) fn shown_things(&self) -> Vec<ItemId> {
        let (mut all, picked) = (self.laid(), self.held_things());
        if let Some(sheet) = self.book.sheet(&self.sheet).filter(|_| !picked.away.is_empty()) {
            let stands = sheet.live().filter(|item| picked.stands(sheet, item));
            all.extend(stands.map(|item| ItemId(item.meta.id.clone())));
        }
        all
    }

    /// Lets go what is chosen of the grid; whether there was any.
    pub(super) fn leaves_grid(&mut self) -> bool {
        let some = self.life.current() == REST && self.status.grid.is_some();
        if some {
            let out = self.tool.hand(Vec::new(), &mut cx!(self, self.entry));
            self.apply(out);
        }
        some
    }

    /// Whether nothing is in hand.
    pub(super) fn idle(&self) -> bool {
        self.life.current() == REST
    }

    /// Whether a window over the solids picks now.
    pub(super) fn windows(&self) -> bool {
        self.in_space && self.picks()
    }

    /// The solids that show as picked: those the tool in hand says it works on, or else those it was given last.
    pub(super) fn lit(&self) -> Vec<Solid> {
        match self.tool.solids() {
            Some(held) => held.into_iter().map(Solid::from).collect(),
            None if !self.tool.picks_solids() => Vec::new(),
            None => {
                let there = |s: &&Solid| self.book.part(&s.part).is_some_and(|p| !p.meta.deleted);
                self.lit.iter().filter(there).cloned().collect()
            }
        }
    }

    /// Whether a click puts what it takes beside what is picked.
    pub(super) fn adds(&self, by: By) -> bool {
        by.more || self.gathering || self.layer_waits()
    }

    /// A click on a solid, or on none. In hand of a command it goes to that; at rest it is picked in place of the others, or
    /// with `more` beside them, and once more lets it go. A step takes its whole stair, and one more click at rest the step alone.
    pub(super) fn pick_solid(&mut self, solid: Option<Solid>, by: By) {
        self.pointed(by);
        self.changed.chrome = true;
        let all = solid.as_ref().map(|s| self.stair(s)).unwrap_or_default();
        if self.picks() {
            let (mut all, more, now) = (self.with_group(all), self.adds(by), self.held_things());
            if !more && now.len() == all.len() && all.clone().less(&now).is_empty() {
                all = solid_things(solid);
            }
            if !(all.is_empty() && more) {
                self.takes_things(all, more);
            }
            return;
        }
        self.lit.clone_from(&all);
        match &all[..] {
            [] => {}
            [one] => self.act(&Act::Part(one.part.clone(), one.place.map(PlaceId))),
            _ => self.act(&Act::Parts(solid_things(all).solids)),
        }
    }

    /// The select tool has these in place of what is picked, or with `more` beside it; with that, once more lets them go.
    pub(super) fn takes_things(&mut self, things: Things, more: bool) {
        let out = self.tell(&Act::Things(things, more));
        self.apply(out);
    }

    /// The solids that one click takes with this one: all of its stair.
    pub(super) fn stair(&self, solid: &Solid) -> Vec<Solid> {
        let Some(place) = solid.place.map(PlaceId) else { return vec![solid.clone()] };
        let whole = flight::whole(&self.book, &solid.part, place);
        whole.into_iter().map(|(part, place)| Solid { part, place: Some(place.0) }).collect()
    }

    /// These solids, and all that is in a group with the outline of one: a group is picked whole (R4), in 3D too.
    pub(super) fn with_group(&self, solids: Vec<Solid>) -> Things {
        let mut all = solid_things(solids);
        let mut tied: Vec<(SheetId, ItemId)> = Vec::new();
        for (part, _) in &all.solids {
            let Some(def) = self.book.part(part).map(|p| &p.def) else { continue };
            let Some(on) = self.book.sheet(&def.of) else { continue };
            let whole = group::whole(on, std::slice::from_ref(&def.outline));
            if whole.len() > 1 && !tied.iter().any(|(sheet, id)| *sheet == def.of && *id == def.outline) {
                tied.extend(whole.into_iter().map(|id| (def.of.clone(), id)));
            }
        }
        for (sheet, id) in tied {
            let made = self.book.parts.iter().filter(|p| !p.meta.deleted && p.def.of == sheet && p.def.outline == id);
            let solids: Vec<Spot> = made.flat_map(|p| p.def.places.iter().map(|at| (p.id(), Some(at.id)))).collect();
            let none = solids.is_empty();
            all.add(if none { self.lines_on(&sheet, vec![id]) } else { Things { solids, ..Things::default() } });
        }
        all
    }

    /// The solids in a window: a command that asks for its things holds them too, and at rest they are picked.
    pub(super) fn pick_solids(&mut self, solids: Vec<Solid>, by: By) {
        if !self.windows() {
            return;
        }
        self.pointed(by);
        self.changed.chrome = true;
        self.adds_things(self.with_group(solids), self.adds(by));
    }

    /// The same for all that a window takes: with `more` it adds, and takes nothing away.
    pub(super) fn adds_things(&mut self, things: Things, more: bool) {
        let new = if more { things.less(&self.held_things()) } else { things };
        if !(more && new.is_empty()) {
            self.takes_things(new, more);
        }
    }

    /// A press in 3D that is on no line of the grid.
    pub(super) fn pointed(&mut self, by: By) {
        self.leaves_grid();
        if let Some(touch) = by.touch {
            self.places.picks(if touch { Pointer::Touch } else { Pointer::Mouse });
        }
    }

    /// What Enter says where the command in hand still waits for its things and so ends with nothing done.
    pub(super) fn none_picked(&self) -> Option<String> {
        self.gathering.then(|| format!("Nothing was picked for {}", self.current().name))
    }

    /// The command in hand goes on with what was picked for it, when it waits for that and something is.
    /// With nothing free among it the command says why and still waits.
    pub(super) fn go_on(&mut self) -> bool {
        if !self.gathering || self.holds_none() {
            return false;
        }
        let Some(tool) = self.entry.make() else { return false };
        self.changed.chrome = true;
        if !self.lies_on_one(self.entry) {
            return true;
        }
        let things = self.usable(&*tool, self.held_things());
        if things.is_empty() {
            self.hold(things);
            return true;
        }
        let way = self.line.way;
        self.swap(self.entry, tool, things);
        self.recall();
        if let Some(way) = way {
            let _ = self.answered(way); // one that is no way of it for these things is passed over
        }
        self.surface();
        true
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

    /// Whether the tool in hand works on solids now.
    pub(super) fn holds_solids(&self) -> bool {
        self.tool.solids().is_some_and(|held| !held.is_empty())
    }

    /// The words of a command that asks for its things name P, once there was a command before.
    pub(super) fn offers_previous(&self, mut talk: Talk) -> Talk {
        if self.gathering && self.in_space && self.holds_none() {
            talk.wants = "Pick what to work on, or click beside it for a window · Esc cancels".into();
        }
        if self.gathering && !self.things.is_empty() {
            talk.wants = format!("{} · P the last ones", talk.wants).into();
        }
        talk
    }

    /// Keeps what the command in hand works on, as its tool goes down.
    pub(super) fn keep_things(&mut self) {
        if !Self::gathers(self.entry) || self.gathering {
            return;
        }
        let (away, solids) = (self.tool.away().unwrap_or_default(), self.tool.solids().unwrap_or_default());
        let things = Things { items: self.tool.selection(), away, solids };
        if !things.is_empty() {
            self.things = things;
        }
    }

    /// A place typed in 3D, or with its height, for the command that asks for solids: it takes the one that stands there, as a
    /// click on it does. What that says, where there is one.
    pub(super) fn takes_standing(&mut self, at: Point2, high: Option<f64>) -> Option<Told> {
        let flat = !self.in_space;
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
        let one = (part, Some(place));
        let new = !self.held_things().has(&one);
        self.adds_things(Things { solids: vec![one], ..Things::default() }, true);
        self.changed.chrome = true;
        new.then(|| Ok(String::new()))
    }

    /// A place typed where no line is, for the command that asks for its things: it takes the innermost closed path round it,
    /// and with that the solid that is made of it. Whether there was one.
    pub(super) fn takes_round(&mut self, at: Point2) -> bool {
        let Some(sheet) = self.book.sheet(&self.sheet).filter(|_| self.gathering) else { return false };
        let held = self.tool.selection();
        let free = |i: &&Item| !self.book.passes(sheet.head.left_out(), i) && held.iter().all(|id| id.0 != i.meta.id);
        let Some(item) = innermost(sheet.live().filter(free), at) else { return false };
        let items = group::whole(sheet, &[ItemId(item.meta.id.clone())]);
        self.adds_things(Things { items, ..Things::default() }, true);
        self.changed.chrome = true;
        true
    }

    /// P: the things of the last command that are still there, beside those that are picked already.
    fn previous(&mut self) {
        if !self.gathering {
            return self.refuse("P is for a command that asks what it works on".into());
        }
        self.adds_things(self.things.clone(), true);
        if self.holds_none() {
            self.refuse("nothing was picked before".into());
        }
        self.changed.chrome = true;
    }
}
