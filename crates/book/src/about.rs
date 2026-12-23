//! What a part is and what is known of it (K2e): its role in the building, and properties by name. No solid is made of
//! them; a person, an agent and a list of parts read them.

use crate::json::{Error, FromJson, Out, ToJson, Value, names};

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
});

/// What a property says.
#[derive(Clone, Debug, PartialEq)]
pub enum Said {
    Text(String),
    Number(f64),
    Yes(bool),
}

/// Properties by name, in the order they were given.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Props(pub Vec<(String, Said)>);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct About {
    pub role: Option<Role>,
    pub props: Props,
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
            Said::Number(n) if !n.is_finite() => Some("a property's number is finite"),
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
            Said::Yes(yes) => out.bool(*yes),
        }
    }
}

impl FromJson for Said {
    fn read(v: &Value) -> Result<Self, Error> {
        match v {
            Value::Str(text) => Ok(Said::Text(text.clone())),
            Value::Bool(yes) => Ok(Said::Yes(*yes)),
            _ => v.as_f64().map(Said::Number).ok_or_else(|| Error::expected("text, a number, or true or false", v)),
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
        let Value::Obj(fields) = v else { return Err(Error::expected("properties by name", v)) };
        let each = fields.iter().map(|(name, v)| Ok((name.clone(), Said::read(v).map_err(|e| e.in_field(name))?)));
        Ok(Props(each.collect::<Result<_, Error>>()?))
    }
}
