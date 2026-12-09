//! Length units at the boundary. Internally every length is a millimetre.

use std::fmt;

/// A length unit accepted at an input or exchange boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LengthUnit {
    Millimetre,
    Centimetre,
    Metre,
    Inch,
    Foot,
}

impl LengthUnit {
    /// Parses the boundary symbol (`mm`, `cm`, `m`, `in`, `ft`).
    pub fn from_symbol(symbol: &str) -> Option<Self> {
        match symbol {
            "mm" => Some(Self::Millimetre),
            "cm" => Some(Self::Centimetre),
            "m" => Some(Self::Metre),
            "in" => Some(Self::Inch),
            "ft" => Some(Self::Foot),
            _ => None,
        }
    }

    pub fn symbol(self) -> &'static str {
        match self {
            Self::Millimetre => "mm",
            Self::Centimetre => "cm",
            Self::Metre => "m",
            Self::Inch => "in",
            Self::Foot => "ft",
        }
    }

    /// Exact conversion factor to the canonical millimetre.
    pub fn mm_per_unit(self) -> f64 {
        match self {
            Self::Millimetre => 1.0,
            Self::Centimetre => 10.0,
            Self::Metre => 1000.0,
            Self::Inch => 25.4,
            Self::Foot => 304.8,
        }
    }

    pub fn to_mm(self, value: f64) -> f64 {
        value * self.mm_per_unit()
    }

    pub fn from_mm(self, mm: f64) -> f64 {
        mm / self.mm_per_unit()
    }
}

impl fmt::Display for LengthUnit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.symbol())
    }
}

/// A scalar input that failed a model invariant.
#[derive(Debug, Clone, PartialEq)]
pub enum ValueError {
    NonFinite { field: String },
    NonPositive { field: String, value: f64 },
}

impl fmt::Display for ValueError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFinite { field } => write!(f, "{field} is not a finite number"),
            Self::NonPositive { field, value } => write!(f, "{field} must be > 0, got {value}"),
        }
    }
}

impl std::error::Error for ValueError {}

/// Returns the value if finite, otherwise a typed error naming the field.
pub fn finite(field: &str, value: f64) -> Result<f64, ValueError> {
    if value.is_finite() { Ok(value) } else { Err(ValueError::NonFinite { field: field.to_owned() }) }
}

/// Returns the value if finite and strictly positive.
pub fn positive(field: &str, value: f64) -> Result<f64, ValueError> {
    let value = finite(field, value)?;
    if value > 0.0 { Ok(value) } else { Err(ValueError::NonPositive { field: field.to_owned(), value }) }
}

/// An extrusion depth in millimetres. Finite and strictly positive by construction.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PositiveDepthMm(f64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DepthError {
    NonFinite,
    NonPositive,
}

impl fmt::Display for DepthError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFinite => f.write_str("depth is not a finite number"),
            Self::NonPositive => f.write_str("depth must be greater than zero"),
        }
    }
}

impl std::error::Error for DepthError {}

impl DepthError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::NonFinite => "non_finite",
            Self::NonPositive => "non_positive_depth",
        }
    }
}

impl PositiveDepthMm {
    pub fn from_mm(mm: f64) -> Result<Self, DepthError> {
        if !mm.is_finite() {
            return Err(DepthError::NonFinite);
        }
        if mm <= 0.0 {
            return Err(DepthError::NonPositive);
        }
        Ok(Self(mm))
    }

    pub fn mm(&self) -> f64 {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn depth_rejects_zero_negative_and_non_finite() {
        assert_eq!(PositiveDepthMm::from_mm(0.0), Err(DepthError::NonPositive));
        assert_eq!(PositiveDepthMm::from_mm(-1.0), Err(DepthError::NonPositive));
        assert_eq!(PositiveDepthMm::from_mm(f64::NAN), Err(DepthError::NonFinite));
        assert_eq!(PositiveDepthMm::from_mm(f64::INFINITY), Err(DepthError::NonFinite));
        assert_eq!(PositiveDepthMm::from_mm(90.0).map(|d| d.mm()), Ok(90.0));
    }

    #[test]
    fn unit_round_trip_is_exact_for_metre_and_inch() {
        assert_eq!(LengthUnit::Metre.to_mm(1.2), 1200.0);
        assert_eq!(LengthUnit::Inch.to_mm(1.0), 25.4);
        assert_eq!(LengthUnit::from_symbol("m"), Some(LengthUnit::Metre));
        assert_eq!(LengthUnit::from_symbol("M"), None);
    }
}
