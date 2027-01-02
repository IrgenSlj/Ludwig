//! The numbers of a command by the hand that sets a pen (V628): where the tool in hand reads no size, Alt and a drag, and `[` and `]`, turn
//! the command's own numbers, on a drawing and in 3D, a fillet's radius or an extrusion's depth: sideways its first, up and down its second. A length goes as far as
//! the pointer does, on round steps; Shift makes them ten times finer. What it sets goes the way of a number typed
//! ([`Pad::set_number`]), so it is kept, refused and said in the same words. Esc puts it back.

use super::Pad;
use crate::Point2;
use crate::gesture::{Button, Phase, PointerInput};
use crate::tool::steady_step;
use crate::tool::talk::{Number, Setting, Talk, Unit, Val};
use ludwig_book::json::{Error, Fields, FromJson, Value};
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
    /// How much of the model or the sheet a px shows where it was pressed.
    per_px: f64,
    /// The number it turns, by its place among the settings, and what that was.
    of: Option<(usize, Option<f64>)>,
    /// It turns with the pointer going up, not to the right.
    upward: bool,
    /// Esc ended it: the rest of the contact changes nothing.
    spent: bool,
}

/// A step of the drag over a 3D view, where the page has the pointer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turned {
    phase: Phase,
    /// Screen px.
    at: Point2,
    /// How much of the model a px shows there.
    mm_per_px: f64,
    fine: bool,
}

impl FromJson for Turned {
    fn read(v: &Value) -> Result<Self, Error> {
        let f = Fields::of(v)?;
        let phase = match f.req::<String>("phase")?.as_str() {
            "down" => Phase::Down,
            "move" => Phase::Move,
            "up" => Phase::Up,
            "cancel" => Phase::Cancel,
            _ => return Err(Error::new("a number is turned by down, move, up or cancel")),
        };
        let mm_per_px: f64 = f.or("mm_per_px", 1.0)?;
        if !(mm_per_px.is_finite() && mm_per_px > 0.0) {
            return Err(Error::new("a px shows some of the model"));
        }
        Ok(Self { phase, at: f.req("at")?, mm_per_px, fine: f.or("fine", false)? })
    }
}

impl Pad {
    /// Whether Alt and a drag, and the brackets, turn a number of the command in hand.
    pub(super) fn has_numbers(&self) -> bool {
        self.entry.kind.sized(&self.style).is_none() && numbers(&self.talk()).next().is_some()
    }

    /// Takes the pointer of an Alt drag that turns a number; whether it was one.
    pub(super) fn turn_input(&mut self, e: &PointerInput) -> bool {
        if self.turning.is_none() {
            let take = e.phase == Phase::Down
                && e.mods.alt
                && matches!(e.button, Button::Primary | Button::Secondary)
                && self.recognizer.idle()
                && self.has_numbers();
            if !take {
                return false;
            }
        }
        self.turn_goes(e.id, e.phase, e.at, 1.0 / self.view.px_per_unit, e.mods.shift);
        true
    }

    /// The same over a 3D view.
    pub(super) fn turn_in_space(&mut self, t: &Turned) {
        if self.turning.is_some() || (t.phase == Phase::Down && self.has_numbers()) {
            self.turn_goes(0, t.phase, t.at, t.mm_per_px, t.fine);
        }
    }

    fn turn_goes(&mut self, id: u32, phase: Phase, at: Point2, per_px: f64, fine: bool) {
        let Some(mut t) = self.turning.take() else {
            self.turning = Some(Turn { id, from: at, per_px, of: None, upward: false, spent: false });
            return;
        };
        let ours = id == t.id;
        if ours && phase == Phase::Move && !t.spent {
            self.turn_number(&mut t, at, fine);
        }
        if !ours || !matches!(phase, Phase::Up | Phase::Cancel) {
            self.turning = Some(t);
        } else if phase == Phase::Cancel && !t.spent {
            self.turn_back(&t);
        }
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
        let to = number_at(number, was, px, t.per_px, fine);
        if Some(to) != number.now && number.takes(to) {
            let _ = self.set_number(&talk, i, Worked { n: to, length: false });
        }
    }

    /// `[` or `]` where the tool reads no size: its first number a step down or up.
    pub(super) fn step_number(&mut self, up: bool) {
        let talk = self.talk();
        let Some((i, number)) = numbers(&talk).next() else { return };
        let step = number_step(number, 1.0 / self.view.px_per_unit);
        let to = ((number.now.unwrap_or(0.0) / step).round() + if up { 1.0 } else { -1.0 }) * step;
        // Below the least there is nothing to say: it is as small as it can be.
        if number.takes(to) {
            let _ = self.set_number(&talk, i, Worked { n: to, length: false });
        }
    }
}

/// `was`, so many screen px further.
fn number_at(number: &Number, was: Option<f64>, px: f64, per_px: f64, fine: bool) -> f64 {
    let step = number_step(number, per_px);
    let by = if number.unit == Unit::Length { px * per_px } else { (px / STEP_PX).trunc() * step };
    let finer = if fine && number.unit != Unit::Count { FINER } else { 1.0 };
    let (by, step) = (by * finer, step * finer);
    let to = ((was.unwrap_or(0.0) + by) / step).round() * step;
    number.least.map_or(to, |least| to.max(least))
}

/// The round step it goes by.
fn number_step(number: &Number, per_px: f64) -> f64 {
    match number.unit {
        Unit::Length => steady_step(per_px),
        Unit::Angle => 5.0,
        Unit::Count | Unit::Scale | Unit::Times => 1.0,
    }
}

/// The numbers a command lists, each with its place among the settings.
fn numbers(talk: &Talk) -> impl Iterator<Item = (usize, &Number)> {
    talk.settings.iter().enumerate().filter_map(|(i, s)| match &s.value {
        Val::Number(n) => Some((i, n)),
        _ => None,
    })
}
