//! Scales and lengths as people read them: the standard drawing scales, zoom steps, a scale bar of a round length,
//! and a length written out. Pure functions; no logarithms, so every target gives the same answer.

/// N in 1:N for the standard drawing scales, finest first.
pub const STOPS: [f64; 14] =
    [1.0, 2.0, 5.0, 10.0, 20.0, 25.0, 50.0, 100.0, 200.0, 250.0, 500.0, 1000.0, 2000.0, 5000.0];

/// N of 1:N for a figure until another is chosen.
pub const USUAL: f64 = 50.0;

/// 1:`n`, as it is written on a drawing.
pub fn ratio(n: f64) -> String {
    let n = crate::json::to_string(&n);
    format!("1:{}", n.strip_suffix(".0").unwrap_or(&n))
}

/// The standard scale nearest N, by how many times it is larger or smaller; finer than 1:1 it is 2:1, 5:1 and on.
pub fn near(n: f64) -> f64 {
    if !(n.is_finite() && n > 0.0) {
        return USUAL;
    }
    if n < 1.0 {
        return 1.0 / near(1.0 / n);
    }
    let off = |s: f64| (s / n).max(n / s);
    STOPS.into_iter().fold(STOPS[0], |a, b| if off(b) < off(a) { b } else { a })
}

/// Zoom steps for a sheet that is not to scale, as a fraction of paper size on screen.
pub const ZOOMS: [f64; 12] = [0.1, 0.25, 0.5, 0.75, 1.0, 1.5, 2.0, 3.0, 4.0, 6.0, 8.0, 12.0];

/// The next of `stops` (ascending) above `at` when `up`, else below it; `None` past either end.
pub fn next(stops: &[f64], at: f64, up: bool) -> Option<f64> {
    let eps = at.abs() * 1e-6;
    if up { stops.iter().copied().find(|&s| s > at + eps) } else { stops.iter().rev().copied().find(|&s| s < at - eps) }
}

/// `n` at seven significant digits, so float error is gone and 1:50 reads 50. The decade is found by multiplying
/// by ten (exact up to 1e22), not by a logarithm, so every target agrees.
pub fn tidy(n: f64) -> f64 {
    if !(n.is_finite() && n > 0.0) {
        return n;
    }
    let mut p = 1.0;
    if n < 1e6 {
        while n * p < 1e6 && p < 1e22 {
            p *= 10.0;
        }
        (n * p).round() / p
    } else {
        while n / p >= 1e7 && p < 1e22 {
            p *= 10.0;
        }
        (n / p).round() * p
    }
}

/// Round lengths for a scale bar, in mm: 1, 2 and 5 times a power of ten, from 1 µm to 1000 km.
const DECADES: [f64; 13] = [0.001, 0.01, 0.1, 1.0, 10.0, 100.0, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9];

/// A scale bar: a round real length, how long it is on screen, and how many parts it is cut into.
#[derive(Clone, Debug, PartialEq)]
pub struct Bar {
    /// Screen px.
    pub px: f64,
    /// How many equal parts the bar shows.
    pub parts: u32,
    pub label: String,
}

/// The longest round length no longer than `max_px` on screen, given screen px per real mm.
pub fn bar(px_per_mm: f64, max_px: f64) -> Option<Bar> {
    if !(px_per_mm.is_finite() && px_per_mm > 0.0) {
        return None;
    }
    let mut best = None;
    for d in DECADES {
        for (k, parts) in [(1.0, 5), (2.0, 4), (5.0, 5)] {
            let mm = d * k;
            if mm * px_per_mm <= max_px {
                best = Some((mm, parts));
            }
        }
    }
    best.map(|(mm, parts)| Bar { px: mm * px_per_mm, parts, label: round_length(mm) })
}

/// A round length: mm below a metre, else metres (`"500 mm"`, `"2 m"`, `"0.5 mm"`).
fn round_length(mm: f64) -> String {
    if mm >= 1000.0 { format!("{} m", trim(mm / 1000.0)) } else { format!("{} mm", trim(mm)) }
}

