//! How a mark is made: the medium, the nib size, the line's dash and an optional colour.
//!
//! These are values: tools make marks with a [`Pen`], items store its parts, and [`crate::paint`] turns them into
//! colours and geometry.

use crate::json::{self, Error, FromJson, Out, ToJson, Value, names};

/// A drawing medium: how input becomes a line, and the ink it draws in unless the pen is given a colour. Its numbers
/// are one record each in [`crate::media`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Medium {
    /// Pencil: pressure sets width, tilt widens it. Graphite unless given a colour. Thinking; proposals in ochre,
    /// corrections in red.
    #[default]
    Pencil,
    /// Ballpoint: thin, slight pressure. Notes to the team.
    Pen,
    /// Technical pen: constant width. Clean notes, hand dimensions.
    TechnicalPen,
    /// Pressure and speed set width, sharp taper. Emphasis.
    Brush,
    /// Broad and translucent. Zones.
    Marker,
}

impl Medium {
    pub const ALL: [Medium; 5] = [Medium::Pencil, Medium::Pen, Medium::TechnicalPen, Medium::Brush, Medium::Marker];
}

names!(Medium { Pencil: "pencil", Pen: "pen", TechnicalPen: "technical_pen", Brush: "brush", Marker: "marker" });

/// The colour pencil's own ink, red, while it was a medium of its own.
const RED: Colour = Colour(0xa8_4a2c);

/// A medium as former books named it, some of which were a colour of another medium. The colour pencil was a medium
/// until it folded into the pencil (E4); its lines read as the pencil's in their colour.
const FORMER: [(&str, Medium, Option<Colour>); 6] = [
    ("graphite", Medium::Pencil, None),
    ("fineliner", Medium::TechnicalPen, None),
    ("blue_pen", Medium::Pen, None),
    ("ochre", Medium::Pencil, Some(Colour(0x8f_661a))),
    ("red_pencil", Medium::Pencil, Some(RED)),
    ("colour_pencil", Medium::Pencil, Some(RED)),
];

/// A medium as a book names it, with the colour a former name implied. Read through this, a book written before the
/// media were renamed draws as it did (a colour pencil line as the pencil's, 7% wider); it is written back under the
/// current names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StoredMedium(pub Medium, pub Option<Colour>);

impl StoredMedium {
    /// The medium and the colour to draw in: the item's own colour wins over one its former name implied.
    pub fn with(self, colour: Option<Colour>) -> (Medium, Option<Colour>) {
        (self.0, colour.or(self.1))
    }
}

impl FromJson for StoredMedium {
    fn read(v: &Value) -> Result<Self, Error> {
        if let Ok(m) = Medium::read(v) {
            return Ok(StoredMedium(m, None));
        }
        let name = String::read(v)?;
        FORMER
            .iter()
            .find(|(n, ..)| *n == name)
            .map(|&(_, m, c)| StoredMedium(m, c))
            .ok_or_else(|| Error::new("not a medium"))
    }
}

/// One of three nib sizes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Size {
    Fine,
    #[default]
    Medium,
    Bold,
}

impl Size {
    pub fn factor(self) -> f64 {
        match self {
            Size::Fine => 0.55,
            Size::Medium => 1.0,
            Size::Bold => 1.9,
        }
    }
}

names!(Size { Fine: "fine", Medium: "medium", Bold: "bold" });

/// How a line is broken. Lengths follow the line's width, so a dash looks the same at any size.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Dash {
    #[default]
    Solid,
    Dashed,
    Dotted,
    DashDot,
}

impl Dash {
    pub const ALL: [Dash; 4] = [Dash::Solid, Dash::Dashed, Dash::Dotted, Dash::DashDot];

    pub fn is_solid(&self) -> bool {
        *self == Dash::Solid
    }
}

names!(Dash { Solid: "solid", Dashed: "dashed", Dotted: "dotted", DashDot: "dash_dot" });

/// An opaque colour as `0xRRGGBB`, written `"#rrggbb"`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Colour(pub u32);

impl Colour {
    /// Parses `#rrggbb` (the `#` optional).
    pub fn parse(s: &str) -> Option<Colour> {
        let hex = s.strip_prefix('#').unwrap_or(s);
        if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        u32::from_str_radix(hex, 16).ok().map(Colour)
    }
}

impl std::fmt::Display for Colour {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "#{:06x}", self.0 & 0xff_ffff)
    }
}

impl ToJson for Colour {
    fn write(&self, out: &mut Out) {
        out.str(&self.to_string());
    }
}

impl FromJson for Colour {
    fn read(v: &Value) -> Result<Self, Error> {
        let s = String::read(v)?;
        Colour::parse(&s).ok_or_else(|| Error::new("a colour is written #rrggbb"))
    }
}

/// Everything about how a new mark is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pen {
    pub medium: Medium,
    pub size: Size,
    pub dash: Dash,
    pub colour: Option<Colour>,
}

impl ToJson for Pen {
    fn write(&self, out: &mut Out) {
        out.obj()
            .field("medium", &self.medium)
            .field("size", &self.size)
            .field("dash", &self.dash)
            .field("colour", &self.colour);
    }
}

impl FromJson for Pen {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = json::Fields::of(v)?;
        let (medium, colour) = f.req::<StoredMedium>("medium")?.with(f.opt("colour")?);
        Ok(Self { medium, size: f.req("size")?, dash: f.or("dash", Dash::Solid)?, colour })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_read_and_write_as_hex() {
        assert_eq!(Colour::parse("#A84A2C"), Some(Colour(0xa8_4a2c)));
        assert_eq!(Colour::parse("a84a2c"), Some(Colour(0xa8_4a2c)));
        assert_eq!(Colour::parse("#a84a2"), None);
        assert_eq!(Colour::parse("#a84a2g"), None);
        assert_eq!(json::to_string(&Colour(0x00_0a0b)), "\"#000a0b\"");
        assert_eq!(json::from_str::<Colour>("\"#2b4c8c\""), Ok(Colour(0x2b_4c8c)));
        assert!(json::from_str::<Colour>("\"blue\"").is_err());
    }

    #[test]
    fn former_media_names_read_as_the_medium_and_colour_they_drew() {
        let pen = |s: &str| json::from_str::<Pen>(s).unwrap();
        let was = |m: &str| pen(&format!(r#"{{"medium":"{m}","size":"fine"}}"#));
        assert_eq!(was("graphite").medium, Medium::Pencil);
        assert_eq!((was("blue_pen").medium, was("blue_pen").colour), (Medium::Pen, None));
        assert_eq!((was("red_pencil").medium, was("red_pencil").colour), (Medium::Pencil, Some(RED)));
        assert_eq!((was("colour_pencil").medium, was("colour_pencil").colour), (Medium::Pencil, Some(RED)));
        assert_eq!((was("ochre").medium, was("ochre").colour), (Medium::Pencil, Some(Colour(0x8f_661a))));
        let own = pen(r##"{"medium":"ochre","size":"fine","colour":"#32a852"}"##);
        assert_eq!(own.colour, Some(Colour(0x32_a852)), "a colour of its own wins");
        assert_eq!(
            json::to_string(&was("fineliner")),
            r#"{"medium":"technical_pen","size":"fine","dash":"solid","colour":null}"#
        );
        assert!(json::from_str::<Pen>(r#"{"medium":"crayon","size":"fine"}"#).is_err());
    }
}
