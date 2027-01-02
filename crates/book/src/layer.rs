//! Layers (V113): one table for the project. A layer says what lies on it, how that is drawn and whether it shows. An
//! item names its layer and is drawn with the layer's look, but for what is its own ([`Book::pen`]). A sketch has layers of
//! its own (2.7): they show, hide and lock what lies on them and give it no look, as each mark has the pen it was drawn with.

use crate::about::Role;
pub use crate::ids::LayerId;
use crate::json::{Error, Fields, FromJson, Obj, Out, ToJson, Value, names};
use crate::media;
use crate::model::{Body, Book, Item, ItemId, Meta, SheetId};
use crate::off::{Before, LeftOut, Mark, Off};
use crate::pen::{Colour, Dash, Medium, Pen, Size};
use crate::placed::{self, PAPER};
use crate::prints::Print;
use crate::refused::EditError;
use std::borrow::Cow;

/// What lies on a layer, for the tools and calls that look for one by it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Wall,
    Door,
    Window,
    Stair,
    Structure,
    Furniture,
    Site,
    Axis,
    Dimension,
    Text,
    Hatch,
}

names!(Kind {
    Wall: "wall",
    Door: "door",
    Window: "window",
    Stair: "stair",
    Structure: "structure",
    Furniture: "furniture",
    Site: "site",
    Axis: "axis",
    Dimension: "dimension",
    Text: "text",
    Hatch: "hatch",
});

/// What of its look an item has of its own, not its layer's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Own {
    pub weight: bool,
    pub dash: bool,
    pub colour: bool,
}

/// What a layer is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LayerDef {
    pub name: String,
    pub kind: Option<Kind>,
    /// How wide its lines are on paper, in hundredths of a mm.
    pub weight: u32,
    pub dash: Dash,
    /// `None` is each medium's own.
    pub colour: Option<Colour>,
    /// Not shown where it is drawn. A placed view keeps its own list of what it leaves out.
    pub hidden: bool,
    /// Drawn thin, as a guide: a hand goes past it. A page prints it as it is.
    pub faded: bool,
    /// Shown, but its items do not change.
    pub locked: bool,
    /// How it was before layers were set alone ([`crate::off`]).
    pub was: Vec<Before>,
    /// The system it is listed under, by the name a person gave it; a system is there while a layer is in it.
    pub system: Option<String>,
    /// The sketch it belongs to and goes with; `None` is a layer of the project.
    pub of: Option<SheetId>,
}

/// A layer, versioned as a sheet or an item is.
#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub meta: Meta,
    pub def: LayerDef,
}

/// The layer an item lies on, and what of its look is the item's own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layered {
    pub layer: LayerId,
    pub own: Own,
}

/// A pen and the layer its marks go on.
#[derive(Clone, Debug, PartialEq)]
pub struct Ink {
    pub pen: Pen,
    pub layer: Option<LayerId>,
}

/// The systems that every project has from the start, also while nothing is in them (V368). A file says only what its layers are in.
pub const SYSTEMS: [&str; 4] = ["Structure", "Facade", "Interior", "Services"];

/// The system a part of this kind is of, where that is clear.
fn system_of(role: Role) -> Option<&'static str> {
    Some(match role {
        Role::Wall
        | Role::Slab
        | Role::Roof
        | Role::Column
        | Role::Beam
        | Role::Stair
        | Role::Plate
        | Role::Fastener => "Structure",
        Role::Window | Role::Shading => "Facade",
        Role::Door | Role::Railing | Role::Covering | Role::Furniture => "Interior",
        Role::Sanitary | Role::Machine => "Services",
        Role::Ground | Role::Water | Role::Plant => "Site",
        Role::Opening => return None,
    })
}

/// What is left out of a list of hidden layers once these are hidden too, or shown.
pub fn leaving(without: &[LayerId], layers: &[LayerId], out: bool) -> Vec<LayerId> {
    let rest = without.iter().filter(|l| !layers.contains(l));
    rest.chain(layers.iter().filter(|_| out)).cloned().collect()
}

