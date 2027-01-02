//! The keys that painters' hands know (V624): two digits typed fast are one percent, for the opacity and with Alt for how much a stroke is
//! steadied; comma and point go through the drawing tools; and Shift with a click draws straight from where the last stroke ended.
//! Alt with a drag or a click is [`super::tune`]'s.

use super::Pad;
use crate::Point2;
use crate::gesture::Point;
use crate::tool::catalogue::Kind;
use crate::tool::{Aim, Event};
use ludwig_book::model::SheetId;
use ludwig_book::pen::{Change, Opacity};

/// Within this of a digit the next one makes a percent of both, ms.
const FAST_MS: f64 = 600.0;
/// A straight line is laid as a hand would: a point each so many screen px, at so many px a ms, pressed half.
const STEP_PX: f64 = 4.0;
const PX_PER_MS: f64 = 1.0;
const PRESSED: f64 = 0.5;

/// What the keys go on from.
#[derive(Clone, Debug)]
pub(super) struct Painter {
    /// The setting "Painter's keys": off, a click with Shift is a dot, one with Alt nothing, and each digit stands alone.
    pub(super) on: bool,
    /// The digit before: which key it was for, and when.
    digit: Option<(Of, u32, f64)>,
    /// Where the last stroke ended.
    ended: Option<(SheetId, Point2)>,
}

impl Default for Painter {
    fn default() -> Self {
        Self { on: true, digit: None, ended: None }
    }
}

/// What a digit sets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Of {
    Opacity,
    Steadiness,
}

/// Which of the drawing tools comes.
#[derive(Clone, Copy, Debug)]
pub(super) enum To {
    First,
    Before,
    Next,
    Last,
}

impl Pad {
    /// A digit: tens, 0 for all; typed fast after another, the percent of both.
    pub(super) fn digit(&mut self, of: Of, key: &str) {
        let Some(digit) = key.chars().next_back().and_then(|c| c.to_digit(10)) else { return };
        let now = self.now_ms;
        let first = self.painter.digit.take().filter(|d| self.painter.on && d.0 == of && now - d.2 < FAST_MS);
        let percent = match first {
            Some((_, 0, _)) if digit == 0 => return,
            Some((_, tens, _)) => tens * 10 + digit,
            None => {
                self.painter.digit = Some((of, digit, now));
                if digit == 0 { 100 } else { digit * 10 }
            }
        };
        match of {
            Of::Opacity => {
                // Fainter than the faintest is the faintest.
                if let Some(o) = Opacity::new(f64::from(percent.max(10)) / 100.0) {
                    self.change(Change::Opacity(o));
                }
            }
            Of::Steadiness => {
                self.stabilization = Some(percent);
                self.changed.chrome = true;
                self.report(format!("Smoothing {percent} %"));
            }
        }
    }

    /// Takes another of the drawing tools, in the order of their key; past the last comes the first.
    pub(super) fn medium(&mut self, to: To) {
        let Some(group) = self.mode.profile().draws else { return };
        let rows: Vec<_> =
            group.rows.iter().map(|c| c.id).filter(|id| self.catalogue.find_in(self.mode, id).is_some()).collect();
        let Some(last) = rows.len().checked_sub(1) else { return };
        let at = rows.iter().position(|id| *id == self.entry.id);
        let next = match to {
            To::First => 0,
            To::Last => last,
            To::Next => at.map_or(0, |i| if i == last { 0 } else { i + 1 }),
            To::Before => at.map_or(last, |i| i.checked_sub(1).unwrap_or(last)),
        };
        if at != Some(next)
            && let Err(e) = self.pick(rows[next])
        {
            self.refuse(e.to_string());
        }
    }

    /// A stroke ends. A click with Shift, which would be a dot, lays a straight line from where the last one ended. Whether it did.
    pub(super) fn straight(&mut self, ev: &Event) -> bool {
        let Event::End { p, tap } = *ev else { return false };
        if self.entry.kind != Kind::Freehand {
            return false;
        }
        let was = self.painter.ended.replace((self.sheet.clone(), p.at)).filter(|_| self.painter.on);
        let Some((_, from)) =
            was.filter(|(sheet, from)| tap == Some(1) && p.mods.shift && *sheet == self.sheet && *from != p.at)
        else {
            return false;
        };
        self.feed(Event::Cancel, Aim::default());
        self.let_go();
        let px = from.distance(p.at) * self.view.px_per_unit;
        let steps = (px / STEP_PX).ceil().max(1.0);
        let on = |i: f64| {
            let t = i / steps;
            Point { at: from + (p.at - from) * t, pressure: PRESSED, t_ms: p.t_ms - (1.0 - t) * px / PX_PER_MS, ..p }
        };
        self.feed(Event::Begin { p: on(0.0), count: 1, latched: false }, Aim::default());
        for i in 1..steps as u32 {
            self.feed(Event::Move { p: on(f64::from(i)) }, Aim::default());
        }
        self.feed(Event::End { p: on(steps), tap: None }, Aim::default());
        true
    }
}
