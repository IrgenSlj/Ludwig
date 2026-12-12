//! Clamping without a panic path.

/// Holds a number between two bounds. `f64::clamp` checks its bounds with a panic message that
/// prints them, which links the whole float printer into the wasm module; this does not. A NaN
/// goes to `lo` rather than spreading.
pub(crate) trait Within {
    fn within(self, lo: f64, hi: f64) -> f64;
}

impl Within for f64 {
    fn within(self, lo: f64, hi: f64) -> f64 {
        self.max(lo).min(hi)
    }
}

#[cfg(test)]
mod tests {
    use super::Within;

    #[test]
    fn within_holds_a_number_between_its_bounds() {
        assert_eq!(2.0.within(0.0, 1.0), 1.0);
        assert_eq!((-2.0).within(0.0, 1.0), 0.0);
        assert_eq!(0.25.within(0.0, 1.0), 0.25);
        assert_eq!(f64::NAN.within(0.0, 1.0), 0.0);
        assert_eq!(f64::INFINITY.within(4.0, 400.0), 400.0);
    }
}