/// How things are drawn on a sheet: the look it prints in, and what it hides. By default as drawn, as in 3D.
#[derive(Clone, Copy, Debug, Default)]
pub struct DrawnOn<'a> {
    pub print: Option<&'a Print>,
    pub left: LeftOut<'a>,
}

impl Layer {
    pub fn id(&self) -> LayerId {
        LayerId(self.meta.id.clone())
    }

    /// Why nothing is drawn on it in a drawing that leaves this out, if so.
    pub fn closed(&self, left: LeftOut) -> Option<String> {
        let here = left.layer(self);
        // Hidden in the model, it may yet show in a drawing that hides for itself.
        let def = LayerDef { hidden: self.def.hidden && here, ..self.def.clone() };
        def.closed().or_else(|| here.then(|| format!("{} is hidden in this drawing", self.def.name)))
    }

    /// Whether it is one of `layers`.
    pub fn is_in(&self, layers: &[LayerId]) -> bool {
        layers.iter().any(|l| l.0 == self.meta.id)
    }
}

impl LayerDef {
    /// Why nothing is drawn on it, if so.
    pub fn closed(&self) -> Option<String> {
        match (self.hidden, self.faded, self.locked) {
            (true, ..) => Some(format!("{} is hidden", self.name)),
            (_, true, _) => Some(format!("{} is faded", self.name)),
            (.., true) => Some(format!("{} is locked", self.name)),
            _ => None,
        }
    }

    /// The line weights of drawing practice, in hundredths of a mm.
    pub const WEIGHTS: [u32; 8] = [13, 18, 25, 35, 50, 70, 100, 140];

    /// The weights there are to choose from: those, and more of what an exchanged drawing can say. Any other is typed.
    pub const OFFERED: [u32; 15] = [9, 13, 18, 25, 30, 35, 40, 50, 60, 70, 80, 100, 120, 140, 200];

    /// The weight of a line that states none.
    pub const USUAL: u32 = 25;

    /// A layer that says nothing of itself yet: a fine solid line in the medium's colour.
    pub fn new(name: String) -> Self {
        Self {
            name,
            kind: None,
            weight: Self::USUAL,
            dash: Dash::Solid,
            colour: None,
            hidden: false,
            faded: false,
            locked: false,
            was: Vec::new(),
            system: None,
            of: None,
        }
    }

    /// The heaviest line a layer gives, in hundredths of a mm: the heaviest an exchanged drawing can say.
    pub const HEAVIEST: u32 = 211;

    pub(crate) fn check(&self) -> Result<(), EditError> {
        if self.name.trim().is_empty() {
            return Err(EditError::Invalid("a layer needs a name"));
        }
        if self.system.as_ref().is_some_and(|s| s.trim().is_empty()) {
            return Err(EditError::Invalid("a system needs a name"));
        }
        if !(1..=Self::HEAVIEST).contains(&self.weight) {
            return Err(EditError::Invalid("a layer's line weight is from 0.01 to 2.11 mm"));
        }
        Ok(())
    }

    /// Its fields as a book and a list write them: what is as it was made is left out.
    pub(crate) fn fields(&self, o: &mut Obj<'_>) {
        o.field("name", &self.name)
            .field_if(self.kind.is_some(), "kind", &self.kind)
            .field("weight", &self.weight)
            .field_if(!self.dash.is_solid(), "dash", &self.dash)
            .field_if(self.colour.is_some(), "colour", &self.colour)
            .field_if(self.hidden, "hidden", &self.hidden)
            .field_if(self.faded, "faded", &self.faded)
            .field_if(self.locked, "locked", &self.locked)
            .field_if(self.system.is_some(), "system", &self.system)
            .field_if(self.of.is_some(), "of", &self.of.as_ref().map(|s| &s.0));
    }

