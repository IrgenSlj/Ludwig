//! What a part is and what is known of it (K2e, G2): a number, its role in the building, its material, its layer, and
//! properties by name. No solid is made of them. What a fact says is read by [`crate::facts`].

use crate::ids::LevelId;
use crate::json::{Error, Fields, FromJson, Obj, Out, ToJson, Value, names};
use crate::layer::LayerId;
use crate::matter::MadeOf;
use crate::measure::{self, Measure, plain};
use crate::model::Book;
use crate::pen::Colour;
use crate::refused::EditError;

/// What a part is in the building.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Wall,
    Slab,
    Roof,
    Column,
    Beam,
    Stair,
    Railing,
    Door,
    Window,
    Opening,
    Covering,
    Furniture,
    Ground,
    Water,
    /// A sheet of metal that joins or stiffens.
    Plate,
    /// A bolt, a screw, an anchor.
    Fastener,
    /// What keeps the sun off: a screen, a blade, a louvre.
    Shading,
    Plant,
    Sanitary,
    /// What heats, cools, pumps or cleans.
    Machine,
}

names!(Role {
    Wall: "wall",
    Slab: "slab",
    Roof: "roof",
    Column: "column",
    Beam: "beam",
    Stair: "stair",
    Railing: "railing",
    Door: "door",
    Window: "window",
    Opening: "opening",
    Covering: "covering",
    Furniture: "furniture",
    Ground: "ground",
    Water: "water",
    Plate: "plate",
    Fastener: "fastener",
    Shading: "shading",
    Plant: "plant",
    Sanitary: "sanitary",
    Machine: "machine",
});

/// What a property says.
#[derive(Clone, Debug, PartialEq)]
pub enum Said {
    Text(String),
    Number(f64),
    Measure(Measure),
    Yes(bool),
}

impl Said {
    /// What a text says as it is typed: yes and no, a number, a number with a unit, else its words; `None` for nothing.
    pub fn typed(text: &str) -> Option<Self> {
        let text = text.trim();
        match text {
            "" => None,
            _ if text.eq_ignore_ascii_case("yes") => Some(Said::Yes(true)),
            _ if text.eq_ignore_ascii_case("no") => Some(Said::Yes(false)),
            _ => measure::number(text)
                .map(Said::Number)
                .or_else(|| Measure::typed(text).map(Said::Measure))
                .or_else(|| Some(Said::Text(text.to_owned()))),
        }
    }

    /// As it is read, and could be typed again.
    pub fn shown(&self) -> String {
        match self {
            Said::Text(text) => text.clone(),
            Said::Number(n) => plain(*n),
            Said::Measure(m) => m.shown(),
            Said::Yes(yes) => if *yes { "yes" } else { "no" }.into(),
        }
    }

    /// Whether this is what was wanted: a measure in any unit, and words as they would be typed.
    pub fn means(&self, wanted: &Said) -> bool {
        match (self, wanted) {
            (Said::Measure(a), Said::Measure(b)) => a.same(b),
            (Said::Measure(_) | Said::Number(_) | Said::Yes(_), Said::Text(text)) => {
                Said::typed(text).is_some_and(|w| !matches!(w, Said::Text(_)) && self.means(&w))
            }
            _ => self == wanted,
        }
    }
}

/// Properties by name, in the order they were given.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Props(pub Vec<(String, Said)>);

/// What is said of a part, or of one of its places where that differs from its part.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct About {
    /// What it is known by on the drawings and in the lists, as "D-04".
    pub number: Option<String>,
    pub role: Option<Role>,
    /// A part keeps the type it was made from. All its places share that type.
    pub part_type: Option<crate::types::TypeId>,
    pub material: Option<MadeOf>,
    /// The layer it lies on where that is not its outline's.
    pub layer: Option<LayerId>,
    /// The level it stands on where that is not what its foot tells.
    pub level: Option<LevelId>,
    /// Let loose: it stays where a line of the grid or a level that it stands on moves (V236).
    pub loose: Option<bool>,
    /// What 3D paints it with where the view's look has no colours of its own (LOOK1).
    pub colour: Option<Colour>,
    pub props: Props,
}

impl About {
    /// Says the material `new` where it says `old`.
    pub(crate) fn put_for(&mut self, old: &MadeOf, new: &MadeOf) {
        if self.material.as_ref() == Some(old) {
            self.material = Some(new.clone());
        }
    }

    /// The same said of another thing: all but the number, which is one thing's own.
    pub fn of_a_copy(&self) -> Self {
        Self { number: None, ..self.clone() }
    }

    /// Lies on `layer` from now on; on its outline's with none.
    pub fn lay(&mut self, layer: Option<LayerId>) {
        self.layer = layer;
    }

    /// The same where it names no layer yet.
    pub fn lay_first(&mut self, layer: LayerId) {
        self.layer.get_or_insert(layer);
    }

