//! The keys that fit what is chosen (V246): a quick click of the right button at rest, or two fingers tapped on glass, opens them
//! where it happened, the last command on top. On a drawing each command is tried on what is chosen, as a program's call, and
//! has a key only where it would change something. Nothing of the trial is kept. The windows that say what is chosen and narrow it
//! have theirs while they are shut (V289).

use super::chrome::EntryView;
use super::gather::{By, Solid};
use super::{Pad, PadError};
use crate::Point2;
use crate::tool::Cx;
use crate::tool::catalogue::{LUDWIG, Run};
use crate::tool::select::choices;
use ludwig_book::json::{Out, ToJson, Value};
use ludwig_book::model::{Body, ItemId};
use ludwig_book::placed::is_figure;
use ludwig_ops::modes::{self, Mode, ON_DRAWN, ON_SOLIDS};
use ludwig_ops::table::ludwig as l;
use ludwig_ops::{CommandSpec, REST};

/// The keys while they are out.
#[derive(Clone, Debug)]
pub(super) struct Fitting {
    at: Point2,
    chosen: usize,
    keys: Vec<&'static CommandSpec>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FitsView {
    /// Where, screen px.
    pub at: [f64; 2],
    /// How many things or solids are chosen.
    pub chosen: usize,
    /// The command taken last.
    pub again: Option<EntryView>,
    pub keys: Vec<EntryView>,
}

impl ToJson for FitsView {
    fn write(&self, out: &mut Out) {
        out.obj()
            .field("at", &self.at)
            .field("chosen", &self.chosen)
            .field("again", &self.again)
            .field("keys", &self.keys);
    }
}

impl Pad {
    /// A quick secondary click at `at`, screen px, over the solid `on` in a 3D view. At rest it opens the keys that fit; with
    /// something in progress it finishes that ([`Pad::aside`]); in Sketch, with nothing chosen, it goes on with the last command.
    pub(super) fn secondary(&mut self, at: Point2, on: Option<Solid>) {
        let resting = self.life.current() == REST || !self.works();
        let waits = self.zoom_waiting() || self.layer_waits() || self.gathering || self.values_at.is_some();
        if !LUDWIG || !std::ptr::eq(self.program, &modes::LUDWIG) || !resting || waits || self.presenting {
            return self.aside();
        }
        if self.mode == Mode::Sketch && self.at_hand().len() == 0 {
            return self.aside();
        }
        self.choose_under(at, on);
        let keys = self.fitting_keys();
        let chosen = self.at_hand().len();
        let some = !keys.is_empty() || self.life.again().is_some();
        self.fitting = some.then_some(Fitting { at, chosen, keys });
        self.changed.chrome = true;
    }

    /// The space bar: the last command again, on what is chosen; with something in progress that goes on.
    pub(super) fn last_again(&mut self) {
        self.fits_end();
        // A mode with nothing in hand starts it too.
        if self.works() || !self.again() {
            self.aside();
        }
    }

    /// The keys go; whether they were out.
    pub(super) fn fits_end(&mut self) -> bool {
        let out = LUDWIG && self.fitting.take().is_some();
        self.changed.chrome |= out;
        out
    }

    /// What lies there is chosen in place of the rest, unless it is chosen already. Beside everything the choice stays.
    fn choose_under(&mut self, at: Point2, on: Option<Solid>) {
        if !self.profile().on_drawing() {
            if on.as_ref().is_some_and(|s| !self.lit().contains(s)) {
                self.pick_solid(on, By::default());
            }
            return;
        }
        if self.blocked().is_some() || self.barred_at(at).is_some() {
            return;
        }
        let p = self.view.to_sheet(at);
        let had = self.tool.selection();
        let mut cx = cx!(self, self.entry);
        let Some(there) = choices(&mut cx, p).into_iter().next() else { return };
        if !there.iter().any(|id| had.contains(id)) {
            let out = self.tool.hand(there, &mut cx);
            self.apply(out);
        }
    }