    /// What is hidden, faint or locked of it.
    pub fn mark(&self) -> Mark {
        let Self { hidden, faded, locked, .. } = *self;
        Mark { off: Off { hidden, faded, locked }, was: self.was.clone() }
    }

    pub fn marked(self, Mark { off: Off { hidden, faded, locked }, was }: Mark) -> Self {
        Self { hidden, faded, locked, was, ..self }
    }

    /// Whether a hand goes past what lies on it: it is hidden, or faded.
    pub fn passed(&self) -> bool {
        self.hidden || self.faded
    }

    /// The size of a nib of `medium` that draws a line of this weight, as near as a nib goes.
    pub(crate) fn size(&self, medium: Medium) -> Size {
        let [least, .., most] = Size::LADDER;
        size(self.weight, medium).unwrap_or(if self.weight < reach(medium)[1] { least } else { most })
    }

    /// What of `pen` is an item's own on this layer: what the layer would draw otherwise.
    pub(crate) fn own(&self, body: &Body, pen: Pen) -> Own {
        let look = self.onto(pen, ruled(body), Own::default());
        Own { weight: look.size != pen.size, dash: look.dash != pen.dash, colour: look.colour != pen.colour }
    }

    /// `pen` with this look, but for what is an item's `own`; a sketch's layer has none to give. A weight and a dash are a `ruled` line's alone.
    pub fn onto(&self, mut pen: Pen, ruled: bool, own: Own) -> Pen {
        if self.of.is_some() {
            return pen;
        }
        if ruled {
            if !own.weight {
                pen.size = self.size(pen.medium);
            }
            if !own.dash {
                pen.dash = self.dash;
            }
        }
        if !own.colour {
            pen.colour = self.colour;
        }
        pen
    }
}

/// How wide a line of this pen is on paper, in hundredths of a mm, as a layer says it.
pub fn weight(pen: Pen) -> u32 {
    let mm = pen.size.factor() * media::of(pen.medium).nib_px() * PAPER;
    ((mm * 100.0).round() as u32).clamp(1, LayerDef::HEAVIEST)
}

/// The size at which a line of `medium` is this wide on paper, in hundredths of a mm; `None` past what it draws.
pub fn size(weight: u32, medium: Medium) -> Option<Size> {
    Size::new(f64::from(weight) / 100.0 / (media::of(medium).nib_px() * PAPER))
}

/// The lightest and the heaviest line of `medium` on paper, in hundredths of a mm.
pub fn reach(medium: Medium) -> [u32; 2] {
    let [least, .., most] = Size::LADDER;
    [least, most].map(|size| (size.factor() * media::of(medium).nib_px() * PAPER * 100.0).round() as u32)
}

/// The lightest line this pen draws, in hundredths of a mm.
pub fn lightest(pen: Pen) -> u32 {
    weight(Pen { size: Size::LADDER[0], ..pen })
}

/// A line weight as it is read: `0.35 mm`.
pub fn mm(weight: u32) -> String {
    format!("{}.{:02} mm", weight / 100, weight % 100)
}

/// Whether an item is a line that a layer gives its weight and dash: ink has the hand's, a hatch and letters their own.
pub fn ruled(body: &Body) -> bool {
    matches!(body, Body::Path(_) | Body::Line(_))
}

impl Book {
    /// The live layers of the project, in the order they were made; a sketch's own are [`Book::layers_of`].
    pub fn live_layers(&self) -> impl Iterator<Item = &Layer> {
        self.layers.iter().filter(|l| !l.meta.deleted && l.def.of.is_none())
    }

    /// The systems of the project: those from the start, as the project writes them, then its own in the order they were made.
    pub fn systems(&self) -> Vec<&str> {
        let held = || self.live_layers().filter_map(|l| l.def.system.as_deref());
        let like = |name: &'static str| held().find(|s| s.eq_ignore_ascii_case(name)).unwrap_or(name);
        let mut all: Vec<&str> = SYSTEMS.map(like).to_vec();
        for s in held() {
            if !all.contains(&s) {
                all.push(s);
            }
        }
        all
    }