    /// Whether the book can take it. A layer or a level that is gone since is no fault: the drawing
    /// tells again.
    pub(crate) fn check(&self, book: &Book) -> Result<(), EditError> {
        if self.number.as_ref().is_some_and(|n| n.trim().is_empty() || n.trim() != n) {
            return Err(EditError::Invalid("a part's number says something, or is taken away"));
        }
        if let Some(why) = self.props.fault() {
            return Err(EditError::Invalid(why));
        }
        if let Some(id) = self.level.as_ref().filter(|id| book.level(id).is_none()) {
            return Err(EditError::NoLevel(id.clone()));
        }
        self.material.as_ref().map_or(Ok(()), |of| of.check(book))?;
        match &self.layer {
            Some(id) if book.layer(id).is_none() => Err(EditError::NoLayer(id.clone())),
            _ => Ok(()),
        }
    }

    /// Writes what is said into the record of the part or the place.
    pub(crate) fn fields(&self, o: &mut Obj) {
        o.field_if(self.number.is_some(), "number", &self.number)
            .field_if(self.role.is_some(), "role", &self.role)
            .field_if(self.material.is_some(), "material", &self.material)
            .field_if(self.layer.is_some(), "layer", &self.layer.as_ref().map(|l| &l.0))
            .field_if(self.level.is_some(), "level", &self.level.as_ref().map(|l| &l.0))
            .field_if(self.loose.is_some(), "loose", &self.loose)
            .field_if(self.colour.is_some(), "colour", &self.colour)
            .field_if(!self.props.0.is_empty(), "props", &self.props);
    }

    /// Its role and no more: that tells the level of a slab.
    pub(crate) fn bare(&self) -> Self {
        Self { role: self.role, ..Self::default() }
    }

    pub(crate) fn read(f: &Fields) -> Result<Self, Error> {
        Ok(Self {
            number: f.opt("number")?,
            role: f.opt("role")?,
            part_type: None,
            material: f.opt("material")?,
            layer: f.opt("layer")?.map(LayerId),
            level: f.opt("level")?.map(LevelId),
            loose: f.opt("loose")?,
            colour: f.opt("colour")?,
            props: f.or("props", Props::default())?,
        })
    }
}

impl Props {
    pub fn get(&self, name: &str) -> Option<&Said> {
        self.0.iter().find(|(n, _)| n == name).map(|(_, said)| said)
    }

    /// Gives a property, or takes it away; the others keep their order.
    pub fn set(&mut self, name: &str, said: Option<Said>) {
        match (self.0.iter_mut().find(|(n, _)| n == name), said) {
            (Some(at), Some(said)) => at.1 = said,
            (None, Some(said)) => self.0.push((name.to_owned(), said)),
            (_, None) => self.0.retain(|(n, _)| n != name),
        }
    }

    /// Why the book cannot take them.
    pub(crate) fn fault(&self) -> Option<&'static str> {
        let blank = |s: &str| s.trim().is_empty() || s.trim() != s;
        let bad = |(name, said): &(String, Said)| match said {
            _ if blank(name) => Some("a property needs a name"),
            Said::Text(text) if text.is_empty() => Some("a property says something, or is taken away"),
            Said::Number(n) | Said::Measure(Measure { value: n, .. }) if !n.is_finite() => {
                Some("a property's number is finite")
            }
            _ => None,
        };
        let twice = |i: usize| self.0[..i].iter().any(|(n, _)| *n == self.0[i].0);
        let twice = (0..self.0.len()).any(twice).then_some("a property is named once");
        self.0.iter().find_map(bad).or(twice)
    }
}

impl ToJson for Said {
    fn write(&self, out: &mut Out) {
        match self {
            Said::Text(text) => out.str(text),
            Said::Number(n) => n.write(out),
            Said::Measure(m) => m.write(out),
            Said::Yes(yes) => out.bool(*yes),
        }
    }
}

impl FromJson for Said {
    fn read(v: &Value) -> Result<Self, Error> {
        match v {
            Value::Str(text) => Ok(Said::Text(text.clone())),
            Value::Bool(yes) => Ok(Said::Yes(*yes)),
            Value::Obj(_) => Measure::read(v).map(Said::Measure),
            _ => v
                .as_f64()
                .map(Said::Number)
                .ok_or_else(|| Error::expected("text, a number, a value with its unit, or true or false", v)),
        }
    }
}

impl ToJson for Props {
    fn write(&self, out: &mut Out) {
        let mut o = out.obj();
        for (name, said) in &self.0 {
            o.field(name, said);
        }
    }
}

impl FromJson for Props {
    fn read(v: &Value) -> Result<Self, Error> {
        let fields = v.by_name().ok_or_else(|| Error::expected("properties by name", v))?;
        let each = fields.iter().map(|(name, v)| Ok((name.to_string(), Said::read(v).map_err(|e| e.in_field(name))?)));
        Ok(Props(each.collect::<Result<_, Error>>()?))
    }
}
