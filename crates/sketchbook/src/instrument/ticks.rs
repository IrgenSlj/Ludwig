//! Graduations: scales and dials engraved for the zoom they are seen at.
//!
//! A scale's ticks are the finest round step (1, 2 or 5 times a power of ten) at least 7 px apart; it is figured
//! at the finest round interval at least 48 px apart that is a whole number of steps, with a middle tick between
//! figures where that also falls on a step. Lengths read in real mm where the sheet is to scale, else in paper mm,
//! and figures switch to metres once they are a metre apart. Powers of ten are found by multiplying, so every
//! target agrees.

use super::form::{Dial, Label, Scale};
use crate::Point2;
use ludwig_math::angle;

/// Screen px: the closest ticks and the closest figures.
const TICK_PX: f64 = 7.0;
const FIGURE_PX: f64 = 48.0;
/// Instrument mm: tick lengths (step, middle, figured) and the figures' height.
const LONG: [f64; 3] = [2.2, 3.6, 5.0];
pub const EM: f64 = 2.6;

/// A round number: `m` (1, 2 or 5) times ten to the `e`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Round {
    pub m: i64,
    pub e: i32,
}

impl Round {
    pub fn value(self) -> f64 {
        self.m as f64 * ten(self.e)
    }

    /// The next round number up.
    fn up(self) -> Round {
        match self.m {
            1 => Round { m: 2, e: self.e },
            2 => Round { m: 5, e: self.e },
            _ => Round { m: 1, e: self.e + 1 },
        }
    }

    /// The smallest round number at least `x` (from a micron up).
    pub fn at_least(x: f64) -> Round {
        let mut r = Round { m: 1, e: -3 };
        while r.value() < x && r.e < 12 {
            r = r.up();
        }
        r
    }

    /// This as a whole number of `step`s.
    fn steps(self, step: Round) -> Option<i64> {
        let n = self.value() / step.value();
        let whole = n.round();
        ((n - whole).abs() < 1e-9 && whole >= 1.0).then_some(whole as i64)
    }
}

fn ten(e: i32) -> f64 {
    let mut p = 1.0;
    for _ in 0..e.unsigned_abs() {
        p *= 10.0;
    }
    if e < 0 { 1.0 / p } else { p }
}

/// A scale's steps for screen px per read mm: the tick step, the figured interval in steps, and whether a middle
/// tick goes between figures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Graduation {
    pub step: Round,
    pub figure: Round,
    pub every: i64,
    pub middle: bool,
}

pub fn graduation(px_per_read: f64) -> Option<Graduation> {
    if !(px_per_read.is_finite() && px_per_read > 0.0) {
        return None;
    }
    let step = Round::at_least(TICK_PX / px_per_read);
    let mut figure = Round::at_least(FIGURE_PX / px_per_read);
    while figure.steps(step).is_none() {
        figure = figure.up();
    }
    let every = figure.steps(step)?;
    Some(Graduation { step, figure, every, middle: every % 2 == 0 && every > 2 })
}

/// `units` times ten to the `e`, written without a float formatter: `decimal(25, -1)` is `"2.5"`.
pub fn decimal(units: i64, e: i32) -> String {
    if e >= 0 {
        return format!("{}", units * ten(e) as i64);
    }
    let places = e.unsigned_abs() as usize;
    let digits = format!("{:0w$}", units.unsigned_abs(), w = places + 1);
    // ASCII digits, so a byte split is a character split; `get` links no slicing panic into the pad.
    let cut = digits.len() - places;
    let (whole, part) = (digits.get(..cut).unwrap_or_default(), digits.get(cut..).unwrap_or_default());
    let part = part.trim_end_matches('0');
    let sign = if units < 0 { "-" } else { "" };
    if part.is_empty() { format!("{sign}{whole}") } else { format!("{sign}{whole}.{part}") }
}

/// The unit a graduation's figures are in: metres once they are a metre apart.
pub fn unit(g: &Graduation) -> &'static str {
    if g.figure.value() >= 1000.0 { "m" } else { "mm" }
}