/// A number with no trailing zeros, to three decimals.
fn trim(x: f64) -> String {
    let s = fixed(x, 3);
    s.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// A length in mm to a tenth, as a list of sizes says it.
pub fn tenth(mm: f64) -> String {
    trim((mm * 10.0).round() / 10.0)
}

/// A measured length: one decimal below 100 mm, whole mm below 10 m (thousands set apart), else metres to two
/// decimals.
pub fn length(mm: f64) -> String {
    if mm < 100.0 {
        format!("{} mm", fixed(mm, 1))
    } else if mm < 10_000.0 {
        let n = mm.round() as u64;
        if n >= 1000 { format!("{}\u{2009}{:03} mm", n / 1000, n % 1000) } else { format!("{n} mm") }
    } else {
        format!("{} m", fixed(mm / 1000.0, 2))
    }
}

/// A measured area: whole mm² below 0.01 m² (thousands set apart), else m² to two decimals.
pub fn area(mm2: f64) -> String {
    if mm2 < 10_000.0 {
        let n = mm2.round() as u64;
        if n >= 1000 { format!("{}\u{2009}{:03} mm²", n / 1000, n % 1000) } else { format!("{n} mm²") }
    } else {
        format!("{} m²", fixed(mm2 / 1e6, 2))
    }
}

/// A height as a level mark gives it: metres to the millimetre with its sign, which zero has both of.
pub fn level(mm: f64) -> String {
    let m = fixed(mm / 1000.0, 3);
    match m.as_str() {
        "0.000" => "±0.000".to_owned(),
        _ if m.starts_with('-') => m,
        _ => format!("+{m}"),
    }
}

/// A length as a drawing's dimension gives it: whole millimetres, no unit; five figures and more in groups of three
/// split by a thin space (ISO 80000-1), four figures whole.
pub fn whole_mm(mm: f64) -> String {
    let digits = (mm.abs().round() as u64).to_string();
    if digits.len() < 5 { digits } else { grouped(&digits) }
}

/// Digits in groups of three, split by a thin space.
fn grouped(digits: &str) -> String {
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push('\u{2009}');
        }
        out.push(c);
    }
    out
}

/// A length that was asked for, to a tenth of a mm at every size, with its sign.
pub fn read(mm: f64) -> String {
    let text = tenth(mm);
    let (sign, text) = text.strip_prefix('-').map_or(("", &*text), |rest| ("-", rest));
    let (whole, part) = text.split_once('.').map_or((text, String::new()), |(whole, part)| (whole, format!(".{part}")));
    format!("{sign}{}{part} mm", grouped(whole))
}

/// A volume: whole mm³ below 0.001 m³, else m³ to three decimals.
pub fn volume(mm3: f64) -> String {
    if mm3 < 1e6 {
        format!("{} mm³", grouped(&(mm3.round() as u64).to_string()))
    } else {
        format!("{} m³", fixed(mm3 / 1e9, 3))
    }
}

/// An angle in radians as a drawing's dimension gives it: degrees to two decimals at most, trailing zeros dropped,
/// with the degree sign.
pub fn degrees(rad: f64) -> String {
    let d = fixed(rad.to_degrees(), 2);
    let d = if d.contains('.') { d.trim_end_matches('0').trim_end_matches('.') } else { &d };
    format!("{d}°")
}

/// `x` to `places` decimals, rounded half away from zero. Integer arithmetic only: a float formatter would
/// double the module's text for three labels.
fn fixed(x: f64, places: u32) -> String {
    let unit = 10_u64.pow(places);
    let n = (x.abs() * unit as f64).round() as u64;
    let sign = if x < 0.0 && n > 0 { "-" } else { "" };
    let (whole, part) = (n / unit, n % unit);
    if places == 0 { format!("{sign}{whole}") } else { format!("{sign}{whole}.{part:0w$}", w = places as usize) }
}

