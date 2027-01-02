//! The layer commands by hand (V222, V226): a layer is meant by picking what lies on it, or by its name. With something picked they
//! work at once; else they ask for it, and Enter goes on. Layer alone is a look for a while: the same key again brings
//! back what it changed, but for what was changed since, and that is kept for the session, not in the file.

use super::life::Instant;
use super::line::Told;
use super::{Pad, PadError};
use crate::tool::{Act, Outcome, Select, Things, and};
use ludwig_book::edit::Edit;
use ludwig_book::group;
use ludwig_book::layer::{Layer, LayerDef, LayerId, Own, leaving};
use ludwig_book::model::{Body, ItemId, SheetId};
use ludwig_ops::modes::{DELETES, Mode};
use ludwig_ops::table::{ludwig as l, shared as s};
use ludwig_ops::{CommandSpec, Family, Input, REST};

/// What is done with the layer of what is picked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    /// Every other one is hidden.
    Alone,
    /// Every other one is faded.
    Fade,
    Hide,
    Lock,
    /// It is drawn on from now on.
    WorkOn,
    /// First what goes there is picked, and then one thing that lies there.
    PutOn,
    /// No layer is meant: the things themselves go (V239).
    Erase,
}

impl Way {
    fn name(self) -> &'static str {
        match self {
            Self::Alone => l::LAYER_ALONE.name,
            Self::Fade => l::LAYER_FADE.name,
            Self::Hide => l::HIDE_LAYER.name,
            Self::Lock => l::LOCK_LAYER.name,
            Self::WorkOn => l::WORK_ON_LAYER.name,
            Self::PutOn => l::PUT_ON_LAYER.name,
            Self::Erase => s::DELETE.name,
        }
    }
}

/// Beside the pad's own instants.
pub(super) static BY_LAYER: &[Instant] = &[
    (&l::LAYER_ALONE, Some(|p, _| p.by_layer(Way::Alone))),
    (&l::LAYER_FADE, Some(|p, _| p.by_layer(Way::Fade))),
    (&l::HIDE_LAYER, Some(|p, _| p.by_layer(Way::Hide))),
    (&l::LOCK_LAYER, Some(|p, _| p.by_layer(Way::Lock))),
    (&l::WORK_ON_LAYER, Some(|p, _| p.by_layer(Way::WorkOn))),
    (&l::PUT_ON_LAYER, Some(|p, _| p.by_layer(Way::PutOn))),
    (&l::SHOW_LAYERS, Some(|p, _| p.show_layers())),
];

/// Whether the row is one of these: in 3D too the pad runs them, not the page.
pub(super) fn is_by_layer(row: &CommandSpec) -> bool {
    BY_LAYER.iter().any(|(c, _)| *c == row)
}

/// What was picked, and the sheet its items lie on.
#[derive(Clone, Debug)]
struct Picked {
    sheet: SheetId,
    things: Things,
}

/// A command waits for what tells its layer.
#[derive(Clone, Debug)]
pub(super) struct Asking {
    way: Way,
    /// What goes on the layer that is asked for.
    goes: Option<Picked>,
}

impl Asking {
    fn wants(&self) -> &'static str {
        match (self.way, &self.goes) {
            (Way::Alone | Way::Fade, _) => {
                "Pick what is on the layers to keep, or type a name · Enter goes on · Esc cancels"
            }
            (Way::Hide, _) => "Pick what is on the layers to hide, or type a name · Enter goes on · Esc cancels",
            (Way::Lock, _) => "Pick what is on the layers to lock, or type a name · Enter goes on · Esc cancels",
            (Way::WorkOn, _) => {
                "Pick one thing on the layer to draw on, or type its name · Enter goes on · Esc cancels"
            }
            (Way::Erase, _) => "Pick what to delete · Enter deletes · Esc cancels",
            (Way::PutOn, None) => "Pick what goes on another layer · Enter goes on · Esc cancels",
            (Way::PutOn, Some(_)) => {
                "Pick one thing on the layer it goes to, or type its name · Enter goes on · Esc cancels"
            }
        }
    }
}