    /// The system that a layer made for a part of this kind goes in; a person can change it.
    pub fn system_for(&self, role: Option<Role>) -> Option<String> {
        let name = system_of(role?)?;
        self.systems().into_iter().find(|s| s.eq_ignore_ascii_case(name)).map(str::to_owned)
    }

    /// The live layers that belong to `sketch`, in the order they were made.
    pub fn layers_of<'a>(&'a self, sketch: &'a SheetId) -> impl Iterator<Item = &'a Layer> {
        self.layers.iter().filter(move |l| !l.meta.deleted && l.def.of.as_ref() == Some(sketch))
    }

    pub fn layer(&self, id: &LayerId) -> Option<&Layer> {
        self.layers.iter().find(|l| l.meta.id == id.0)
    }

    /// The project's live layer of that name, whatever its case, `but` one: a drawing's file names its layers.
    pub fn layer_named(&self, name: &str, but: Option<&LayerId>) -> Option<&Layer> {
        self.layer_called(None, name, but)
    }

    /// The same of the layers of a sketch, `of`, or of the project, as a call names them. A sketch's background is called as the
    /// sketch, and gives way to a layer that was given that name.
    pub fn layer_called(&self, of: Option<&SheetId>, name: &str, but: Option<&LayerId>) -> Option<&Layer> {
        let name = name.trim();
        let called = |l: &&Layer| {
            !l.meta.deleted && l.def.of.as_ref() == of && l.def.name.eq_ignore_ascii_case(name) && but != Some(&l.id())
        };
        let mut all = self.layers.iter().filter(called);
        let first = all.next()?;
        let behind = of.is_some() && first.def.system.as_deref() == Some(placed::BEHIND);
        Some(all.next().filter(|_| behind).unwrap_or(first))
    }

    /// The record of the layer an item lies on, a deleted one's too: its items keep the look it had.
    pub(crate) fn under(&self, item: &Item) -> Option<&Layer> {
        self.layer(&item.on.as_ref()?.layer)
    }

    /// The live layer an item lies on.
    pub fn layer_of(&self, item: &Item) -> Option<&Layer> {
        self.under(item).filter(|l| !l.meta.deleted)
    }

    /// How an item is drawn: with its layer's look, but for what is its own.
    pub fn pen(&self, item: &Item) -> Pen {
        match (self.under(item), &item.on) {
            (Some(layer), Some(on)) => layer.def.onto(item.pen(), ruled(&item.body), on.own),
            _ => item.pen(),
        }
    }

    /// What a mark made from `item` is drawn with, and the layer it goes on.
    pub fn ink(&self, item: &Item) -> Ink {
        Ink { pen: self.pen(item), layer: self.layer_of(item).map(Layer::id) }
    }

