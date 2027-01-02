//! Choosing by what things are (G7b, V234): a window whose steps narrow what is chosen, one after the other
//! ([`ludwig_book::sift`]). It starts from what the hand has chosen, else from all there is: on the sheet, or in 3D the solids.
//! Whatever else changes the choice starts it anew. What lies on a locked layer is not chosen, only told; what a step would
//! choose lights up before it is made.

use super::Pad;
use super::command::PadError;
use super::gather::{By, Solid, solid_things};
use super::life::Instant;
use crate::tool::Things;
use ludwig_book::chosen;
use ludwig_book::json::{Out, ToJson};
use ludwig_book::model::{Item, ItemId, PartId, PlaceId};
use ludwig_book::paint::{Geom, Part, SELECT};
use ludwig_book::sift::{self, Asked, Kept, Sifted, Thing};
use ludwig_ops::table::ludwig as l;
use ludwig_ops::{CommandSpec, REST};

pub(super) static CHOOSE: &[Instant] = &[
    (&l::CHOOSE, Some(|p, _| p.show_choose())),
    (&l::SELECT_ALL, Some(|p, _| p.choose_all())),
    (&l::SAME_LAYER, Some(|p, _| p.choose_alike(&l::SAME_LAYER))),
    (&l::SAME_TYPE, Some(|p, _| p.choose_alike(&l::SAME_TYPE))),
    (&l::SAME_MATERIAL, Some(|p, _| p.choose_alike(&l::SAME_MATERIAL))),
];

/// What a line and a solid are asked for each, as the steps call it.
fn by(row: &CommandSpec) -> &'static [&'static str] {
    match row.id {
        id if id == l::SAME_LAYER.id => &["layer"],
        id if id == l::SAME_TYPE.id => &["kind", "role"],
        _ => &["material"],
    }
}

/// What is chosen: items of the open sheet, or solids.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Held {
    items: Vec<ItemId>,
    solids: Vec<Solid>,
}

impl Held {
    pub(super) fn len(&self) -> usize {
        self.items.len() + self.solids.len()
    }
}

fn held<'a>(things: impl Iterator<Item = Thing<'a>>) -> Held {
    let mut held = Held::default();
    for thing in things {
        match thing {
            Thing::Item(item) => held.items.push(ItemId(item.meta.id.clone())),
            Thing::Solid(part, place) => held.solids.push(Solid { part: part.id(), place: Some(place.id.0) }),
        }
    }
    held
}

#[derive(Debug, Default)]
pub(super) struct Choosing {
    pub open: bool,
    /// What the steps narrow; none is all there is.
    among: Option<Held>,
    steps: Kept,
    /// What the last of them chose: while that is still chosen, the steps hold.
    gave: Held,
    /// What a step would choose that the pointer is on.
    looked: Held,
    /// Whether their boxes are on the drawing.
    boxed: bool,
}

/// What the window shows.
#[derive(Clone, Debug, PartialEq)]
pub struct ChooseView {
    sifted: Sifted,
    /// It narrows what the hand had chosen, not all there is.
    chosen: bool,
    solids: bool,
    /// How many more lie on locked layers that say what every step wants.
    locked: usize,
    /// The one thing that is chosen, and what a person calls it: the steps can be read off it.
    one: Option<(String, String)>,
}

impl Pad {
    fn show_choose(&mut self) {
        self.choosing.open = !self.choosing.open;
        self.choosing.looked = Held::default();
        self.changed.chrome = true;
    }

    pub(super) fn at_hand(&self) -> Held {
        Held { items: self.shown_things(), solids: self.lit() }
    }

    /// The steps that still hold, and what they narrow.
    fn narrowing(&self) -> (Option<Held>, Kept) {
        let now = self.at_hand();
        if now == self.choosing.gave {
            return (self.choosing.among.clone(), self.choosing.steps.clone());
        }
        // One thing alone is nothing to narrow.
        let several = now.len() > 1;
        (several.then_some(now), Kept::default())
    }

