//! A drawing read from another program's file ([`super::read`]), before it is a figure: also as text, so that one module
//! of the page can read the file and another make the figure.

use crate::Vec2;
use crate::hit::{Bounds, path_bounds};
use crate::json::{Error, Fields, FromJson, Out, ToJson, Value};
use crate::keyed::Keyed;
use crate::model::{Body, Place};
use crate::pen::{Colour, Dash, Opacity};

/// What a file's model holds that a figure can.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawing {
    /// In the file's order.
    pub items: Vec<Drawn>,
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

/// One thing read.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawn {
    pub body: Body,
    pub place: Place,
    pub dash: Dash,
    /// A solid area's own colour and what it lets through; `None` is the ink of whoever takes it in.
    pub colour: Option<Colour>,
    pub opacity: Opacity,
}

impl ToJson for Drawing {
    fn write(&self, out: &mut Out) {
        out.obj()
            .field("unit", &self.unit)
            .field("moved", &self.moved)
            .field("unread", &Counts(&self.unread))
            .field("changed", &Counts(&self.changed))
            .field("items", &self.items);
    }
}

impl FromJson for Drawing {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Drawing {
            unit: f.req("unit")?,
            moved: f.req("moved")?,
            unread: counts(f.need("unread")?)?,
            changed: counts(f.need("changed")?)?,
            items: f.req("items")?,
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
        out.obj()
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
            dash: f.or("dash", Dash::Solid)?,
            colour: f.opt("colour")?,
            opacity: f.or("opacity", Opacity::FULL)?,
        })
    }
}
