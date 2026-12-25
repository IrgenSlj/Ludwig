//! Layers (V113): one table for the project. A layer says what lies on it, how that is drawn and whether it shows. An
//! item names its layer and is drawn with the layer's look, but for what is its own ([`Book::pen`]).

use crate::edit::EditError;
use crate::json::{Error, Fields, FromJson, Obj, Out, ToJson, Value, names};
use crate::media;
use crate::model::{Body, Book, Item, Meta};
use crate::pen::{Colour, Dash, Medium, Pen, Size};
use crate::placed::PAPER;
use crate::prints::Print;
use std::borrow::Cow;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LayerId(pub String);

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
    /// Shown, but its items do not change.
    pub locked: bool,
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

impl Layer {
    pub fn id(&self) -> LayerId {
        LayerId(self.meta.id.clone())
    }
}

impl LayerDef {
    /// The line weights of drawing practice, in hundredths of a mm.
    pub const WEIGHTS: [u32; 8] = [13, 18, 25, 35, 50, 70, 100, 140];

    /// The weights there are to choose from: those, and more of what an exchanged drawing can say. Any other is typed.
    pub const OFFERED: [u32; 15] = [9, 13, 18, 25, 30, 35, 40, 50, 60, 70, 80, 100, 120, 140, 200];

    /// The weight of a line that states none.
    pub const USUAL: u32 = 25;

    /// A layer that says nothing of itself yet: a fine solid line in the medium's colour.
    pub fn new(name: String) -> Self {
        Self { name, kind: None, weight: Self::USUAL, dash: Dash::Solid, colour: None, hidden: false, locked: false }
    }

    /// The heaviest line a layer gives, in hundredths of a mm: the heaviest an exchanged drawing can say.
    pub const HEAVIEST: u32 = 211;

    pub(crate) fn check(&self) -> Result<(), EditError> {
        if self.name.trim().is_empty() {
            return Err(EditError::Invalid("a layer needs a name"));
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
            .field_if(self.locked, "locked", &self.locked);
    }

    /// The size of a nib of `medium` that draws a line of this weight, as near as a nib goes.
    pub(crate) fn size(&self, medium: Medium) -> Size {
        let factor = f64::from(self.weight) / 100.0 / (media::of(medium).nib_px() * PAPER);
        let [least, .., most] = Size::LADDER;
        Size::new(factor).unwrap_or(if factor < 1.0 { least } else { most })
    }

    /// What of `pen` is an item's own on this layer: what the layer would draw otherwise.
    pub(crate) fn own(&self, body: &Body, pen: Pen) -> Own {
        let look = self.onto(pen, ruled(body), Own::default());
        Own { weight: look.size != pen.size, dash: look.dash != pen.dash, colour: look.colour != pen.colour }
    }

    /// `pen` with this look, but for what is an item's `own`. A weight and a dash are a `ruled` line's alone.
    pub fn onto(&self, mut pen: Pen, ruled: bool, own: Own) -> Pen {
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

/// The lightest line this pen draws, in hundredths of a mm.
pub fn lightest(pen: Pen) -> u32 {
    weight(Pen { size: Size::LADDER[0], ..pen })
}

/// A line weight as it is read: `0.35 mm`.
pub fn mm(weight: u32) -> String {
    format!("{}.{:02} mm", weight / 100, weight % 100)
}

/// Whether an item is a line that a layer gives its weight and dash: ink has the hand's, a hatch and letters their own.
pub(crate) fn ruled(body: &Body) -> bool {
    matches!(body, Body::Path(_) | Body::Line(_))
}

impl Book {
    /// The live layers, in the order they were made.
    pub fn live_layers(&self) -> impl Iterator<Item = &Layer> {
        self.layers.iter().filter(|l| !l.meta.deleted)
    }

    pub fn layer(&self, id: &LayerId) -> Option<&Layer> {
        self.layers.iter().find(|l| l.meta.id == id.0)
    }

    /// The live layer of that name, whatever its case, `but` one: a drawing's file names its layers, and so does a call.
    pub fn layer_named(&self, name: &str, but: Option<&LayerId>) -> Option<&Layer> {
        let name = name.trim();
        self.live_layers().find(|l| l.def.name.eq_ignore_ascii_case(name) && but.is_none_or(|b| b.0 != l.meta.id))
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

    /// The item as it is drawn, its pen the one [`Book::pen`] gives, in the colours of the look it prints in.
    pub(crate) fn dressed<'a>(&self, item: &'a Item, print: Option<&Print>) -> Cow<'a, Item> {
        if self.under(item).is_none() && print.is_none() {
            return Cow::Borrowed(item);
        }
        let mut item = item.clone();
        item.draw_with(self.pen(&item));
        if let Some(print) = print {
            print.dress(self, &mut item);
        }
        Cow::Owned(item)
    }

    /// Whether an item's layer hides it where it is drawn.
    pub fn hides(&self, item: &Item) -> bool {
        self.layer_of(item).is_some_and(|l| l.def.hidden)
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
        self.def.fields(out.obj().field("meta", &self.meta));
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
            locked: f.or("locked", false)?,
        })
    }
}
