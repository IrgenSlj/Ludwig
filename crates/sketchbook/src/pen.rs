//! How a mark is made: the medium, the nib size, the line's dash and an optional colour.
//!
//! These are values: tools make marks with a [`Pen`], items store its parts, and [`crate::paint`] turns them into
//! colours and geometry.

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A drawing medium. Its look (colour, grain, blend) belongs to the client; its geometry to [`crate::outline`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Medium {
    /// HB pencil: pressure sets width, tilt widens it. Thinking.
    #[default]
    Graphite,
    /// Constant width. Clean notes, hand dimensions.
    Fineliner,
    /// Pressure and speed set width, sharp taper. Emphasis.
    Brush,
    /// Pencil in ochre: a proposal.
    Ochre,
    /// Thin, slight pressure. Notes to the team.
    BluePen,
    /// Pencil in clay red: corrections.
    RedPencil,
    /// Broad and translucent. Zones.
    Marker,
}

impl Medium {
    pub const ALL: [Medium; 7] = [
        Medium::Graphite,
        Medium::Fineliner,
        Medium::Brush,
        Medium::Ochre,
        Medium::BluePen,
        Medium::RedPencil,
        Medium::Marker,
    ];
}

/// One of three nib sizes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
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

/// How a line is broken. Lengths follow the line's width, so a dash looks the same at any size.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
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

impl Serialize for Colour {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Colour {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Colour::parse(&s).ok_or_else(|| serde::de::Error::custom("a colour is written #rrggbb"))
    }
}

/// Everything about how a new mark is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pen {
    pub medium: Medium,
    pub size: Size,
    #[serde(default)]
    pub dash: Dash,
    #[serde(default)]
    pub colour: Option<Colour>,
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
        assert_eq!(serde_json::to_string(&Colour(0x00_0a0b)).unwrap(), "\"#000a0b\"");
        assert_eq!(serde_json::from_str::<Colour>("\"#2b4c8c\"").unwrap(), Colour(0x2b_4c8c));
        assert!(serde_json::from_str::<Colour>("\"blue\"").is_err());
    }
}