/// Engraves a scale graduated `g`, `read_per_mm` read mm per instrument mm.
pub fn scale(s: &Scale, read_per_mm: f64, g: &Graduation, marks: &mut Vec<[Point2; 2]>, labels: &mut Vec<Label>) {
    let along = s.b - s.a;
    let len = along.length();
    let dir = along * (1.0 / len);
    let step_mm = g.step.value() / read_per_mm;
    let count = (len / step_mm + 1e-9).floor() as i64;
    let metres = g.figure.value() >= 1000.0;
    for i in 0..=count.min(4000) {
        let at = s.a + dir * (i as f64 * step_mm);
        let figured = i % g.every == 0;
        let long = if figured {
            LONG[2]
        } else if g.middle && i % (g.every / 2) == 0 {
            LONG[1]
        } else {
            LONG[0]
        };
        marks.push([at, at + s.inward * long]);
        if figured {
            let n = i / g.every * g.figure.m;
            let text = if metres { decimal(n, g.figure.e - 3) } else { decimal(n, g.figure.e) };
            let at = at + s.inward * (LONG[2] + 0.9 + EM / 2.0);
            labels.push(Label { at, em: EM, up: s.up, text });
        }
    }
}

/// Engraves a dial.
pub fn dial(d: &Dial, marks: &mut Vec<[Point2; 2]>, labels: &mut Vec<Label>) {
    let mut deg = d.from;
    while deg <= d.to {
        let u = angle::degree(deg);
        let long = if d.step >= 15 {
            if deg % 90 == 0 { 5.0 } else { 3.0 }
        } else if deg % 10 == 0 {
            6.0
        } else if deg % 5 == 0 {
            4.0
        } else {
            2.4
        };
        let rim = d.c + u * d.r;
        marks.push([rim, d.c + u * (d.r - long)]);
        if d.step == 1 && deg % 10 == 0 {
            labels.push(Label { at: d.c + u * (d.r - 9.0), em: 2.6, up: u, text: format!("{deg}") });
            let back = d.to - deg + d.from;
            labels.push(Label { at: d.c + u * (d.r - 14.0), em: 2.0, up: u, text: format!("{back}") });
        }
        deg += d.step;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn graduations_keep_ticks_and_figures_apart() {
        // A paper mm at 3.78 px: 2 mm ticks, figures each 20 mm with a middle tick at 10.
        let g = graduation(3.78).unwrap();
        assert_eq!((g.step, g.figure, g.every, g.middle), (Round { m: 2, e: 0 }, Round { m: 2, e: 1 }, 10, true));
        // 1:100 on the same screen: ticks each 200 mm, figures each 2 m.
        let g = graduation(0.0378).unwrap();
        assert_eq!((g.step.value(), g.figure.value()), (200.0, 2000.0));
        // Close in: tenths.
        let g = graduation(60.0).unwrap();
        assert_eq!((g.step, g.figure), (Round { m: 2, e: -1 }, Round { m: 1, e: 0 }));
        for k in [0.01, 0.3, 1.0, 2.5, 7.0, 33.0, 400.0] {
            let g = graduation(k).unwrap();
            assert!(g.step.value() * k >= TICK_PX && g.figure.value() * k >= FIGURE_PX, "{k}");
            assert!(g.figure.steps(g.step).is_some(), "{k}");
        }
    }

    #[test]
    fn figures_are_written_without_float_noise() {
        assert_eq!(decimal(25, -1), "2.5");
        assert_eq!(decimal(20, -1), "2");
        assert_eq!(decimal(5, -2), "0.05");
        assert_eq!(decimal(3, 2), "300");
        assert_eq!(decimal(0, -1), "0");
    }

    #[test]
    fn a_rule_at_one_to_fifty_is_figured_in_metres() {
        let s = Scale { a: Point2::ORIGIN, b: Point2::new(268.0, 0.0), inward: crate::Dir2::Y, up: crate::Dir2::Y };
        let (mut marks, mut labels) = (Vec::new(), Vec::new());
        // Glass mm at 3.78 px; 50 real mm per glass mm.
        let g = graduation(3.78 / 50.0).unwrap();
        scale(&s, 50.0, &g, &mut marks, &mut labels);
        assert_eq!(unit(&g), "m");
        let texts: Vec<&str> = labels.iter().map(|l| l.text.as_str()).take(3).collect();
        assert_eq!(texts, ["0", "1", "2"]);
        assert!(marks.len() > 20 && marks.len() < 200);
    }
}