    /// How things are drawn on a sheet.
    pub fn drawn_on(&self, sheet: &SheetId) -> DrawnOn<'_> {
        let left = self.sheet(sheet).map_or(LeftOut::default(), |s| s.head.left_out());
        DrawnOn { print: self.print_on(sheet), left }
    }

    /// The item as it is drawn there, its pen the one [`Book::pen`] gives, in the colours of the look it prints in. A block leaves
    /// out what its drawing hides.
    pub(crate) fn dressed<'a>(&self, item: &'a Item, on: DrawnOn) -> Cow<'a, Item> {
        let less = (on.left.apart || !on.left.layers.is_empty()) && matches!(&item.body, Body::View(view) if view.copy);
        if self.under(item).is_none() && on.print.is_none() && !less {
            return Cow::Borrowed(item);
        }
        let mut item = item.clone();
        item.draw_with(self.pen(&item));
        if let Some(print) = on.print {
            print.dress(self, &mut item);
        }
        if let (true, Body::View(view)) = (less, &mut item.body) {
            view.without.extend_from_slice(on.left.layers);
            view.apart = on.left.apart;
        }
        Cow::Owned(item)
    }

    /// Whether an item is not there to see where this is left out, a drawing's own or nothing for 3D: its layer is, it is hidden by
    /// itself or with the solid that it is a line of, or a solid stands for it.
    pub fn hides(&self, left: LeftOut, item: &Item) -> bool {
        item.stood || item.mark.off.hidden || self.layer_of(item).is_some_and(|l| left.layer(l)) || left.line(item)
    }

    /// Whether an item's layer has it drawn thin, as a guide.
    pub fn fades(&self, item: &Item) -> bool {
        self.layer_of(item).is_some_and(|l| l.def.faded)
    }

    /// Whether a hand goes past an item there: it is not there to see, or its layer is faded.
    pub fn passes(&self, left: LeftOut, item: &Item) -> bool {
        self.hides(left, item) || self.fades(item)
    }

    /// Whether an item stays as it is: it is locked, or its layer is.
    pub fn locked(&self, item: &Item) -> bool {
        item.mark.off.locked || self.layer_of(item).is_some_and(|l| l.def.locked)
    }

    /// What lies on a layer, on every sheet, but for an outline whose solid was laid on another one and needs it still.
    pub fn lying_on(&self, id: &LayerId) -> Vec<(SheetId, ItemId)> {
        let needed = |sheet: &SheetId, item: &Item| {
            self.parts.iter().any(|p| {
                let of_it = p.def.of == *sheet && p.def.outline.0 == item.meta.id && !p.meta.deleted;
                of_it && p.def.places.iter().any(|at| p.on_layer(self, at).is_some_and(|l| l.id() != *id))
            })
        };
        let mut all = Vec::new();
        for sheet in self.sheets.iter().filter(|s| !s.head.meta.deleted) {
            let of = sheet.id();
            let on = sheet.own().filter(|i| i.on.as_ref().is_some_and(|on| on.layer == *id) && !needed(&of, i));
            all.extend(on.map(|i| (of.clone(), ItemId(i.meta.id.clone()))));
        }
        all
    }

    /// What of `pen` is an item's own when it is drawn with it: what its layer would draw otherwise.
    pub(crate) fn own(&self, item: &Item, pen: Pen) -> Own {
        self.under(item).map_or_else(Own::default, |l| l.def.own(&item.body, pen))
    }
}

/// `{"weight": true}`: what is not its own is left out.
impl ToJson for Own {
    fn write(&self, out: &mut Out) {
        out.obj().field_if(self.weight, "weight", &self.weight).field_if(self.dash, "dash", &self.dash).field_if(
            self.colour,
            "colour",
            &self.colour,
        );
    }
}

impl FromJson for Own {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Self { weight: f.or("weight", false)?, dash: f.or("dash", false)?, colour: f.or("colour", false)? })
    }
}

impl ToJson for Layer {
    fn write(&self, out: &mut Out) {
        let mut o = out.obj();
        self.def.fields(o.field("meta", &self.meta));
        // For the book alone: a list tells how they are now.
        o.field_if(!self.def.was.is_empty(), "was", &self.def.was);
    }
}

impl FromJson for Layer {
    fn read(v: &Value) -> Result<Self, Error> {
        Ok(Self { meta: Fields::of(v)?.req("meta")?, def: LayerDef::read(v)? })
    }
}

impl ToJson for LayerDef {
    fn write(&self, out: &mut Out) {
        self.fields(&mut out.obj());
    }
}

impl FromJson for LayerDef {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(LayerDef {
            name: f.req("name")?,
            kind: f.opt("kind")?,
            weight: f.req("weight")?,
            dash: f.or("dash", Dash::Solid)?,
            colour: f.opt("colour")?,
            hidden: f.or("hidden", false)?,
            faded: f.or("faded", false)?,
            locked: f.or("locked", false)?,
            was: f.or("was", Vec::new())?,
            system: f.opt("system")?,
            of: f.opt("of")?.map(SheetId),
        })
    }
}
