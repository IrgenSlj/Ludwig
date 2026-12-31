//! Multi-tap recognition and the pen latch, as pure state machines fed with pointer events.
//!
//! [`Taps`] counts presses: a press counts on from the last one when it comes soon enough after that one's release,
//! near enough, from the same kind of pointer, and the last press stayed a tap. The gap is timed from release to
//! press, so a slow hand that holds each click longer still pairs; a press that moves past the slop becomes a drag,
//! never a tap and never discarded. The system's own click count, when the client has one, is a second opinion:
//! it pairs a press that the rules here would have missed.
//!
//! Actions on a count of two fire at the press itself; a single-tap action that a double tap would contradict waits
//! for [`Taps::settle`], which reports a series once its interval has passed after the last release with no new
//! press. Times are ms, positions screen px; the caller supplies both, so a recorded trace replays to the same
//! result.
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

/// How far past its ink a thing is still under the pointer, screen px. A finger reaches farther, but what lies this near
/// comes first with it too.
pub const NEAR_PX: f64 = 6.0;

impl Pointer {
    /// How far past its ink a thing is still picked, screen px. The one reach of every tool that picks whole things.
    pub fn reach_px(self) -> f64 {
        if self == Self::Touch { 20.0 } else { NEAR_PX }
    }

    /// How far from the pointer an exact target or a curve may lie, screen px. The one reach of every tool that picks these.
    pub fn aperture_px(self) -> f64 {
        if self == Self::Touch { 20.0 } else { 10.0 }
    }

    /// How far a press may stray and still move nothing, screen px.
    pub fn slop_px(self) -> f64 {
        if self == Self::Touch { TapRules::of(self).slop_px } else { 3.0 }
    }
}

/// The default gap from a release to the next press of a series, ms: the desktop systems' usual double-click time.
pub const TAP_GAP_MS: f64 = 500.0;
/// The range a client may set the gap to.
pub const TAP_GAP_RANGE: (f64, f64) = (250.0, 1200.0);
/// The longest gap over which the system's click count is believed.
const SYSTEM_GAP_MS: f64 = 2000.0;

/// Tap limits for one kind of pointer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TapRules {
    /// Longest gap from one release to the next press in a series, ms.
    pub interval_ms: f64,
    /// Farthest one press may be from the last in a series, px.
    pub radius_px: f64,
    /// Farthest a press may move and still be a tap, px.
    pub slop_px: f64,
}

impl TapRules {
    /// The default gap and the radii for a fine or a coarse pointer.
    pub fn of(pointer: Pointer) -> Self {
        Self::with_gap(pointer, TAP_GAP_MS)
    }

    /// The radii for `pointer` with a gap of `gap_ms`, held to [`TAP_GAP_RANGE`].
    pub fn with_gap(pointer: Pointer, gap_ms: f64) -> Self {
        let interval_ms = if gap_ms.is_finite() { gap_ms.clamp(TAP_GAP_RANGE.0, TAP_GAP_RANGE.1) } else { TAP_GAP_MS };
        match pointer {
            Pointer::Mouse => Self { interval_ms, radius_px: 24.0, slop_px: 6.0 },
            Pointer::Pen | Pointer::Touch => Self { interval_ms, radius_px: 40.0, slop_px: 10.0 },
        }
    }
}

/// How near a quick press must lie to the one before to be the second tap of a double one: the active tool's choice.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pairs {
    /// As near as [`TapRules`] says.
    #[default]
    Near,
    /// On the same place, for a tool that takes a place with each press and ends by a double tap: a mouse's second press
    /// that strays farther than a tap may is another place. A finger and a pen stray more, and pair as near as ever.
    Same,
    /// Never: each press is a place of its own.
    Never,
}

impl Pairs {
    /// The rules of a press under it.
    pub(crate) fn of(self, rules: TapRules, pointer: Pointer) -> TapRules {
        match self {
            Self::Same if pointer == Pointer::Mouse => TapRules { radius_px: rules.slop_px, ..rules },
            Self::Near | Self::Same => rules,
            Self::Never => TapRules { radius_px: -1.0, ..rules },
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Press {
    pointer: Pointer,
    rules: TapRules,
    /// When it was released; while held, when it was pressed.
    t_ms: f64,
    at: Point2,
    count: u32,
    /// Still within the slop.
    tap: bool,
    held: bool,
    /// [`Taps::settle`] has reported or dropped its series.
    settled: bool,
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

    /// A press, with the rules for its pointer and the system's click count for it (0 when the client has none).
    /// Returns its place in the series: 1 for a first press, 2 for the second of a double tap, and so on.
    pub fn down_with(&mut self, rules: TapRules, pointer: Pointer, t_ms: f64, at: Point2, system: u32) -> u32 {
        let count = match self.last {
            Some(l) if !l.held && l.pointer == pointer && at.distance(l.at) <= rules.radius_px => {
                let gap = t_ms - l.t_ms;
                let ours = l.tap && !l.settled && gap <= rules.interval_ms;
                let theirs = system >= 2 && gap <= SYSTEM_GAP_MS;
                if ours || theirs { l.count + 1 } else { 1 }
            }
            _ => 1,
        };
        self.last = Some(Press { pointer, rules, t_ms, at, count, tap: true, held: true, settled: false });
        count
    }

    /// A press with the default rules for its pointer and no system count.
    pub fn down(&mut self, pointer: Pointer, t_ms: f64, at: Point2) -> u32 {
        self.down_with(TapRules::of(pointer), pointer, t_ms, at, 0)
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

    /// The release at `t_ms`. Returns the press's count if it was a tap, `None` if it was a drag.
    pub fn up(&mut self, t_ms: f64) -> Option<u32> {
        let p = self.last.as_mut()?;
        if p.held {
            p.held = false;
            p.t_ms = p.t_ms.max(t_ms);
        }
        p.tap.then_some(p.count)
    }

    /// Whether a series is open: [`Taps::settle`] still has something to report.
    pub fn pending(&self) -> bool {
        self.last.is_some_and(|p| !p.settled)
    }

    /// Once the interval after the last release has passed with nothing pressed, the final count of a tap series
    /// (reported once). `None` while a series may still grow, or when it ended in a drag. The press is kept, so
    /// the system's click count can still pair the next press with it.
    pub fn settle(&mut self, t_ms: f64) -> Option<u32> {
        let p = self.last.as_mut()?;
        if p.settled || p.held || t_ms - p.t_ms <= p.rules.interval_ms {
            return None;
        }
        p.settled = true;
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

ludwig_book::json::names!(LiftOn { Press: "press", DoubleTap: "double_tap" });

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
