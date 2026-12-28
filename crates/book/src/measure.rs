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

/// How deep a sum may stand in brackets.
const DEEP: u32 = 16;

/// A number as it was worked out, and whether a unit of length was in it, which makes it a length: then it is in mm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Worked {
    pub n: f64,
    pub length: bool,
}

/// What a person types for a number: the number, one with its unit of length (`3m`, `27.5cm`), or a sum of such (`6000/7`,
/// `2*(1m-90)`).
pub fn worked_out(text: &str) -> Option<Worked> {
    if let Some(n) = number(text) {
        return Some(Worked { n, length: false });
    }
    let mut left = Left { text, length: false, deep: 0 };
    let n = left.sum()?;
    (left.text.trim().is_empty() && n.is_finite()).then_some(Worked { n, length: left.length })
}

/// The same where a length is asked for, mm.
pub fn length(text: &str) -> Option<f64> {
    worked_out(text).map(|w| w.n)
}

/// The same for what is no length, such as an angle.
pub fn sum(text: &str) -> Option<f64> {
    worked_out(text).filter(|w| !w.length).map(|w| w.n)
}

/// What is left to read of a sum.
struct Left<'a> {
    text: &'a str,
    length: bool,
    deep: u32,
}

impl Left<'_> {
    /// Takes the next sign, where it is one of these.
    fn sign(&mut self, of: &[char]) -> Option<char> {
        let mut rest = self.text.trim_start().chars();
        let sign = rest.next().filter(|c| of.contains(c))?;
        self.text = rest.as_str();
        Some(sign)
    }

    /// Takes all that is so from where it stands.
    fn all(&mut self, so: fn(char) -> bool) -> &str {
        let text = self.text.trim_start();
        let (taken, rest) = text.split_at_checked(text.find(|c| !so(c)).unwrap_or(text.len())).unwrap_or((text, ""));
        self.text = rest;
        taken
    }

    fn sum(&mut self) -> Option<f64> {
        let mut n = self.product()?;
        while let Some(sign) = self.sign(&['+', '-']) {
            let more = self.product()?;
            n += if sign == '-' { -more } else { more };
        }
        Some(n)
    }

    fn product(&mut self) -> Option<f64> {
        let mut n = self.one()?;
        while let Some(sign) = self.sign(&['*', '/']) {
            let by = self.one()?;
            n = if sign == '/' { n / by } else { n * by };
        }
        Some(n)
    }

    /// One number with its unit, or a sum in brackets; a sign may stand before it.
    fn one(&mut self) -> Option<f64> {
        let back = self.sign(&['+', '-']) == Some('-');
        let n = if self.sign(&['(']).is_some() {
            self.deep = (self.deep < DEEP).then_some(self.deep + 1)?;
            let n = self.sum()?;
            self.sign(&[')'])?;
            self.deep -= 1;
            n
        } else {
            let figures = self.all(|c| matches!(c, '0'..='9' | '.')).to_owned();
            // The point is moved, not the number multiplied, so 1.005 m is 1005 mm to the bit.
            let by = match self.all(char::is_alphabetic).to_ascii_lowercase().as_str() {
                "" => "",
                unit => {
                    self.length = true;
                    [("mm", "e0"), ("cm", "e1"), ("m", "e3")].iter().find(|(name, _)| *name == unit)?.1
                }
            };
            number(&joined(&[&figures, by], ""))?
        };
        Some(if back { -n } else { n })
    }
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
