//! Instrument sizes (D8). The protractor comes in the common diameters and the shape template in a few plate
//! sizes; a drag on the size knob steps between them, and with Alt goes freely between the smallest and the largest
//! (the protractor by whole mm of diameter, the template by twentieths). A size is a factor on the instrument's
//! standard make: the protractor's 150 mm, the template's plate.

use super::Kind;
use super::ticks::decimal;

/// The protractor's diameter at size 1, mm.
pub const DIAMETER: f64 = 150.0;

/// A kind's sizes, smallest to largest, and its free steps to one size; `None` for a fixed instrument.
fn steps(kind: Kind) -> Option<(&'static [f64], f64)> {
    match kind {
        // 100, 150, 180, 200, 250 and 300 mm across.
        Kind::Protractor => Some((&[2.0 / 3.0, 1.0, 1.2, 4.0 / 3.0, 5.0 / 3.0, 2.0], DIAMETER)),
        Kind::Template => Some((&[0.75, 1.0, 1.5, 2.0], 100.0)),
        _ => None,
    }
}

/// Whether a kind has sizes.
pub fn sized(kind: Kind) -> bool {
    steps(kind).is_some()
}

/// The size `raw` asks for: the nearest step by ratio, or with `free` the nearest free step, within the range.
pub fn snap(kind: Kind, raw: f64, free: bool) -> f64 {
    let Some((steps, per)) = steps(kind) else { return 1.0 };
    let (lo, hi) = (steps[0], steps[steps.len() - 1]);
    if !raw.is_finite() || raw <= 0.0 {
        return 1.0;
    }
    if free {
        return ((raw * per).round() / per).max(lo).min(hi); // not clamp: its panic message links a float printer
    }
    let off = |s: f64| (raw / s).max(s / raw);
    steps.iter().copied().fold(lo, |best, s| if off(s) < off(best) { s } else { best })
}

/// A size kept in a record, `None` unless the kind has sizes and it is one within its range.
pub fn read(kind: Kind, size: f64) -> Option<f64> {
    let (steps, _) = steps(kind)?;
    (size >= steps[0] - 1e-9 && size <= steps[steps.len() - 1] + 1e-9).then_some(size)
}

/// A size as read beside the knob: the protractor's diameter, the template's factor.
pub fn text(kind: Kind, size: f64) -> String {
    match kind {
        Kind::Protractor => format!("⌀{} mm", (size * DIAMETER).round() as i64),
        _ => format!("×{}", decimal((size * 100.0).round() as i64, -2)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drag_steps_between_the_common_sizes_and_alt_goes_free() {
        let p = Kind::Protractor;
        assert_eq!(snap(p, 1.05, false), 1.0);
        assert_eq!(snap(p, 1.15, false), 1.2);
        assert_eq!(snap(p, 9.0, false), 2.0);
        assert_eq!(snap(p, 0.1, false), 2.0 / 3.0);
        assert_eq!(text(p, 4.0 / 3.0), "⌀200 mm");
        assert_eq!(text(p, snap(p, 1.1, true)), "⌀165 mm");
        assert_eq!(snap(p, 5.0, true), 2.0);
        assert_eq!(text(Kind::Template, snap(Kind::Template, 1.27, true)), "×1.27");
        assert_eq!(snap(Kind::Rule, 2.0, false), 1.0, "a rule has one size");
        assert_eq!((read(p, 2.0), read(p, 2.5), read(Kind::Rule, 1.0)), (Some(2.0), None, None));
    }
}
