//! A number that knows what it measures (G2, V156). It is kept in the unit it was given in, and compared across units.

use crate::card::joined;
use crate::json::{self, Error, Fields, FromJson, Named, Out, ToJson, Value, names};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Millimetre,
    Centimetre,
    Metre,
    SquareMillimetre,
    SquareMetre,
    Litre,
    CubicMetre,
    Degree,
    Percent,
    Kilogram,
    Tonne,
    Minute,
    Hour,
    Decibel,
    /// How well a wall or a window lets heat through.
    HeatThrough,
    /// How well a material does.
    HeatAlong,
    Watt,
    Celsius,
    Lux,
    Kilonewton,
    /// A load on a floor.
    Load,
}

names!(Unit {
    Millimetre: "mm",
    Centimetre: "cm",
    Metre: "m",
    SquareMillimetre: "mm²",
    SquareMetre: "m²",
    Litre: "l",
    CubicMetre: "m³",
    Degree: "°",
    Percent: "%",
    Kilogram: "kg",
    Tonne: "t",
    Minute: "min",
    Hour: "h",
    Decibel: "dB",
    HeatThrough: "W/m²K",
    HeatAlong: "W/mK",
    Watt: "W",
    Celsius: "°C",
    Lux: "lx",
    Kilonewton: "kN",
    Load: "kN/m²",
});

impl Unit {
    /// A unit as it is typed: `m2` for m², in any case, with or without brackets and dots.
    fn typed(text: &str) -> Option<Self> {
        let plain = |s: &str| {
            let kept = s.chars().filter(|c| !matches!(c, '(' | ')' | '·' | '*'));
            kept.map(|c| {
                if c == '²' {
                    '2'
                } else if c == '³' {
                    '3'
                } else {
                    c.to_ascii_lowercase()
                }
            })
            .collect::<String>()
        };
        let text = plain(text);
        Self::ALL.iter().copied().find(|u| plain(u.name()) == text)
    }

    /// The unit that stands for all that measure the same, and how many of it this one is.
    fn base(self) -> (Self, f64) {
        match self {
            Unit::Centimetre => (Unit::Millimetre, 10.0),
            Unit::Metre => (Unit::Millimetre, 1e3),
            Unit::SquareMetre => (Unit::SquareMillimetre, 1e6),
            Unit::CubicMetre => (Unit::Litre, 1e3),
            Unit::Tonne => (Unit::Kilogram, 1e3),
            Unit::Hour => (Unit::Minute, 60.0),
            _ => (self, 1.0),
        }
    }
}

/// A number as a person types it: a leading point or plus is one too.
pub fn number(text: &str) -> Option<f64> {
    let (minus, rest) = match text.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", text.strip_prefix('+').unwrap_or(text)),
    };
    let zero = if rest.starts_with('.') { "0" } else { "" };
    json::from_str(&joined(&[minus, zero, rest], "")).ok()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measure {
    pub value: f64,
    pub unit: Unit,
}

impl Measure {
    /// `2.1 m`, `90°`; `None` where the text is no number with a unit.
    pub(crate) fn typed(text: &str) -> Option<Self> {
        let end = text.find(|c: char| !matches!(c, '0'..='9' | '.' | '+' | '-'))?;
        let (value, unit) = text.split_at_checked(end)?;
        Some(Self { value: number(value)?, unit: Unit::typed(unit.trim_start())? })
    }

    pub(crate) fn shown(&self) -> String {
        let close = matches!(self.unit, Unit::Degree | Unit::Percent);
        format!("{}{}{}", plain(self.value), if close { "" } else { " " }, self.unit.name())
    }

    /// Whether both say the same, whatever the unit: 2.1 m is 2100 mm.
    pub fn same(&self, other: &Self) -> bool {
        let ((a, m), (b, n)) = (self.unit.base(), other.unit.base());
        let (x, y) = (self.value * m, other.value * n);
        a == b && (x - y).abs() <= 1e-9 * x.abs().max(y.abs())
    }
}

/// A number as it is typed: no more figures than it has.
pub(crate) fn plain(n: f64) -> String {
    let n = crate::json::to_string(&n);
    n.strip_suffix(".0").unwrap_or(&n).to_owned()
}

impl ToJson for Measure {
    fn write(&self, out: &mut Out) {
        out.obj().field("value", &self.value).field("unit", &self.unit);
    }
}

impl FromJson for Measure {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        Ok(Self { value: f.req("value")?, unit: f.req("unit")? })
    }
}