    fn fitting_keys(&mut self) -> Vec<&'static CommandSpec> {
        let on_drawing = self.profile().on_drawing();
        let held = self.at_hand();
        if held.len() == 0 {
            return Vec::new();
        }
        let offers = if on_drawing { &ON_DRAWN } else { &ON_SOLIDS };
        let mut keys = Vec::new();
        let mut may_go = true;
        if on_drawing {
            let (items, _) = self.free();
            may_go = !items.is_empty();
            keys.extend(offers.works.iter().copied().filter(|row| self.has_use(row, &items)));
        } else if held.len() > 1 {
            keys.extend(offers.works);
        }
        if self.mode != Mode::Sketch {
            if may_go && self.book.live_layers().next().is_some() {
                keys.push(&l::PUT_ON_LAYER);
            }
            if self.on_layers() {
                keys.extend([&l::HIDE_LAYER, &l::LAYER_ALONE]);
            }
        }
        let shut = [(&l::PROPERTIES, !self.properties), (&l::CHOOSE, !self.choosing.open)];
        keys.extend(shut.into_iter().filter(|(row, shut)| *shut && self.runs(row)).map(|(row, _)| row));
        if may_go {
            keys.push(offers.delete);
        }
        keys
    }

    /// Whether the command has something to do with these. Make block asks for a point first, which no trial gives.
    fn has_use(&mut self, row: &CommandSpec, items: &[ItemId]) -> bool {
        if *row != l::MAKE_BLOCK {
            return self.changes(row, items);
        }
        let figure = self.book.sheet(&self.sheet).is_some_and(is_figure);
        let copy = |id: &ItemId| {
            self.book
                .sheet(&self.sheet)
                .and_then(|s| s.item(id))
                .is_some_and(|i| matches!(&i.body, Body::View(v) if v.copy))
        };
        figure && self.runs(row) && !items.is_empty() && !(items.len() == 1 && copy(&items[0]))
    }

    /// Whether the command would change something of these.
    fn changes(&mut self, row: &CommandSpec, items: &[ItemId]) -> bool {
        let Some(entry) = self.catalogue.find(row.id) else { return false };
        let Some(Run::Make(run)) = entry.call().map(|c| c.run) else { return false };
        let of = |field: &str, is| Value::Obj(vec![(field.into(), is)]);
        let ids = || items.iter().map(|id| Value::Str(id.0.clone()));
        // Of them all, or of one at a time: a command takes the one or the other, and refuses what it does not know.
        let tries = std::iter::once(of("items", Value::Arr(ids().collect()))).chain(ids().map(|id| of("item", id)));
        let sheet = self.sheet.clone();
        let mut cx = Cx { sheet: &sheet, ..self.call_cx(entry) };
        tries.into_iter().any(|args| run(&args, &mut cx).is_ok_and(|edits| !edits.is_empty()))
    }

    pub(super) fn fits_view(&self) -> Option<FitsView> {
        let Fitting { at, chosen, keys } = self.fitting.as_ref().filter(|_| LUDWIG)?;
        let bound = self.keys();
        let view = |c: &'static CommandSpec| {
            let (by, alone) = self.reach(c, &bound);
            EntryView { id: c.id, name: c.name, by, alone }
        };
        Some(FitsView {
            at: [at.x, at.y],
            chosen: *chosen,
            again: self.life.again().map(view),
            keys: keys.iter().copied().map(view).collect(),
        })
    }

    /// The page's word: a click of the right button at `at`, in a 3D view, or with no place, that the keys go.
    pub(super) fn aside_at(&mut self, at: Option<Point2>, on: Option<Solid>) -> Result<(), PadError> {
        match at {
            Some(at) if !(at.x.is_finite() && at.y.is_finite()) => {
                return Err(PadError::Invalid("a click needs a place"));
            }
            Some(at) => self.secondary(at, on),
            None => drop(self.fits_end()),
        }
        Ok(())
    }
}