/// How a layer shows, and whether it is locked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct State {
    hidden: bool,
    faded: bool,
    locked: bool,
}

fn state(def: &LayerDef) -> State {
    State { hidden: def.hidden, faded: def.faded, locked: def.locked }
}

/// A layer that was changed so that another one is alone, or that one itself where it was hidden.
#[derive(Clone, Debug)]
struct Set {
    id: LayerId,
    was: State,
    to: State,
    /// It is one of the others.
    other: bool,
}

/// What Layer alone did.
#[derive(Clone, Debug)]
pub(super) struct Alone {
    way: Way,
    set: Vec<Set>,
    /// What the drawing in hand alone hid before.
    here: (SheetId, Vec<LayerId>),
}

fn names(defs: &[&LayerDef]) -> String {
    match defs {
        [one] => one.name.clone(),
        many => format!("{} layers", many.len()),
    }
}

impl Pad {
    /// Whether this is Delete where it can ask what it deletes.
    pub(super) fn erases(&self, id: &str) -> bool {
        self.mode != Mode::Sketch && id == s::DELETE.id
    }

    /// Deletes what is selected. With nothing selected a letter or a word asks for it, as every command that works on things
    /// does; the Delete key, `key`, does nothing then.
    pub(super) fn erase(&mut self, key: &str) {
        let has = self.tool.busy() && (self.life.current() == REST || self.life.current().family == Family::Building);
        if !self.erases(s::DELETE.id) || self.layer_waits() || has || key.len() > 1 {
            return self.act(&Act::Delete);
        }
        self.by_layer(Way::Erase);
    }

    /// Deletes the solids that are picked, and the lines with them on whichever drawing they lie, as one step.
    pub(super) fn erase_solids(&mut self) {
        let mut all = self.modelled();
        let [_, solids] = DELETES;
        let Some(own) = self.catalogue.find_in(self.mode, solids.id) else { return };
        let Some(mut tool) = own.make() else { return };
        let mut out = tool.act(&Act::Parts(std::mem::take(&mut all.solids)), &mut self.call_cx(own));
        if out.refusal.is_none() {
            let gone = |on: &SheetId, id: &ItemId| {
                out.edits.iter().any(|e| matches!(e, Edit::Delete { sheet, id: of } if sheet == on && of == id))
            };
            all.items.retain(|id| !gone(&self.sheet, id));
            all.away.retain(|(sheet, id)| !gone(sheet, id));
            let (edits, said) = all.erased(&self.book, &self.sheet, &mut self.ids);
            out.edits.extend(edits);
            out.said = and(out.said, said);
        }
        if !out.edits.is_empty() {
            self.hold(Things::default());
        }
        self.apply(Outcome { draft: None, ..out });
    }

    /// The command in hand goes down, and nothing is.
    fn rests(&mut self) -> Result<(), PadError> {
        self.put_down();
        let steps = self.life.step(Input::Esc { busy: false });
        self.carry(steps, None, "")
    }

    fn by_layer(&mut self, way: Way) {
        if !self.means_layers() {
            return self.refuse("first draw a sketch: its layers are its own".into());
        }
        if matches!(way, Way::Alone | Way::Fade) && self.goes_back() {
            return;
        }
        let picked = self.picked_now();
        self.layer_ends();
        if self.life.current() != REST {
            // The tool in hand keeps what it has in progress, and goes down.
            let _ = self.rests();
        }
        match (picked.things.len(), way) {
            (0, _) => self.layer_asks(way, None),
            (_, Way::PutOn) => self.layer_asks(way, Some(picked)),
            _ => {
                self.of_picked(way, None, &picked);
            }
        }
    }

    fn picked_now(&self) -> Picked {
        Picked { sheet: self.sheet.clone(), things: self.held_things() }
    }

    fn layer_asks(&mut self, way: Way, goes: Option<Picked>) {
        self.swap(self.entry, Box::new(Select::for_command()), Things::default());
        self.asking = Some(Asking { way, goes });
        self.changed.chrome = true;
    }

    /// Whether one of these waits for what is to be picked.
    pub(super) fn layer_waits(&self) -> bool {
        self.asking.is_some()
    }

