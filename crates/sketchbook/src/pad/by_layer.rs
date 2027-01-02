//! The layer commands by hand (V222, V226): a layer is meant by picking what lies on it, or by its name. With something picked they
//! work at once; else they ask for it, and Enter goes on. Layer alone is a look for a while: the same key with nothing picked, or with
//! what is alone already, brings back what it changed, but for what was changed since ([`ludwig_book::off`]).

use super::by_thing::{self, BY_THING};
use super::life::Instant;
use super::line::Told;
use super::{Pad, PadError};
use crate::tool::{Act, Outcome, Select, Things, and};
use ludwig_book::edit::Edit;
use ludwig_book::group;
use ludwig_book::layer::{Layer, LayerDef, LayerId, Own};
use ludwig_book::model::{Body, ItemId, SheetId};
use ludwig_book::off::{Act as Mends, Others};
use ludwig_ops::modes::{DELETES, Mode};
use ludwig_ops::table::{ludwig as l, shared as s};
use ludwig_ops::{CommandSpec, Family, Input, REST};

/// What is done with the layer of what is picked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Way {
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
    /// Nor here: they are hidden or locked ([`super::by_thing`]).
    Things(Mends),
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
            Self::Things(act) => by_thing::row(act).name,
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
    BY_LAYER.iter().chain(BY_THING).any(|(c, _)| *c == row)
}

/// What was picked, and the sheet its items lie on.
#[derive(Clone, Debug)]
pub(super) struct Picked {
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
            (Way::Things(act), _) => by_thing::wants(act),
            (Way::PutOn, None) => "Pick what goes on another layer · Enter goes on · Esc cancels",
            (Way::PutOn, Some(_)) => {
                "Pick one thing on the layer it goes to, or type its name · Enter goes on · Esc cancels"
            }
        }
    }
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
    pub(super) fn rests(&mut self) -> Result<(), PadError> {
        self.put_down();
        let steps = self.life.step(Input::Esc { busy: false });
        self.carry(steps, None, "")
    }

    fn by_layer(&mut self, way: Way) {
        if !self.means_layers() {
            return self.refuse("first draw a sketch: its layers are its own".into());
        }
        let picked = self.picked_now();
        if matches!(way, Way::Alone | Way::Fade) && picked.things.is_empty() && self.goes_back() {
            return;
        }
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

    pub(super) fn layer_asks(&mut self, way: Way, goes: Option<Picked>) {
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
        } else if matches!(asking.way, Way::Erase | Way::Things(_)) || asking.way == Way::PutOn && asking.goes.is_none()
        {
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
        if let Way::Things(act) = way {
            return self.of_things(act, &picked.things);
        }
        let layers = self.layers_of(picked);
        self.with_layers(way, goes, layers)
    }

    /// Whether the command would change something for the layers that what is picked lies on.
    pub(super) fn would_by_layer(&self, row: &CommandSpec) -> bool {
        let on: Vec<LayerId> = self.layers_of(&self.picked_now()).into_iter().flatten().collect();
        let what = match row.id {
            id if id == l::LAYER_ALONE.id => Mends::Alone(Others::Hidden),
            id if id == l::HIDE_LAYER.id => Mends::Hide,
            id if id == l::LOCK_LAYER.id => Mends::Lock,
            _ => return !on.is_empty(),
        };
        let (of, here) = (self.whose().of(), self.layers_on());
        let back = matches!(what, Mends::Alone(_)) && self.book.layers_deep(of, here) > 0;
        !on.is_empty() && (back || !self.book.mend_layers(of, here, what, &on).is_empty())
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

    /// Does it to the layers that are listed, `picked` those meant, as one step; what was so already is no step. Whether it was not
    /// refused.
    fn mend_layers(&mut self, what: Mends, picked: &[LayerId]) -> bool {
        let edits = self.book.mend_layers(self.whose().of(), self.layers_on(), what, picked);
        if edits.is_empty() {
            return true;
        }
        self.put_down();
        self.commit(edits)
    }

    /// These layers alone: the others that are seen are hidden, or faint. One that is named while it is hidden is shown. Where
    /// they are alone already, all go back.
    fn alone(&mut self, way: Way, keep: &[LayerId]) -> bool {
        let (others, how) = if way == Way::Alone { (Others::Hidden, "hidden") } else { (Others::Faded, "faded") };
        let seen = self.listed_layers().filter(|l| !self.layer_off(l) && !keep.contains(&l.id())).count();
        let was = self.revision();
        if !self.mend_layers(Mends::Alone(others), keep) {
            return false;
        }
        if self.revision() == was && self.goes_back() {
            return true;
        }
        let kept: Vec<&LayerDef> = keep.iter().filter_map(|id| Some(&self.book.layer(id)?.def)).collect();
        let there = if way == Way::Alone { self.here_alone() } else { "" };
        let said = match seen {
            0 => format!("{} alone: no other is shown", names(&kept)),
            1 => format!("{} alone: 1 more is {how}{there}", names(&kept)),
            n => format!("{} alone: {n} more are {how}{there}", names(&kept)),
        };
        self.report(said);
        true
    }

    /// Brings back what was before the last layers were alone; whether some were.
    fn goes_back(&mut self) -> bool {
        if self.book.layers_deep(self.whose().of(), self.layers_on()) == 0 {
            return false;
        }
        self.layer_ends();
        if self.mend_layers(Mends::Back, &[]) {
            self.report("The layers are as they were".into());
        }
        true
    }

    /// Whether layers are alone, the others hidden.
    pub(super) fn one_alone(&self) -> bool {
        self.book.layers_alone(self.whose().of(), self.layers_on())
    }

    /// The drawing whose layers are meant: with 3D in hand, the model's.
    pub(super) fn layers_on(&self) -> Option<&SheetId> {
        (!self.in_space).then_some(&self.sheet)
    }

    pub(super) fn layer_off(&self, layer: &Layer) -> bool {
        self.book.layer_off(self.whose().of(), self.layers_on(), layer)
    }

    /// Where something is hidden, to say after it: nothing for the model.
    pub(super) fn here_alone(&self) -> &'static str {
        let own = !self.in_space && self.book.hides_there_alone(&self.sheet);
        if own { " in this drawing" } else { "" }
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
        if !self.mend_layers(if hide { Mends::Hide } else { Mends::Lock }, layers) {
            return false;
        }
        let defs: Vec<&LayerDef> = layers.iter().filter_map(|id| Some(&self.book.layer(id)?.def)).collect();
        let (is, how) = (if defs.len() == 1 { "is" } else { "are" }, if hide { "hidden" } else { "locked" });
        let there = if hide { self.here_alone() } else { "" };
        let said = format!("{} {is} {how}{there}", names(&defs));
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
        let all: Vec<LayerId> = self.listed_layers().map(Layer::id).collect();
        if self.mend_layers(Mends::Free, &all) {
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
