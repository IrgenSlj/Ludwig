//! The keys that fit what is chosen (V246): a click of the wheel, or two fingers tapped on glass, opens them where it happened, the
//! last command on top. The right button takes that command at once, on what is chosen (V438). They stand in groups (V557): show, layer, together. Each command is
//! tried on what is chosen, and is grey where it would change nothing. Nothing of the trial is kept. The windows that say what is chosen and narrow it
//! have theirs while they are shut (V289).

use super::assist::SignView;
use super::chrome::EntryView;
use super::gather::{By, Solid};
use super::{Pad, PadError, by_thing, group};
use crate::Point2;
use crate::tool::catalogue::Run;
use crate::tool::select::choices;
use crate::tool::{Cx, Things};
use ludwig_book::json::{Out, ToJson, Value};
use ludwig_book::model::{Body, ItemId, SheetId};
use ludwig_book::off::Act;
use ludwig_ops::modes::{self, AT_CHOSEN, Group, LAYS, Mode, OF_SOLIDS, SAMES};
use ludwig_ops::table::{ludwig as l, shared as s};
use ludwig_ops::{CommandSpec, REST};

/// What was clicked at a place, for the last command again or for the keys that fit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Clicked {
    Right,
    Wheel,
    /// Two fingers on glass, which has neither.
    Fingers,
}

/// The keys while they are out.
#[derive(Clone, Debug)]
pub(super) struct Fitting {
    at: Point2,
    chosen: usize,
    /// The groups that have something for it, with what each key would do nothing for.
    groups: Vec<(&'static Group, Vec<&'static CommandSpec>)>,
    /// What would choose nothing more, of those that choose all that is as what is chosen; none where nothing is.
    same: Option<Vec<&'static CommandSpec>>,
    keys: Vec<&'static CommandSpec>,
    /// With the usual commands of the mode over them, and the latest ones below (V393).
    whole: bool,
}

/// One of the groups, with each of its keys.
#[derive(Clone, Debug, PartialEq)]
pub struct FitGroup {
    pub name: &'static str,
    pub keys: Vec<EntryView>,
    /// Those that would change nothing now, which are grey.
    pub idle: Vec<&'static str>,
}