    /// What it says while it waits.
    pub(super) fn layer_wants(&self) -> Option<&'static str> {
        self.asking.as_ref().map(Asking::wants)
    }

    /// It waits no more, and what was picked for it stays picked; whether it did.
    pub(super) fn layer_ends(&mut self) -> bool {
        if !self.layer_waits() {
            return false;
        }
        self.asking = None;
        if let Some(tool) = self.entry.make() {
            self.swap(self.entry, tool, self.held_things());
        }
        self.changed.chrome = true;
        true
    }

    /// Enter: goes on with what was picked; whether it waited.
    pub(super) fn layer_goes(&mut self) -> bool {
        let Some(asking) = self.asking.clone() else { return false };
        let picked = self.picked_now();
        if picked.things.is_empty() {
            self.refuse("nothing is picked".into());
        } else if asking.way == Way::PutOn && asking.goes.is_none() {
            self.layer_asks(Way::PutOn, Some(picked));
        } else if self.of_picked(asking.way, asking.goes, &picked) {
            self.layer_ends();
        }
        true
    }

    /// A layer typed by its name while it waits: what was done, or `None` where that is no layer.
    pub(super) fn layer_typed(&mut self, text: &str) -> Option<Told> {
        let asking = self.asking.clone()?;
        let before = self.last_notice();
        if text.is_empty() {
            self.layer_goes();
        } else if asking.way == Way::PutOn && asking.goes.is_none() {
            return None;
        } else {
            let id = self.named(text).ok()?.id();
            if self.with_layers(asking.way, asking.goes, vec![Some(id)]) {
                self.layer_ends();
            }
        }
        Some(self.done(asking.way.name(), before))
    }

    /// Does it with the layers of what is picked; whether it was done.
    fn of_picked(&mut self, way: Way, goes: Option<Picked>, picked: &Picked) -> bool {
        if way == Way::Erase {
            // The things are the hand's again, and go as they do by the Delete key.
            self.layer_ends();
            if self.holds_solids() {
                self.erase_solids();
                return true;
            }
            self.act(&Act::Delete);
            return true;
        }
        let layers = self.layers_of(picked);
        self.with_layers(way, goes, layers)
    }

    /// Whether what is picked lies on a layer, or some of it.
    pub(super) fn on_layers(&self) -> bool {
        self.layers_of(&self.picked_now()).iter().any(Option::is_some)
    }

    /// The layers these lie on, each once; `None` for what lies on none.
    fn layers_of(&self, picked: &Picked) -> Vec<Option<LayerId>> {
        let mut all: Vec<Option<LayerId>> = Vec::new();
        let mut put = |id: Option<LayerId>| {
            if !all.contains(&id) {
                all.push(id);
            }
        };
        let sheet = self.book.sheet(&picked.sheet);
        for item in picked.things.items.iter().filter_map(|id| sheet?.item(id)) {
            put(self.book.layer_of(item).map(|l| l.id()));
        }
        for (part, place) in &picked.things.solids {
            let Some(part) = self.book.part(part) else { continue };
            let places = part.def.places.iter().filter(|p| place.is_none_or(|id| p.id == id));
            places.for_each(|p| put(part.on_layer(&self.book, p).map(|l| l.id())));
        }
        all
    }

    fn with_layers(&mut self, way: Way, goes: Option<Picked>, layers: Vec<Option<LayerId>>) -> bool {
        match way {
            Way::WorkOn => self.work_on_layer(layers.into_iter().next().flatten()),
            Way::PutOn => goes.is_some_and(|goes| self.put_on(goes, layers.into_iter().next().flatten())),
            _ => {
                let layers: Vec<LayerId> = layers.into_iter().flatten().collect();
                if layers.is_empty() {
                    self.refuse("what is picked is on no layer".into());
                    return false;
                }
                match way {
                    Way::Alone | Way::Fade => self.alone(way, &layers),
                    _ => self.shut_layers(way == Way::Hide, &layers),
                }
            }
        }
    }

    /// Sets the layers to these states, as one step, and has the drawing in hand hide `without` alone where that is given.
    fn set_states(&mut self, to: &[(LayerId, State)], without: Option<Vec<LayerId>>) -> bool {
        let edit = |(id, to): &(LayerId, State)| {
            let was = &self.book.layer(id)?.def;
            let def = LayerDef { hidden: to.hidden, faded: to.faded, locked: to.locked, ..was.clone() };
            (def != *was).then(|| Edit::SetLayer { id: id.clone(), def })
        };
        let without = without.filter(|w| w != self.book.drawn_on(&self.sheet).without);
        let here = without.map(|without| Edit::HideLayers { sheet: self.sheet.clone(), without });
        let edits: Vec<Edit> = to.iter().filter_map(edit).chain(here).collect();
        if edits.is_empty() {
            return true;
        }
        self.put_down();
        self.commit(edits)
    }

    /// These layers alone: the others that are seen are hidden, or faint and locked. One that is named while it is hidden is
    /// shown.
    fn alone(&mut self, way: Way, keep: &[LayerId]) -> bool {
        let set = |l: &Layer| {
            let (id, was) = (l.id(), state(&l.def));
            let other = !keep.contains(&id);
            let to = match (other, way) {
                (false, _) => State { hidden: false, faded: false, ..was },
                (_, Way::Alone) => State { hidden: true, ..was },
                _ => State { faded: true, ..was },
            };
            (if other { !was.hidden } else { was != to }).then_some(Set { id, was, to, other })
        };
        let set: Vec<Set> = self.listed_layers().filter_map(set).collect();
        let here = self.book.drawn_on(&self.sheet).without.to_vec();
        let shown = leaving(&here, keep, false);
        if !self.set_states(&set.iter().map(|s| (s.id.clone(), s.to)).collect::<Vec<_>>(), Some(shown)) {
            return false;
        }
        let kept: Vec<&LayerDef> = keep.iter().filter_map(|id| Some(&self.book.layer(id)?.def)).collect();
        let how = if way == Way::Alone { "hidden" } else { "faded" };
        let said = match set.iter().filter(|s| s.other).count() {
            0 => format!("{} alone: no other is shown", names(&kept)),
            1 => format!("{} alone: 1 more is {how}", names(&kept)),
            n => format!("{} alone: {n} more are {how}", names(&kept)),
        };
        self.alone = (!set.is_empty()).then_some(Alone { way, set, here: (self.sheet.clone(), here) });
        self.report(said);
        true
    }

    /// The layers that were set and are still so; none after an undo, for then that is over.
    fn still_set(&self) -> Vec<&Set> {
        let Some(alone) = &self.alone else { return Vec::new() };
        let still = |s: &&Set| self.book.layer(&s.id).is_some_and(|l| !l.meta.deleted && state(&l.def) == s.to);
        let changed = |s: &Set| s.was != s.to;
        let still: Vec<&Set> = alone.set.iter().filter(still).collect();
        let over = alone.set.iter().any(changed) && !still.iter().any(|s| changed(s));
        if over { Vec::new() } else { still }
    }

    /// Brings back what was before a layer was alone; whether one was.
    fn goes_back(&mut self) -> bool {
        let to: Vec<(LayerId, State)> = self.still_set().into_iter().map(|s| (s.id.clone(), s.was)).collect();
        let here = self.alone.take().map(|a| a.here).filter(|(sheet, _)| *sheet == self.sheet);
        if to.is_empty() {
            return false;
        }
        self.layer_ends();
        if self.set_states(&to, here.map(|(_, without)| without)) {
            self.report("The layers are as they were".into());
        }
        true
    }

    /// Whether a layer is alone, the others hidden.
    pub(super) fn one_alone(&self) -> bool {
        self.alone.as_ref().is_some_and(|a| a.way == Way::Alone) && !self.still_set().is_empty()
    }

    /// The key of a layer in the list: this one alone, or what was before.
    pub(super) fn layer_alone(&mut self, layer: &str) -> Result<(), PadError> {
        let id = self.live_layer(layer)?.id();
        if !self.goes_back() {
            self.alone(Way::Alone, &[id]);
        }
        Ok(())
    }

    /// Hides these, or locks them.
    fn shut_layers(&mut self, hide: bool, layers: &[LayerId]) -> bool {
        let to = |id: &LayerId| {
            let was = state(&self.book.layer(id)?.def);
            Some((id.clone(), if hide { State { hidden: true, ..was } } else { State { locked: true, ..was } }))
        };
        let to: Vec<_> = layers.iter().filter_map(to).collect();
        if !self.set_states(&to, None) {
            return false;
        }
        let defs: Vec<&LayerDef> = layers.iter().filter_map(|id| Some(&self.book.layer(id)?.def)).collect();
        let (is, how) = (if defs.len() == 1 { "is" } else { "are" }, if hide { "hidden" } else { "locked" });
        let said = format!("{} {is} {how}", names(&defs));
        if hide {
            // Nothing that is out of sight stays picked.
            self.lit.clear();
            self.hold(Things::default());
        }
        self.report(said);
        true
    }

    /// Every layer is shown and free, as one step.
    fn show_layers(&mut self) {
        self.layer_ends();
        self.alone = None;
        let to: Vec<_> =
            self.listed_layers().map(|l| (l.id(), State { hidden: false, faded: false, locked: false })).collect();
        if self.set_states(&to, Some(Vec::new())) {
            self.report("All layers are shown and free".into());
        }
    }

    fn work_on_layer(&mut self, layer: Option<LayerId>) -> bool {
        let def = layer.as_ref().and_then(|id| self.book.layer(id)).map(|l| &l.def);
        let said = match def {
            Some(def) if def.locked => format!("{} is locked", def.name),
            Some(def) => format!("Drawing on {} now", def.name),
            None => "Drawing on no layer now".into(),
        };
        let shows: Vec<Edit> = layer.iter().flat_map(|id| self.uncovers(id)).collect();
        if !shows.is_empty() && !self.commit(shows) {
            return false;
        }
        self.take_up_layer(layer);
        self.own = Default::default();
        self.report(said);
        true
    }

    /// Lays what was picked on the layer, in all of its look: of a solid, the lines it is made from, or the one of its places.
    fn put_on(&mut self, goes: Picked, layer: Option<LayerId>) -> bool {
        let (edits, count, left) = self.laying(goes, layer.as_ref());
        if edits.is_empty() {
            self.refuse(left.unwrap_or_else(|| "nothing is picked".into()));
            return false;
        }
        if !self.commit(edits) {
            return false;
        }
        let name = layer.and_then(|id| Some(self.book.layer(&id)?.def.name.clone()));
        let on = name.unwrap_or_else(|| "no layer".into());
        let said = format!("{count} {} on {on} now", if count == 1 { "is" } else { "are" });
        self.report(left.map_or_else(|| said.clone(), |left| format!("{said}, {left}")));
        true
    }

    fn laying(&self, goes: Picked, layer: Option<&LayerId>) -> (Vec<Edit>, usize, Option<String>) {
        let lay = |sheet: &SheetId, id: ItemId| Edit::Lay {
            sheet: sheet.clone(),
            id,
            layer: layer.cloned(),
            own: Own::default(),
        };
        let Picked { sheet: on, things: Things { mut items, solids, .. } } = goes;
        let sheet = self.book.sheet(&on);
        items.retain(|id| sheet.and_then(|s| s.item(id)).is_some_and(|i| !matches!(&i.body, Body::View(v) if !v.copy)));
        let left = sheet.and_then(|s| group::free(&self.book, s, &mut items));
        let mut count = items.len();
        let mut edits: Vec<Edit> = items.into_iter().map(|id| lay(&on, id)).collect();
        for (part, place) in solids {
            let Some(part) = self.book.part(&part) else { continue };
            count += 1;
            let mut def = part.def.clone();
            let one = place.filter(|_| def.places.len() > 1);
            def.lay(one, layer);
            if one.is_none() {
                let lines = std::iter::once(&part.def.outline).chain(&part.def.holes);
                edits.extend(lines.map(|id| lay(&part.def.of, id.clone())));
            }
            if def != part.def {
                edits.push(Edit::SetPart { id: part.id(), def });
            }
        }
        (edits, count, left)
    }
}