impl crate::json::ToJson for Bar {
    fn write(&self, out: &mut crate::json::Out) {
        out.obj().field("px", &self.px).field("parts", &self.parts).field("label", &self.label);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tidy_drops_float_error_and_keeps_seven_digits() {
        assert_eq!(tidy(49.999_999_999_999_99), 50.0);
        assert_eq!(tidy(0.1 + 0.2), 0.3);
        assert_eq!(tidy(1234.5678), 1234.568);
        assert_eq!(tidy(123_456_789.0), 123_456_800.0);
        assert_eq!(tidy(0.0), 0.0);
    }

    #[test]
    fn steps_go_to_the_next_stop_and_stop_at_the_ends() {
        assert_eq!(next(&STOPS, 50.0, true), Some(100.0));
        assert_eq!(next(&STOPS, 50.0, false), Some(25.0));
        assert_eq!(next(&STOPS, 47.0, true), Some(50.0));
        assert_eq!(next(&STOPS, 47.0, false), Some(25.0));
        assert_eq!(next(&STOPS, 49.999_999_9, true), Some(100.0), "a hair off a stop counts as on it");
        assert_eq!(next(&STOPS, 5000.0, true), None);
        assert_eq!(next(&STOPS, 1.0, false), None);
    }

    #[test]
    fn a_bar_is_the_longest_round_length_that_fits() {
        // 1:100 at 96 dpi: a real mm is 0.0378 px; 2 m is 76 px, 5 m would be 189.
        let b = bar(96.0 / 25.4 / 100.0, 160.0).unwrap();
        assert_eq!((b.label.as_str(), b.parts), ("2 m", 4));
        assert!((b.px - 2000.0 * 96.0 / 25.4 / 100.0).abs() < 1e-9);
        assert_eq!(bar(3.78, 160.0).unwrap().label, "20 mm");
        assert_eq!(bar(3780.0, 160.0).unwrap().label, "0.02 mm");
        assert_eq!(bar(0.0, 160.0), None);
    }

    #[test]
    fn lengths_read_as_people_write_them() {
        assert_eq!(length(12.345), "12.3 mm");
        assert_eq!(length(450.4), "450 mm");
        assert_eq!(length(1250.0), "1\u{2009}250 mm");
        assert_eq!(length(9999.6), "10\u{2009}000 mm");
        assert_eq!(length(12_500.0), "12.50 m");
        assert_eq!((fixed(0.05, 1), fixed(-2.5, 0), fixed(-0.0004, 3)), ("0.1".into(), "-3".into(), "0.000".into()));
    }

    #[test]
    fn what_is_asked_for_reads_to_a_tenth_and_with_its_sign() {
        assert_eq!(read(450.0), "450 mm");
        assert_eq!(read(1250.04), "1\u{2009}250 mm");
        assert_eq!(read(-12_345.67), "-12\u{2009}345.7 mm");
        assert_eq!(volume(480_000.0), "480\u{2009}000 mm³");
        assert_eq!(volume(1.782e9), "1.782 m³");
    }

    #[test]
    fn a_drawing_gives_whole_millimetres_with_no_unit() {
        assert_eq!(whole_mm(2399.5), "2400");
        assert_eq!(whole_mm(0.4), "0");
        assert_eq!(whole_mm(12_500.0), "12\u{2009}500");
        assert_eq!(whole_mm(1_234_567.0), "1\u{2009}234\u{2009}567");
    }

    #[test]
    fn a_drawing_gives_degrees_to_two_decimals_at_most() {
        use std::f64::consts::{FRAC_PI_2, FRAC_PI_8};
        assert_eq!(degrees(FRAC_PI_2), "90°");
        assert_eq!(degrees(FRAC_PI_8), "22.5°");
        assert_eq!(degrees(0.588_002_603_547_568), "33.69°", "atan(2/3)");
        assert_eq!(degrees(1e-9), "0°");
    }

    #[test]
    fn areas_read_as_people_write_them() {
        assert_eq!(area(706.86), "707 mm²");
        assert_eq!(area(9999.6), "10\u{2009}000 mm²");
        assert_eq!(area(10_000.0), "0.01 m²");
        assert_eq!(area(139_725_666.1), "139.73 m²");
    }
}