impl ToJson for FitGroup {
    fn write(&self, out: &mut Out) {
        out.obj().field("name", &self.name).field("keys", &self.keys).field("idle", &self.idle);
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct FitsView {
    /// Where, screen px.
    pub at: [f64; 2],
    /// How many things or solids are chosen.
    pub chosen: usize,
    /// The command taken last.
    pub again: Option<EntryView>,
    /// What can be done with them, in groups that always stand in one order.
    pub groups: Vec<FitGroup>,
    /// What chooses all that is as what is chosen (V621).
    pub same: Option<FitGroup>,
    /// What stands beside that: Choose by, Delete, Properties.
    pub keys: Vec<EntryView>,
    /// The usual commands of the mode, as pictures.
    pub usual: Vec<EntryView>,
    /// The commands started before the last one.
    pub latest: Vec<EntryView>,
    /// Whether those are the person's own.
    pub own: bool,
    /// The snaps, in place of commands while a tool looks for a place.
    pub snaps: Vec<SignView>,
}

impl ToJson for FitsView {
    fn write(&self, out: &mut Out) {
        out.obj()
            .field("at", &self.at)
            .field("chosen", &self.chosen)
            .field("again", &self.again)
            .field("groups", &self.groups)
            .field_if(self.same.is_some(), "same", &self.same)
            .field("keys", &self.keys)
            .field("usual", &self.usual)
            .field("latest", &self.latest)
            .field_if(self.own, "own", &self.own)
            .field_if(!self.snaps.is_empty(), "snaps", &self.snaps);
    }
}

impl Pad {
    /// A quick secondary click at `at`, screen px, over the solid `on` in a 3D view. With something in progress it finishes that
    /// ([`Pad::aside`]); at rest it is the last command again, whatever is chosen (V438). Where there is none, and for two `fingers`, as
    /// glass has no wheel, it opens the keys that fit, in Sketch only for what is chosen.
    pub(super) fn secondary(&mut self, at: Point2, on: Option<Solid>, fingers: bool) {
        let resting = self.life.current() == REST;
        let waits = self.zoom_waiting() || self.layer_waits() || self.gathering || self.values_at.is_some();
        if !std::ptr::eq(self.program, &modes::LUDWIG) || !resting || waits || self.presenting {
            return self.aside();
        }
        let none = self.at_hand().len() == 0;
        if none && self.mode == Mode::Sketch {
            return self.aside();
        }
        if !fingers && self.again() {
            return;
        }
        self.choose_under(at, on);
        let whole = self.at_hand().len() == 0;
        self.keys_at(at, whole);
    }

    /// The wheel clicked at `at`: the same window with the usual commands and the latest ones, whatever is chosen or in hand, which
    /// both stay (V393). Where the commands are out of sight it does nothing.
    fn wheel_clicked(&mut self, at: Point2) {
        if std::ptr::eq(self.program, &modes::LUDWIG) && !self.presenting {
            self.keys_at(at, true);
        }
    }

    fn keys_at(&mut self, at: Point2, whole: bool) {
        let rests = self.life.current() == REST;
        let (groups, keys) = if rests { (self.fitting_groups(whole), self.fitting_keys()) } else { Default::default() };
        let chosen = self.at_hand().len();
        let some = !(keys.is_empty() && groups.is_empty())
            || self.life.again().is_some()
            || whole && (self.has_own_keys() || !self.at_wheel(self.mode).is_empty());
        let more = |row: &&CommandSpec| self.alike(row).len() <= chosen;
        let same = (rests && chosen > 0).then(|| SAMES.rows.iter().copied().filter(more).collect());
        self.fitting = some.then_some(Fitting { at, chosen, groups, same, keys, whole });
        self.changed.chrome = true;
    }

    /// The space bar: the last command again, on what is chosen; with something in progress that goes on.
    pub(super) fn last_again(&mut self) {
        self.fits_end();
        self.aside();
    }

    /// The keys go; whether they were out.
    pub(super) fn fits_end(&mut self) -> bool {
        let out = self.fitting.take().is_some();
        self.changed.chrome |= out;
        out
    }

    /// What lies there is chosen in place of the rest, unless it is chosen already. Beside everything the choice stays.
    fn choose_under(&mut self, at: Point2, on: Option<Solid>) {
        if self.in_space {
            if on.as_ref().is_some_and(|s| !self.lit().contains(s)) {
                self.pick_solid(on, By::default());
            }
            return;
        }
        if self.blocked().is_some() || self.barred_at(at).is_some() {
            return;
        }
        let p = self.view.to_sheet(at);
        let (_, had) = self.drawn_things();
        let mut cx = cx!(self, self.entry);
        let Some(there) = choices(&mut cx, p).into_iter().next() else { return };
        let away = self.tool.away().unwrap_or_default();
        if !(there.items.iter().any(|id| had.contains(id)) || there.away.iter().any(|line| away.contains(line))) {
            self.hold(there);
        }
    }

    /// The groups that have something for what is chosen. With nothing chosen, in the `whole` window, what brings things back.
    fn fitting_groups(&mut self, whole: bool) -> Vec<(&'static Group, Vec<&'static CommandSpec>)> {
        let picked = self.held_things();
        if picked.is_empty() && !whole {
            return Vec::new();
        }
        let (on, items, _) = self.free();
        let mut groups = Vec::new();
        for group in AT_CHOSEN {
            let there: Vec<_> = group.rows.iter().copied().filter(|row| self.runs(row)).collect();
            let idle: Vec<_> = there.iter().copied().filter(|row| !self.has_work(row, &picked, &on, &items)).collect();
            if idle.len() < there.len() {
                groups.push((group, idle));
            }
        }
        groups
    }

    /// Whether the command of a group would change something, with these in hand.
    fn has_work(&mut self, row: &CommandSpec, picked: &Things, on: &SheetId, items: &[ItemId]) -> bool {
        if let Some(act) = by_thing::act(row) {
            return self.would(act, picked);
        }
        let some = !picked.is_empty();
        match row.id {
            id if id == l::SHOW_LAYERS.id => {
                let all: Vec<_> = self.listed_layers().map(|l| l.id()).collect();
                !self.book.mend_layers(self.whose().of(), self.layers_on(), Act::Free, &all).is_empty()
            }
            id if id == l::PUT_ON_LAYER.id => some && self.listed_layers().next().is_some(),
            id if LAYS.rows.iter().any(|row| row.id == id) => some && self.would_by_layer(row),
            _ if OF_SOLIDS.contains(&row) => picked.solids.len() > 1,
            _ if items.is_empty() || !picked.solids.is_empty() => false,
            // Of lines that lie on another drawing these alone are for the view in hand too.
            _ => (*on == self.sheet || group::ANYWHERE.contains(&row)) && self.changes(row, on, items),
        }
    }

    fn fitting_keys(&mut self) -> Vec<&'static CommandSpec> {
        let picked = self.held_things();
        if picked.is_empty() {
            return Vec::new();
        }
        let may_go = !picked.solids.is_empty() || !picked.away.is_empty() || !self.free().1.is_empty();
        let keys = [(&l::CHOOSE, !self.choosing.open), (&s::DELETE, may_go), (&l::PROPERTIES, !self.properties)];
        keys.into_iter().filter(|(row, shown)| *shown && self.runs(row)).map(|(row, _)| row).collect()
    }

    /// Whether the command would change something of these.
    fn changes(&mut self, row: &CommandSpec, sheet: &SheetId, items: &[ItemId]) -> bool {
        let Some(entry) = self.catalogue.find(row.id) else { return false };
        let Some(Run::Make(run)) = entry.call().map(|c| c.run) else { return false };
        let ids = || items.iter().map(|id| Value::Str(id.0.clone()));
        let all = || ("items".into(), Value::Arr(ids().collect()));
        // Of them all, or of one at a time: a command takes the one or the other, and refuses what it does not know.
        let mut tries = vec![Value::Obj(vec![all()])];
        tries.extend(ids().map(|id| Value::Obj(vec![("item".into(), id)])));
        // One that makes a block of them asks for a place too, any here. A copy alone is of a block already.
        let copy = |id| {
            self.book.sheet(sheet).and_then(|s| s.item(id)).is_some_and(|i| matches!(&i.body, Body::View(v) if v.copy))
        };
        if !matches!(items, [one] if copy(one)) {
            let place = Value::Arr(vec![Value::Uint(0), Value::Uint(0)]);
            tries.push(Value::Obj(vec![all(), ("base".into(), place)]));
        }
        let mut cx = Cx { sheet, ..self.call_cx(entry) };
        tries.into_iter().any(|args| run(&args, &mut cx).is_ok_and(|edits| !edits.is_empty()))
    }

    pub(super) fn fits_view(&self) -> Option<FitsView> {
        let Fitting { at, chosen, groups, same, keys, whole } = self.fitting.as_ref()?;
        let bound = self.keys();
        let view = |c: &'static CommandSpec| {
            let (by, alone) = self.reach(c, &bound);
            EntryView { id: c.id, name: c.name, by, alone }
        };
        // One maker of all three lists, as each closure of its own costs the page bytes.
        let views = |of: &[&'static CommandSpec], but: &[&[&'static CommandSpec]]| {
            let mut made = Vec::new();
            for c in of {
                if !but.iter().any(|b| b.contains(c)) && self.runs(c) {
                    made.push(view(c));
                }
            }
            made
        };
        let snaps = if *whole { self.offers_snaps() } else { Vec::new() };
        let usual = if *whole && snaps.is_empty() { self.at_wheel(self.mode) } else { Vec::new() };
        let latest = if *whole { self.life.latest().get(1..).unwrap_or_default() } else { &[] };
        let grouped: Vec<_> = groups
            .iter()
            .map(|(group, _)| *group)
            .chain(same.as_ref().map(|_| &SAMES))
            .flat_map(|group| group.rows.iter().copied())
            .collect();
        let group = |group: &Group, idle: &[&'static CommandSpec]| FitGroup {
            name: group.name,
            keys: views(group.rows, &[]),
            idle: idle.iter().map(|row| row.id).collect(),
        };
        Some(FitsView {
            at: [at.x, at.y],
            chosen: *chosen,
            again: self.life.again().map(view),
            groups: groups.iter().map(|(of, idle)| group(of, idle)).collect(),
            same: same.as_ref().map(|idle| group(&SAMES, idle)),
            keys: views(keys, &[]),
            usual: views(&usual, &[]),
            latest: views(latest, &[&usual, keys, &grouped]),
            own: *whole && self.has_own_keys(),
            snaps,
        })
    }

    /// The page's word: a click at `at` with this, over a solid in a 3D view, or with no place, that the keys go.
    pub(super) fn aside_at(&mut self, at: Option<Point2>, on: Option<Solid>, by: Clicked) -> Result<(), PadError> {
        match at {
            Some(at) if !(at.x.is_finite() && at.y.is_finite()) => {
                return Err(PadError::Invalid("a click needs a place"));
            }
            Some(at) if by == Clicked::Wheel => self.wheel_clicked(at),
            Some(at) => self.secondary(at, on, by == Clicked::Fingers),
            None => drop(self.fits_end()),
        }
        Ok(())
    }
}
