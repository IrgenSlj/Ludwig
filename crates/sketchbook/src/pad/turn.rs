//! The numbers of a command by the hand that sets a pen (V628): where the tool in hand reads no size, Alt and a drag, and `[` and `]`, turn
//! the command's own numbers, a fillet's radius or an extrusion's depth: sideways its first, up and down its second. A length goes as far as
//! the pointer does, on round steps; Shift makes them ten times finer. What it sets goes the way of a number typed
//! ([`Pad::set_number`]), so it is kept, refused and said in the same words. Esc puts it back.

use super::Pad;
use crate::Point2;
use crate::gesture::{Button, Phase, PointerInput};
use crate::tool::steady_step;
use crate::tool::talk::{Number, Setting, Talk, Unit, Val};

use ludwig_book::measure::Worked;

/// Screen px a drag moves before it takes a number.
const DECIDE_PX: f64 = 6.0;
/// Screen px to one step of what is no length.
const STEP_PX: f64 = 16.0;
/// What Shift makes of a step.
const FINER: f64 = 0.1;

/// A drag under way.
#[derive(Clone, Debug)]
pub(super) struct Turn {
    id: u32,
    /// The press, screen px.
    from: Point2,
    /// The number it turns, by its place among the settings, and what that was.
    of: Option<(usize, Option<f64>)>,
    /// It turns with the pointer going up, not to the right.
    upward: bool,
    /// Esc ended it: the rest of the contact changes nothing.
    spent: bool,
}

impl Pad {
    /// Takes the pointer of an Alt drag that turns a number; whether it was one.
    pub(super) fn turn_input(&mut self, e: &PointerInput) -> bool {
        let Some(mut t) = self.turning.take() else {
            let take = e.phase == Phase::Down
                && e.mods.alt
                && matches!(e.button, Button::Primary | Button::Secondary)
                && self.recognizer.idle()
                && self.entry.kind.sized(&self.style).is_none()
                && numbers(&self.talk()).next().is_some();
            if take {
                self.turning = Some(Turn { id: e.id, from: e.at, of: None, upward: false, spent: false });
            }
            return take;
        };
        let ours = e.id == t.id;
        if ours && e.phase == Phase::Move && !t.spent {
            self.turn_number(&mut t, e.at, e.mods.shift);
        }
        if !ours || !matches!(e.phase, Phase::Up | Phase::Cancel) {
            self.turning = Some(t);
        } else if e.phase == Phase::Cancel {
            self.turn_back(&t);
        }
        true
    }

    /// Esc during a drag: the number it began with comes back. Whether there was one.
    pub(super) fn turn_restore(&mut self) -> bool {
        let Some(t) = self.turning.take_if(|t| !t.spent) else { return false };
        self.turn_back(&t);
        self.turning = Some(Turn { spent: true, ..t });
        true
    }

    fn turn_back(&mut self, t: &Turn) {
        if let Some((i, was)) = t.of {
            self.type_number(i, was);
            self.keep_settings();
        }
    }

    fn turn_number(&mut self, t: &mut Turn, at: Point2, fine: bool) {
        let d = at - t.from;
        let talk = self.talk();
        if t.of.is_none() {
            if d.length() < DECIDE_PX {
                return;
            }
            let mut all = numbers(&talk);
            let first = all.next();
            t.upward = d.y.abs() > d.x.abs();
            // With one number alone both ways turn it.
            let Some((i, number)) = (if t.upward { all.next().or(first) } else { first }) else { return };
            t.of = Some((i, number.now));
        }
        let Some((i, was)) = t.of else { return };
        let Some(Setting { value: Val::Number(number), .. }) = talk.settings.get(i) else { return };
        let px = if t.upward { -d.y } else { d.x };
        let to = self.number_at(number, was, px, fine);
        if Some(to) != number.now && number.takes(to) {
            let _ = self.set_number(&talk, i, Worked { n: to, length: false });
        }
    }

    /// `was`, so many screen px further.
    fn number_at(&self, number: &Number, was: Option<f64>, px: f64, fine: bool) -> f64 {
        let units_per_px = 1.0 / self.view.px_per_unit;
        let to = match number.unit {
            Unit::Length => px * units_per_px,
            _ => (px / STEP_PX).trunc() * self.number_step(number),
        };
        let step = self.number_step(number) * if fine && number.unit != Unit::Count { FINER } else { 1.0 };
        let by = if fine { to * FINER } else { to };
        let to = ((was.unwrap_or(0.0) + by) / step).round() * step;
        number.least.map_or(to, |least| to.max(least))
    }

    /// The round step it goes by.
    fn number_step(&self, number: &Number) -> f64 {
        match number.unit {
            Unit::Length => steady_step(1.0 / self.view.px_per_unit),
            Unit::Angle => 5.0,
            Unit::Count | Unit::Scale | Unit::Times => 1.0,
        }
    }

    /// `[` or `]` where the tool reads no size: its first number a step down or up.
    pub(super) fn step_number(&mut self, up: bool) {
        let talk = self.talk();
        let Some((i, number)) = numbers(&talk).next() else { return };
        let step = self.number_step(number);
        let to = ((number.now.unwrap_or(0.0) / step).round() + if up { 1.0 } else { -1.0 }) * step;
        // Below the least there is nothing to say: it is as small as it can be.
        if number.takes(to) {
            let _ = self.set_number(&talk, i, Worked { n: to, length: false });
        }
    }
}

/// The numbers a command lists, each with its place among the settings.
fn numbers(talk: &Talk) -> impl Iterator<Item = (usize, &Number)> {
    talk.settings.iter().enumerate().filter_map(|(i, s)| match &s.value {
        Val::Number(n) => Some((i, n)),
        _ => None,
    })
}