    /// What there is to choose from, and what of it lies on locked layers.
    fn among<'a>(&'a self, held: Option<&Held>) -> (Vec<Thing<'a>>, Vec<Thing<'a>>) {
        // All there is, is what the view in hand works on; what is held may be both.
        let (solids, items) =
            held.map_or((self.in_space, !self.in_space), |h| (!h.solids.is_empty(), !h.items.is_empty()));
        let mut all = self.in_reach(solids, items);
        if let Some(held) = held {
            all.retain(|t| match t {
                Thing::Item(item) => held.items.iter().any(|id| id.0 == item.meta.id),
                Thing::Solid(part, place) => {
                    held.solids.iter().any(|s| s.part.0 == part.meta.id && s.place.is_none_or(|p| p == place.id.0))
                }
            });
        }
        all.into_iter().partition(|t| !t.locked(&self.book))
    }

    /// The solids, the lines of the open sheet, or both.
    fn in_reach(&self, solids: bool, items: bool) -> Vec<Thing<'_>> {
        let mut all = if solids { sift::solids(&self.book) } else { Vec::new() };
        if let Some(sheet) = self.book.sheet(&self.sheet).filter(|_| items) {
            all.extend(sift::on(&self.book, sheet));
        }
        all
    }

    /// All that could be chosen and is as what is chosen, by what this command asks.
    pub(super) fn alike(&self, row: &CommandSpec) -> Held {
        let now = self.at_hand();
        let (free, locked) = self.among(Some(&now));
        let all = self.in_reach(!now.solids.is_empty(), !now.items.is_empty());
        let all = all.into_iter().filter(|t| !t.locked(&self.book)).collect();
        held(sift::alike(&self.book, all, &[free, locked].concat(), by(row)).into_iter())
    }

    fn choose_alike(&mut self, row: &CommandSpec) {
        if self.at_hand().len() == 0 {
            return self.refuse("Choose something first: this adds all that is like it".into());
        }
        let gives = self.alike(row);
        if gives.len() == 0 {
            return self.refuse(format!("What is chosen says no {}", by(row)[0]));
        }
        let n = gives.len();
        match self.gets(gives) {
            Ok(()) => self.report(format!("{n} chosen")),
            Err(why) => self.refuse(why.to_string()),
        }
    }

    /// What the steps leave of it.
    fn gives(&self, among: Option<&Held>, steps: &Kept) -> Held {
        held(sift::left(&self.book, self.among(among).0, steps).into_iter())
    }

    /// Lights what `steps` would choose; without any nothing is lit.
    pub(super) fn preview(&mut self, steps: Option<Asked>) {
        let gives = |asked: Asked| {
            let among = self.narrowing().0;
            Some(self.gives(among.as_ref(), &self.steps_of(&asked, among.as_ref()).ok()?))
        };
        self.light(steps.and_then(gives).unwrap_or_default());
    }

    /// What is asked for, as steps among what there is.
    fn steps_of(&self, asked: &Asked, among: Option<&Held>) -> Result<Kept, PadError> {
        asked.of(&self.book, &self.among(among).0).map_err(PadError::Question)
    }

    /// The one thing that is chosen, by its id and by what a person calls it.
    fn one(&self) -> Option<(String, String)> {
        match self.at_hand() {
            Held { items, solids } if solids.is_empty() && items.len() == 1 => {
                let item = self.book.sheet(&self.sheet)?.item(&items[0])?;
                Some((item.meta.id.clone(), chosen::kind(item).to_owned()))
            }
            Held { items, solids } if items.is_empty() && solids.len() == 1 => {
                let name = chosen::solid_kind(&self.book, &solids[0].part, solids[0].place.map(PlaceId))?;
                Some((solids[0].part.0.clone(), name.to_owned()))
            }
            _ => None,
        }
    }

    /// Lights all that lies on these layers, or nothing.
    pub(super) fn light_on(&mut self, layers: &[String]) {
        self.light(self.lies_on(layers));
    }

    fn light(&mut self, looked: Held) {
        if looked != self.choosing.looked {
            self.choosing.looked = looked;
            self.changed.chrome = true;
        }
    }

    /// The boxes of the items that are lit, over the draft; or, where some were, none.
    pub(super) fn show_looked(&mut self) {
        let boxed = !self.choosing.looked.items.is_empty();
        if !std::mem::replace(&mut self.choosing.boxed, boxed) && !boxed {
            return;
        }
        let mut segs = Vec::new();
        for id in &self.choosing.looked.items {
            if let Some(item) = self.book.sheet(&self.sheet).and_then(|s| s.item(id))
                && let Some(b) = self.cache.get(&self.book, &self.sheet, item).extent()
            {
                let ring = b.ring();
                segs.extend((0..4).map(|i| [ring[i], ring[(i + 1) % 4]]));
            }
        }
        let geom = Geom::Lines { segs, width: 1.5 / self.view.px_per_unit };
        self.scene.window(&self.sheet, boxed.then_some(Part { geom, colour: SELECT }));
    }

    /// Chooses what is left after `steps`; without a step what they started from.
    pub(super) fn sift(&mut self, asked: &Asked) -> Result<(), PadError> {
        let (among, _) = self.narrowing();
        let steps = self.steps_of(asked, among.as_ref())?;
        let chooses = among.is_some() || !steps.0.is_empty();
        let gives = if chooses { self.gives(among.as_ref(), &steps) } else { Held::default() };
        self.gets(gives)?;
        self.choosing =
            Choosing { open: self.choosing.open, among, steps, gave: self.at_hand(), ..Choosing::default() };
        Ok(())
    }

    /// Has these chosen, in what is worked on.
    fn gets(&mut self, gives: Held) -> Result<(), PadError> {
        // A command that asks what it works on is given it; any other tool gives way.
        if !self.gathering && self.entry.cmd != REST {
            self.pick(REST.id)?;
        }
        self.hold(Things { items: gives.items, ..solid_things(gives.solids) });
        self.changed.chrome = true;
        Ok(())
    }

    /// Chooses all there is that a click could choose.
    fn choose_all(&mut self) {
        let gives = held(self.among(None).0.into_iter());
        if gives.len() == 0 {
            return self.refuse("There is nothing to choose here".into());
        }
        if self.gathering && !gives.solids.is_empty() {
            return self.pick_solids(gives.solids, By::default());
        }
        if let Err(why) = self.gets(gives) {
            self.refuse(why.to_string());
        }
    }

    /// Chooses all that lies on these layers, whatever was chosen before.
    pub(super) fn choose_on(&mut self, layers: &[String]) -> Result<(), PadError> {
        let gives = self.lies_on(layers);
        if gives.len() == 0 {
            self.refuse("Nothing that can be chosen lies there on this drawing".into());
        }
        self.gets(gives)
    }

    /// Opens a solid (ON1): from 3D it goes to 2D, to the sheet its outline lies on, with that outline chosen. A sheet that holds
    /// only outlines comes with all of it in sight.
    pub(super) fn open_outline(&mut self, part: String) -> Result<(), PadError> {
        let id = PartId(part);
        let part = self.book.part(&id).filter(|p| !p.meta.deleted);
        let def = &part.ok_or(PadError::Invalid("no solid of the project has this id"))?.def;
        let (of, outline) = (def.of.clone(), def.outline.clone());
        self.live_sheet(&of.0)?;
        self.put_down();
        self.in_space = false;
        self.turn_to(of);
        if !self.on_a_drawing() {
            self.open_view();
            self.changed.view = true;
        }
        let locked = |i: &Item| self.book.locked(i);
        if self.book.sheet(&self.sheet).and_then(|s| s.item(&outline)).is_none_or(locked) {
            self.refuse("Its outline lies on a locked layer".into());
            return Ok(());
        }
        self.gets(Held { items: vec![outline], solids: Vec::new() })
    }

    /// What a hand can take of these layers, in what is worked on.
    fn lies_on(&self, layers: &[String]) -> Held {
        let on = |t: &Thing| t.layer(&self.book).is_some_and(|l| layers.contains(&l.meta.id));
        held(self.among(None).0.into_iter().filter(on))
    }

    /// The solids that are lit, for 3D to show: those of the lit material, or those the chooser lights.
    pub(super) fn looked(&self) -> Vec<Solid> {
        self.solids_of_lit().unwrap_or_else(|| self.choosing.looked.solids.clone())
    }

    pub(super) fn choose_view(&self) -> Option<ChooseView> {
        if !self.choosing.open {
            return None;
        }
        let (among, steps) = self.narrowing();
        let solids = self.in_space;
        let (free, held) = self.among(among.as_ref());
        let locked = sift::left(&self.book, held, &steps).len();
        let sifted = Sifted::of(&self.book, free, &steps);
        let one = steps.0.is_empty().then(|| self.one()).flatten();
        Some(ChooseView { sifted, chosen: among.is_some(), solids, locked, one })
    }
}

impl ToJson for ChooseView {
    fn write(&self, out: &mut Out) {
        let mut o = out.obj();
        self.sifted.fields(&mut o);
        o.field("chosen", &self.chosen).field("solids", &self.solids);
        o.field("locked", &self.locked);
        if let Some((id, said)) = &self.one {
            o.field("one", id).field("like", said);
        }
    }
}
