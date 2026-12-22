//! A drawing read from another program's file ([`super::read`]), before it is a figure: also as text, so that one module
//! of the page can read the file and another make the figure.

use crate::Vec2;
use crate::hit::{Bounds, path_bounds};
use crate::json::{Error, Fields, FromJson, Out, ToJson, Value};
use crate::keyed::Keyed;
use crate::layer::LayerDef;
use crate::model::{Body, Place};
use crate::pen::{Colour, Dash, Opacity};

/// What a file's model holds that a figure can.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawing {
    /// In the file's order.
    pub items: Vec<Drawn>,
    /// The layers they lie on, in the order they are met.
    pub layers: Vec<LayerDef>,
    /// The colours whose lines state no weight: many an office keeps that in a table outside the file.
    pub asks: Vec<Ask>,
    /// What else there is to tell, in words.
    pub notes: Vec<String>,
    /// What is not read, by its kind and why, and how many.
    pub unread: Keyed<String, usize>,
    /// What is read and changed, the same way.
    pub changed: Keyed<String, usize>,
    /// Millimetres to a unit of the file.
    pub unit: f64,
    /// Taken off every coordinate, in mm.
    pub moved: Vec2,
}

impl Drawing {
    /// How wide and high its lines are, in mm; `None` when it has none.
    pub fn size(&self) -> Option<Vec2> {
        let bounds =
            |item: &Drawn| if let Body::Path(p) = &item.body { path_bounds(&p.path, item.place) } else { None };
        Bounds::of(self.items.iter().filter_map(bounds).flat_map(|b| [b.min, b.max])).map(|b| b.max - b.min)
    }
}

/// One thing read, with the look it has in the file.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawn {
    pub body: Body,
    pub place: Place,
    /// Its place among the drawing's layers.
    pub layer: usize,
    /// How wide its lines are on paper, in hundredths of a mm.
    pub weight: u32,
    pub dash: Dash,
    /// `None` is black or white, as the paper has it: our own ink.
    pub colour: Option<Colour>,
    pub opacity: Opacity,
    /// A part of a dimension's picture, whose arrows are drawn as its lines are.
    pub mark: bool,
}

/// A colour whose lines state no weight, how many, and the weight they are given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ask {
    pub colour: Option<Colour>,
    pub items: usize,
    pub weight: u32,
}

/// What a person or a program says of a file that does not say it itself, or says it wrong.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Answers {
    /// `mm`, `cm`, `m`, `in` or `ft`.
    pub unit: Option<String>,
    /// The weight of each colour's lines, where they state none.
    pub weights: Vec<(Option<Colour>, u32)>,
}

/// A colour as an answer names it: `"#rrggbb"`, or `"medium"` for black.
struct Named(Option<Colour>);

impl FromJson for Named {
    fn read(v: &Value) -> Result<Self, Error> {
        if String::read(v)? == "medium" { Ok(Self(None)) } else { Colour::read(v).map(|c| Self(Some(c))) }
    }
}

/// `{"unit": "cm", "weights": [{"colour": "#ff0000", "weight": 35}]}`, either left out.
impl FromJson for Answers {
    fn read(v: &Value) -> Result<Self, Error> {
        struct One(Option<Colour>, u32);
        impl FromJson for One {
            fn read(v: &Value) -> Result<Self, Error> {
                let f = Fields::of(v)?;
                let weight = f.req("weight")?;
                if !(1..=LayerDef::HEAVIEST).contains(&weight) {
                    return Err(Error::new("a line weight is from 1 to 211 hundredths of a mm"));
                }
                Ok(One(f.req::<Named>("colour")?.0, weight))
            }
        }
        let f = Fields::of(v)?;
        let weights = f.or("weights", Vec::<One>::new())?.into_iter().map(|one| (one.0, one.1)).collect();
        Ok(Answers { unit: f.opt("unit")?, weights })
    }
}

impl ToJson for Ask {
    fn write(&self, out: &mut Out) {
        let mut o = out.obj();
        match self.colour {
            Some(colour) => o.field("colour", &colour),
            None => o.field("colour", &"medium"),
        };
        o.field("items", &self.items).field("weight", &self.weight);
    }
}

impl FromJson for Ask {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let items: u32 = f.req("items")?;
        Ok(Ask { colour: f.req::<Named>("colour")?.0, items: items as usize, weight: f.req("weight")? })
    }
}

impl ToJson for Drawing {
    fn write(&self, out: &mut Out) {
        out.obj()
            .field("unit", &self.unit)
            .field("moved", &self.moved)
            .field("unread", &Counts(&self.unread))
            .field("changed", &Counts(&self.changed))
            .field("layers", &self.layers)
            .field("asks", &self.asks)
            .field("notes", &self.notes)
            .field("items", &self.items);
    }
}

impl FromJson for Drawing {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let (unit, moved) = (f.req("unit")?, f.req("moved")?);
        let items: Vec<Drawn> = f.req("items")?;
        let layers: Vec<LayerDef> = f.req("layers")?;
        if items.iter().any(|i| i.layer >= layers.len()) {
            return Err(Error::new("an item on a layer that is not there"));
        }
        Ok(Drawing {
            layers,
            asks: f.req("asks")?,
            notes: f.req("notes")?,
            unit,
            moved,
            unread: counts(f.need("unread")?)?,
            changed: counts(f.need("changed")?)?,
            items,
        })
    }
}

/// Counts by their names, in their order.
struct Counts<'a>(&'a Keyed<String, usize>);

impl ToJson for Counts<'_> {
    fn write(&self, out: &mut Out) {
        let mut all = out.obj();
        for (what, n) in self.0.iter() {
            all.field(what, n);
        }
    }
}

fn counts(v: &Value) -> Result<Keyed<String, usize>, Error> {
    let Value::Obj(all) = v else { return Err(Error::expected("an object", v)) };
    let mut out = Keyed::new();
    for (what, n) in all {
        out.insert(what.clone(), u32::read(n).map_err(|e| e.in_field(what))? as usize);
    }
    Ok(out)
}

impl ToJson for Drawn {
    fn write(&self, out: &mut Out) {
        let layer = self.layer as u32;
        out.obj()
            .field("layer", &layer)
            .field("weight", &self.weight)
            .field_if(self.mark, "mark", &self.mark)
            .field_if(!self.dash.is_solid(), "dash", &self.dash)
            .field_if(self.colour.is_some(), "colour", &self.colour)
            .field_if(self.opacity != Opacity::FULL, "opacity", &self.opacity)
            .field_if(!self.place.is_identity(), "place", &self.place)
            .field("body", &self.body);
    }
}

impl FromJson for Drawn {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Drawn {
            body: f.req("body")?,
            place: f.or("place", Place::IDENTITY)?,
            layer: f.req::<u32>("layer")? as usize,
            weight: f.req("weight")?,
            mark: f.or("mark", false)?,
            dash: f.or("dash", Dash::Solid)?,
            colour: f.opt("colour")?,
            opacity: f.or("opacity", Opacity::FULL)?,
        })
    }
}
