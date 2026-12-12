//! Multi-tap recognition and the pen latch, as pure state machines fed with pointer events.
//!
//! [`Taps`] counts presses: a press counts on from the last one when it comes soon enough, near enough, from the
//! same kind of pointer, and the last press stayed a tap. A press that moves past the slop becomes a drag; it is
//! never a tap and never discarded. Actions on a count of two fire at the press itself; a single-tap action that a
//! double tap would contradict waits for [`Taps::settle`], which reports a series once its interval has passed
//! with no new press. Times are ms, positions screen px; the caller supplies both, so a recorded trace replays
//! to the same result.
//!
//! [`Latch`] is the pen: a double tap puts it down (drawing follows the pointer, pressed or not) and a press or a
//! double tap, per [`LiftOn`], lifts it. A release never lifts it.

use crate::Point2;

/// The kind of pointer, which sets how loose a tap may be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pointer {
    Mouse,
    Pen,
    Touch,
}

/// Tap limits for one kind of pointer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TapRules {
    /// Longest time from one press to the next in a series, ms.
    pub interval_ms: f64,
    /// Farthest one press may be from the last in a series, px.
    pub radius_px: f64,
    /// Farthest a press may move and still be a tap, px.
    pub slop_px: f64,
}

impl TapRules {
    /// The desktop default interval (500 ms) and radii for a fine or a coarse pointer.
    pub fn of(pointer: Pointer) -> Self {
        match pointer {
            Pointer::Mouse => Self { interval_ms: 500.0, radius_px: 24.0, slop_px: 6.0 },
            Pointer::Pen | Pointer::Touch => Self { interval_ms: 500.0, radius_px: 40.0, slop_px: 10.0 },
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Press {
    pointer: Pointer,
    rules: TapRules,
    t_ms: f64,
    at: Point2,
    count: u32,
    /// Still within the slop.
    tap: bool,
    held: bool,
}

/// Counts taps for one pointer stream.
#[derive(Clone, Debug, Default)]
pub struct Taps {
    last: Option<Press>,
}

impl Taps {
    pub fn new() -> Self {
        Self::default()
    }

    /// A press, with the rules for its pointer. Returns its place in the series: 1 for a first press, 2 for the
    /// second of a double tap, and so on.
    pub fn down_with(&mut self, rules: TapRules, pointer: Pointer, t_ms: f64, at: Point2) -> u32 {
        let count = match self.last {
            Some(l)
                if l.tap
                    && !l.held
                    && l.pointer == pointer
                    && t_ms - l.t_ms <= rules.interval_ms
                    && at.distance(l.at) <= rules.radius_px =>
            {
                l.count + 1
            }
            _ => 1,
        };
        self.last = Some(Press { pointer, rules, t_ms, at, count, tap: true, held: true });
        count
    }

    /// A press with the default rules for its pointer.
    pub fn down(&mut self, pointer: Pointer, t_ms: f64, at: Point2) -> u32 {
        self.down_with(TapRules::of(pointer), pointer, t_ms, at)
    }

    /// Movement while pressed. Returns true once the press has become a drag.
    pub fn moved(&mut self, at: Point2) -> bool {
        match &mut self.last {
            Some(p) if p.held => {
                if at.distance(p.at) > p.rules.slop_px {
                    p.tap = false;
                }
                !p.tap
            }
            _ => false,
        }
    }

    /// The release. Returns the press's count if it was a tap, `None` if it was a drag.
    pub fn up(&mut self) -> Option<u32> {
        let p = self.last.as_mut()?;
        p.held = false;
        p.tap.then_some(p.count)
    }

    /// Whether a series is open: [`Taps::settle`] still has something to report or forget.
    pub fn pending(&self) -> bool {
        self.last.is_some()
    }

    /// Once the interval after the last press has passed with nothing pressed, the final count of a tap series
    /// (then forgotten). `None` while a series may still grow, or when it ended in a drag.
    pub fn settle(&mut self, t_ms: f64) -> Option<u32> {
        let p = self.last?;
        if p.held || t_ms - p.t_ms <= p.rules.interval_ms {
            return None;
        }
        self.last = None;
        p.tap.then_some(p.count)
    }
}

/// What lifts a latched pen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LiftOn {
    /// Any new press: a single tap or click stops the pen. The owner's choice, so the default.
    #[default]
    Press,
    /// A double tap only; a single press while down keeps drawing (a setting, for hands that tap by accident).
    DoubleTap,
}

crate::json::names!(LiftOn { Press: "press", DoubleTap: "double_tap" });

/// What a press does to the pen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PenStep {
    /// The pen goes down here; a stroke starts at the press.
    Down,
    /// The pen lifts; the stroke so far is kept.
    Up,
    /// No change. While down, the press is part of the stroke.
    Same,
}

/// The pen latch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Latch {
    pub down: bool,
    pub lift: LiftOn,
}

impl Latch {
    pub fn new(lift: LiftOn) -> Self {
        Self { down: false, lift }
    }

    /// Feed each press's count from [`Taps`].
    pub fn press(&mut self, count: u32) -> PenStep {
        let step = match (self.down, self.lift, count) {
            (false, _, 2) => PenStep::Down,
            (true, LiftOn::Press, _) => PenStep::Up,
            // Even counts only: the third tap of the series that put the pen down is not a new double tap.
            (true, LiftOn::DoubleTap, n) if n % 2 == 0 => PenStep::Up,
            _ => PenStep::Same,
        };
        match step {
            PenStep::Down => self.down = true,
            PenStep::Up => self.down = false,
            PenStep::Same => {}
        }
        step
    }
}
