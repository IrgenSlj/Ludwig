//! Acceptance budgets: how far a measured value may sit from its oracle.
//!
//! These are fixture acceptance thresholds. They are not the kernel's
//! modelling tolerance, the tessellation deflection or a fabrication tolerance,
//! and nothing in the model reads them to make a geometric decision.

use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Quantity {
    Length,
    Area,
    Volume,
}

impl Quantity {
    pub fn unit(self) -> &'static str {
        match self {
            Self::Length => "mm",
            Self::Area => "mm2",
            Self::Volume => "mm3",
        }
    }
}

/// Allowed deviation per quantity.
///
/// Lengths use an absolute budget. Areas and volumes use the larger of the
/// relative budget and an explicit absolute floor, so a value near zero is
/// never compared against a vanishing relative band.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AcceptanceBudget {
    linear_mm: f64,
    relative: f64,
    area_floor_mm2: f64,
    volume_floor_mm3: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BudgetError(pub String);

impl fmt::Display for BudgetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid acceptance budget: {}", self.0)
    }
}

impl std::error::Error for BudgetError {}

/// One measured-versus-expected comparison.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Comparison {
    pub expected: f64,
    pub measured: f64,
    pub delta: f64,
    pub allowed: f64,
    pub pass: bool,
}

impl AcceptanceBudget {
    pub fn new(
        linear_mm: f64,
        relative: f64,
        area_floor_mm2: f64,
        volume_floor_mm3: f64,
    ) -> Result<Self, BudgetError> {
        for (name, v) in [
            ("linear_mm", linear_mm),
            ("relative", relative),
            ("area_floor_mm2", area_floor_mm2),
            ("volume_floor_mm3", volume_floor_mm3),
        ] {
            if !v.is_finite() || v <= 0.0 {
                return Err(BudgetError(format!("{name} must be finite and > 0, got {v}")));
            }
        }
        if relative >= 1.0 {
            return Err(BudgetError(format!("relative must be < 1, got {relative}")));
        }
        Ok(Self { linear_mm, relative, area_floor_mm2, volume_floor_mm3 })
    }

    pub fn linear_mm(&self) -> f64 {
        self.linear_mm
    }

    pub fn relative(&self) -> f64 {
        self.relative
    }

    pub fn area_floor_mm2(&self) -> f64 {
        self.area_floor_mm2
    }

    pub fn volume_floor_mm3(&self) -> f64 {
        self.volume_floor_mm3
    }

    pub fn allowed(&self, quantity: Quantity, expected: f64) -> f64 {
        match quantity {
            Quantity::Length => self.linear_mm,
            Quantity::Area => (self.relative * expected.abs()).max(self.area_floor_mm2),
            Quantity::Volume => (self.relative * expected.abs()).max(self.volume_floor_mm3),
        }
    }

    /// Compares a measurement to its oracle. A non-finite measurement fails.
    pub fn compare(&self, quantity: Quantity, expected: f64, measured: f64) -> Comparison {
        let allowed = self.allowed(quantity, expected);
        let delta = measured - expected;
        let pass = measured.is_finite() && delta.abs() <= allowed;
        Comparison { expected, measured, delta, allowed, pass }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn budget() -> AcceptanceBudget {
        AcceptanceBudget::new(0.01, 1e-6, 1e-3, 1e-3).unwrap()
    }

    #[test]
    fn relative_budget_scales_with_magnitude() {
        let b = budget();
        let c = b.compare(Quantity::Volume, 63_457_819.064_21, 63_457_819.064_21 + 60.0);
        assert!(c.pass, "{c:?}");
        let c = b.compare(Quantity::Volume, 63_457_819.064_21, 63_457_819.064_21 + 70.0);
        assert!(!c.pass, "{c:?}");
    }

    #[test]
    fn near_zero_uses_absolute_floor() {
        let b = budget();
        assert!(b.compare(Quantity::Area, 0.0, 0.0009).pass);
        assert!(!b.compare(Quantity::Area, 0.0, 0.0011).pass);
    }

    #[test]
    fn non_finite_measurement_fails() {
        assert!(!budget().compare(Quantity::Length, 1.0, f64::NAN).pass);
    }

    #[test]
    fn rejects_invalid_budget() {
        assert!(AcceptanceBudget::new(0.0, 1e-6, 1e-3, 1e-3).is_err());
        assert!(AcceptanceBudget::new(0.01, f64::NAN, 1e-3, 1e-3).is_err());
    }
}
