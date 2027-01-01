//! From raw pointer input to gestures: contacts, taps, the pen latch, and view moves.
//!
//! [`Recognizer`] is a state machine over [`PointerInput`]s in screen px. It owns the [`Taps`] counter and the
//! [`Latch`], so every tool sees the same timing. It emits [`Gesture`]s, still in screen px: the pad converts them
//! to sheet units once. Time arrives with each input; the recognizer has no clock, so a recorded session replays
//! to the same gestures.
//!
//! - One pointer pressed is a contact: [`Gesture::Begin`], [`Gesture::Move`]s, [`Gesture::End`].
//! - With the latch on, a double tap keeps the contact after the release: hover moves draw until a press (or a
//!   double tap, per [`LiftOn`]) ends it. The press that lifts the pen is swallowed, and so is any press that
//!   pairs with it: a double click to stop is a stop, never a new latch or a dot.
//! - A second touch turns the contact into a pinch. A contact that never left the slop is cancelled; one that
//!   moved ends and is kept, so a drawn line is never lost.
//! - The middle button pans; a mouse's right button that is dragged scrolls, straight along one side of the screen at a
//!   time (V318), and pressed with Shift it zooms about where it went down (V518). While a pen is down, touches are
//!   ignored (the palm).

use crate::taps::{Latch, LiftOn, Pairs, PenStep, Pointer, TAP_GAP_MS, TapRules, Taps};
use crate::{Point2, Vec2};
use ludwig_book::view::Viewport;
use ludwig_book::within::Within;

/// How long a timer tick waits past a series' gap before settling it, ms: a bound on how late a press may reach the
/// pad after the time it carries (a busy page, a frame being drawn).
pub const SETTLE_GRACE_MS: f64 = 120.0;
/// So much later than it happened a move of the hand may come, at the frame it belongs to, ms.
const LATE_MS: f64 = 30.0;
/// How often a hand that rests is asked for again, ms.
const RESTS_MS: f64 = 25.0;

/// Where a press lands among the keys at rest, as the page lays them out (B20).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Resting {
    #[default]
    Clear,
    /// Near a resting group of keys.
    Near,
    /// On a resting key's own place.
    On,
}

/// What a pointer event is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Down,
    Move,
    Up,
    Cancel,
}

/// The button a press is made with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Button {
    #[default]
    Primary,
    /// Pans the view.
    Middle,
    Secondary,
    /// The eraser end of a pen.
    Eraser,
}

/// Modifier keys held during an event.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mods {
    pub shift: bool,
    pub alt: bool,
    /// Control, or Command on a Mac.
    pub ctrl: bool,
}

impl Mods {
    /// From a bit set: 1 shift, 2 alt, 4 ctrl.
    pub fn from_bits(bits: u32) -> Self {
        Self { shift: bits & 1 != 0, alt: bits & 2 != 0, ctrl: bits & 4 != 0 }
    }
}

/// One pointer event as the device reported it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointerInput {
    pub phase: Phase,
    pub pointer: Pointer,
    /// The pointer's id; each touch has its own.
    pub id: u32,
    pub button: Button,
    /// Screen px, y down.
    pub at: Point2,
    /// 0..=1 as reported; a mouse reports a constant.
    pub pressure: f64,
    /// Angle from upright, degrees.
    pub tilt_deg: f64,
    /// Which way its upper end leans, degrees from screen right, clockwise as the screen shows it.
    pub toward_deg: f64,
    pub t_ms: f64,
    pub mods: Mods,
    /// For a press, the system's click count when the client has one (0 when not): a second opinion on a series.
    pub clicks: u32,
    /// For a press, where it lands among the resting keys.
    pub resting: Resting,
}

/// A position with what the pen reported there. Screen px in a [`Gesture`]; sheet units once the pad converts it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub at: Point2,
    pub pressure: f64,
    pub tilt_deg: f64,
    /// As [`PointerInput::toward_deg`], on a sheet too.
    pub toward_deg: f64,
    pub t_ms: f64,
    pub pointer: Pointer,
    pub mods: Mods,
}

impl Point {
    pub(crate) fn of(e: &PointerInput) -> Self {
        let PointerInput { at, pressure, tilt_deg, toward_deg, t_ms, pointer, mods, .. } = *e;
        Self { at, pressure, tilt_deg, toward_deg, t_ms, pointer, mods }
    }
}

/// A change of view, in screen px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ViewMove {
    /// Drag the sheet by this offset.
    Pan(Vec2),
    /// Zoom by `k` about a screen point.
    Zoom { about: Point2, k: f64 },
}

impl ViewMove {
    /// A wheel or trackpad scroll at a screen point: Ctrl zooms about the point, otherwise the sheet pans.
    pub(crate) fn wheel(at: Point2, delta: Point2, mods: Mods) -> Self {
        if mods.ctrl { Self::closer(at, delta.y, 0.002) } else { Self::Pan(Vec2::new(-delta.x, -delta.y)) }
    }

    /// A mouse's wheel turned at a screen point (V287, V288): it zooms about the point, by as much as in 3D (`pointer3d.js`). With
    /// Shift the sheet goes up and down and with Alt sideways, as far as the scroll says; a wheel pushed to a side moves it there.
    pub(crate) fn notch(at: Point2, delta: Point2, mods: Mods) -> Self {
        let turned = if delta.y == 0.0 { delta.x } else { delta.y }; // with Shift some systems call a turn a push
        if mods.shift {
            Self::Pan(Vec2::new(0.0, -turned))
        } else if mods.alt || delta.y == 0.0 {
            Self::Pan(Vec2::new(-turned, 0.0))
        } else {
            Self::closer(at, turned, 0.0015)
        }
    }

    /// A hand that drags up or down to zoom, by so many px `down`, as fast as on the zoom key (`zoom.js`) and in 3D.
    fn drawn(about: Point2, down: f64) -> Self {
        Self::closer(about, down, 1.0 / 160.0)
    }

    /// Closer for a scroll up, `by` for each px, and as much farther for one down.
    fn closer(about: Point2, scroll: f64, by: f64) -> Self {
        let k = 1.0 + scroll.abs() * by;
        Self::Zoom { about, k: if scroll < 0.0 { k } else { 1.0 / k } }
    }

    /// The view after the move.
    pub(crate) fn of(self, view: Viewport) -> Viewport {
        match self {
            Self::Pan(d) => view.pan(d),
            Self::Zoom { about, k } => {
                view.zoom_about(about, k.within(1e-6 / view.px_per_unit, 1e6 / view.px_per_unit))
            }
        }
    }
}

/// What the recognizer reports.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gesture {
    /// A contact begins: a press, or (`latched`) the press of a double tap that put the pen down. `count` is the
    /// press's place in its tap series.
    Begin {
        p: Point,
        count: u32,
        latched: bool,
    },
    /// The contact moves, pressed or latched.
    Move {
        p: Point,
    },
    /// The contact ends and is kept. `tap` is the series count when it never left the slop.
    End {
        p: Point,
        tap: Option<u32>,
    },
    /// The contact is void: it was still a tap when a pinch took over.
    Cancel,
    /// A tap series is over: `count` taps, the last at `at`.
    Settled {
        count: u32,
        at: Point2,
    },
    /// The pointer moves with no contact.
    Hover {
        p: Point,
    },
    View(ViewMove),
    /// A quick secondary click (the right button, two fingers on a trackpad): finishes and leaves the command, and at rest
    /// starts the last one again (B25, V438); two fingers open the keys that fit what is chosen (V246). Never a contact: it draws nothing.
    Aside {
        at: Point2,
    },
    /// The secondary button held, or two `fingers` tapped on glass: the values the tool reads come to the pointer (C7).
    Values {
        at: Point2,
        fingers: bool,
    },
}

/// Longest two fingers may rest on glass and still be a tap, ms.
pub const TWO_TAP_MS: f64 = 350.0;

/// From here on a secondary press is held, no click, ms.
pub const HOLD_MS: f64 = 450.0;

/// A secondary press: its moves are ignored, but for a mouse's that goes past the slop, which drags the sheet.
#[derive(Clone, Copy, Debug)]
struct Aside {
    id: u32,
    at: Point2,
    t_ms: f64,
    /// It was held long enough to count as such, and its release says nothing more.
    held: bool,
    /// Shift was down with it: dragged it zooms.
    zooms: bool,
}

impl Aside {
    /// The drag it becomes, from where it went down.
    fn drag(self) -> Drag {
        let does = if self.zooms { Does::Zooms(self.at) } else { Does::Scrolls(Straight::default()) };
        Drag { id: self.id, last: self.at, does }
    }
}

/// What a button that drags does with the sheet.
#[derive(Clone, Copy, Debug)]
enum Does {
    /// The middle one.
    Pans,
    /// The right one.
    Scrolls(Straight),
    /// The right one with Shift, about the point where it went down.
    Zooms(Point2),
}

/// A drag of the sheet by a button.
#[derive(Clone, Copy, Debug)]
struct Drag {
    id: u32,
    last: Point2,
    does: Does,
}

/// Which way a hand scrolls: along the side of the screen that the last stretch of its way lies along.
#[derive(Clone, Copy, Debug, Default)]
struct Straight {
    /// That stretch, px, where what is long ago counts ever less.
    way: Vec2,
    upright: bool,
}

impl Straight {
    /// How long the stretch is, px: as far as the hand goes before it is seen to have turned.
    const STRETCH: f64 = 24.0;
    /// How many times as far across as along it must have gone.
    const TURNED: f64 = 2.0;

    /// What of a move `by` scrolls.
    fn along(&mut self, by: Vec2) -> Vec2 {
        let began = self.way == Vec2::default();
        self.way = self.way * (Self::STRETCH / (Self::STRETCH + by.length())) + by;
        let (across, up) = (self.way.x.abs(), self.way.y.abs());
        let turned = if began { 1.0 } else { Self::TURNED };
        self.upright = if self.upright { across <= up * turned } else { up > across * turned };
        if self.upright { Vec2::new(0.0, by.y) } else { Vec2::new(by.x, 0.0) }
    }
}

#[derive(Clone, Copy, Debug)]
struct Contact {
    id: u32,
    pointer: Pointer,
    latched: bool,
    /// The physical press that belongs to this contact is still down.
    pressed: bool,
    last: Point,
}

#[derive(Clone, Copy, Debug)]
struct Pinch {
    a: (u32, Point2),
    b: (u32, Point2),
    /// When it began and the fingers' first places, while it can still be a two-finger tap.
    tap: Option<(f64, Point2, Point2)>,
}

/// The gesture state machine for one canvas.
#[derive(Clone, Debug, Default)]
pub struct Recognizer {
    taps: Taps,
    latch: Latch,
    /// Whether a double tap latches the pen (the active tool's choice).
    pub latching: bool,
    /// Whether a contact that rests goes on moving, in time (the active tool's choice).
    pub goes_on: bool,
    /// What makes a second press a double tap (the active tool's choice).
    pub pairs: Pairs,
    /// The longest gap from a release to the next press of a tap series, ms.
    pub gap_ms: f64,
    /// The pen was just lifted: a press that pairs with the lifting press belongs to the stop.
    stopping: bool,
    contact: Option<Contact>,
    pinch: Option<Pinch>,
    /// Touches down that are not the contact.
    touches: Vec<(u32, Point2)>,
    pan: Option<Drag>,
    aside: Option<Aside>,
    /// A press consumed by lifting the pen or ending a pinch; its moves and release are ignored.
    swallowed: Option<u32>,
    last_press: Point2,
}

impl Recognizer {
    pub fn new(lift: LiftOn) -> Self {
        Self { latch: Latch::new(lift), latching: true, gap_ms: TAP_GAP_MS, ..Self::default() }
    }

    /// Whether the pen is latched down.
    pub fn latched(&self) -> bool {
        self.latch.down
    }

    /// Whether nothing is down: no contact (nor a latched pen), pinch, pan or stray touch.
    pub fn idle(&self) -> bool {
        self.contact.is_none() && self.pinch.is_none() && self.pan.is_none() && self.touches.is_empty()
    }

    /// Whether a button drags the sheet.
    pub fn panning(&self) -> bool {
        self.pan.is_some()
    }

    /// The wheel is rolled: whether the right button is down, whose release is no click then. It is held, and scrolls.
    pub(crate) fn rolled(&mut self) -> bool {
        if let Some(a) = self.aside.take() {
            self.pan = Some(a.drag());
        }
        self.pan.is_some_and(|d| !matches!(d.does, Does::Pans))
    }

    /// Whether a tap series is open, a secondary press not yet held, or a mark goes on with time: the caller keeps sending ticks until it settles.
    pub fn pending(&self) -> bool {
        self.taps.pending() || self.aside.is_some_and(|a| !a.held) || self.goes_on && self.contact.is_some()
    }

    pub fn set_lift(&mut self, lift: LiftOn) {
        self.latch.lift = lift;
    }

    /// Time passes with no input, by a clock that may run ahead of input still on its way: a series settles only
    /// [`SETTLE_GRACE_MS`] later than an input at the same time would settle it, so a second press that is late to
    /// arrive still pairs.
    pub fn tick(&mut self, t_ms: f64, out: &mut Vec<Gesture>) {
        self.settle(t_ms - SETTLE_GRACE_MS, out);
        if let Some(a) = self.aside.as_mut().filter(|a| !a.held && t_ms - SETTLE_GRACE_MS - a.t_ms >= HOLD_MS) {
            a.held = true;
            out.push(Gesture::Values { at: a.at, fingers: false });
        }
        if let Some(c) = self.contact.as_mut().filter(|c| self.goes_on && t_ms - LATE_MS - c.last.t_ms >= RESTS_MS) {
            c.last.t_ms = t_ms - LATE_MS;
            out.push(Gesture::Move { p: c.last });
        }
    }

    fn settle(&mut self, t_ms: f64, out: &mut Vec<Gesture>) {
        if let Some(count) = self.taps.settle(t_ms) {
            out.push(Gesture::Settled { count, at: self.last_press });
        }
    }

    /// Ends any contact as if the pen were lifted, keeping what was drawn (a tool change, a lost window).
    pub fn release(&mut self, out: &mut Vec<Gesture>) {
        if let Some(c) = self.contact.take() {
            out.push(Gesture::End { p: c.last, tap: None });
        }
        self.latch.down = false;
        self.stopping = false;
    }

    pub fn feed(&mut self, e: &PointerInput, out: &mut Vec<Gesture>) {
        self.settle(e.t_ms, out);
        match e.phase {
            Phase::Down => self.down(e, out),
            Phase::Move => self.moved(e, out),
            Phase::Up => self.up(e, out, false),
            Phase::Cancel => self.up(e, out, true),
        }
    }

    fn down(&mut self, e: &PointerInput, out: &mut Vec<Gesture>) {
        if e.pointer == Pointer::Touch && self.start_pinch(e, out) {
            return;
        }
        if e.button == Button::Middle {
            self.pan = Some(Drag { id: e.id, last: e.at, does: Does::Pans });
            return;
        }
        if e.button == Button::Secondary {
            self.aside = Some(Aside { id: e.id, at: e.at, t_ms: e.t_ms, held: false, zooms: e.mods.shift });
            return;
        }
        if self.contact.is_some_and(|c| !c.latched) {
            return; // a second pointer while one draws
        }
        let p = Point::of(e);
        let rules = self.pairs.of(TapRules::with_gap(e.pointer, self.gap_ms), e.pointer);
        let count = self.taps.down_with(rules, e.pointer, e.t_ms, e.at, e.clicks);
        self.last_press = e.at;
        if std::mem::take(&mut self.stopping) && count > 1 {
            self.stopping = true;
            self.swallowed = Some(e.id);
            return;
        }
        if let Some(c) = &mut self.contact {
            // A press while the pen is latched: it lifts the pen or stays part of the stroke.
            if self.latch.press(count) == PenStep::Up {
                out.push(Gesture::End { p, tap: None });
                self.contact = None;
                self.swallowed = Some(e.id);
                self.stopping = true;
            } else {
                (c.id, c.pressed, c.last) = (e.id, true, p);
                out.push(Gesture::Move { p });
            }
            return;
        }
        let latched = self.latching && self.latch.press(count) == PenStep::Down;
        self.contact = Some(Contact { id: e.id, pointer: e.pointer, latched, pressed: true, last: p });
        out.push(Gesture::Begin { p, count, latched });
    }

    /// A touch while another touch is down starts a pinch. Returns whether the event was taken.
    fn start_pinch(&mut self, e: &PointerInput, out: &mut Vec<Gesture>) -> bool {
        match self.contact {
            Some(c) if c.pointer == Pointer::Pen => true, // the palm
            Some(c) if c.pointer == Pointer::Touch && c.pressed => {
                let moved = self.taps.moved(c.last.at);
                self.taps.up(e.t_ms);
                out.push(if moved { Gesture::End { p: c.last, tap: None } } else { Gesture::Cancel });
                self.contact = None;
                self.latch.down = false;
                let a = (c.id, c.last.at);
                self.pinch = Some(Pinch { a, b: (e.id, e.at), tap: Some((e.t_ms, a.1, e.at)) });
                true
            }
            _ if self.pinch.is_some() => {
                self.touches.push((e.id, e.at));
                true
            }
            _ => match self.touches.pop() {
                Some(first) => {
                    self.pinch = Some(Pinch { a: first, b: (e.id, e.at), tap: Some((e.t_ms, first.1, e.at)) });
                    true
                }
                None => false,
            },
        }
    }

    fn moved(&mut self, e: &PointerInput, out: &mut Vec<Gesture>) {
        if let Some(pinch) = &mut self.pinch {
            let (a0, b0) = (pinch.a.1, pinch.b.1);
            if pinch.a.0 == e.id {
                pinch.a.1 = e.at;
            } else if pinch.b.0 == e.id {
                pinch.b.1 = e.at;
            } else {
                return;
            }
            let (a1, b1) = (pinch.a.1, pinch.b.1);
            let slop = TapRules::of(Pointer::Touch).slop_px;
            if pinch.tap.is_some_and(|(_, a, b)| a1.distance(a) > slop || b1.distance(b) > slop) {
                pinch.tap = None;
            }
            let (d0, d1) = (a0.distance(b0), a1.distance(b1));
            let (m0, m1) = (a0.lerp(b0, 0.5), a1.lerp(b1, 0.5));
            if d0 > 1.0 && d1 > 1.0 {
                out.push(Gesture::View(ViewMove::Zoom { about: m0, k: d1 / d0 }));
            }
            out.push(Gesture::View(ViewMove::Pan(m1 - m0)));
            return;
        }
        if e.pointer == Pointer::Mouse {
            let slop = TapRules::of(e.pointer).slop_px;
            if let Some(a) = self.aside.take_if(|a| a.id == e.id && a.at.distance(e.at) > slop) {
                self.pan = Some(a.drag());
            }
        }
        if let Some(drag) = self.pan.as_mut().filter(|d| d.id == e.id) {
            let by = e.at - std::mem::replace(&mut drag.last, e.at);
            out.push(Gesture::View(match &mut drag.does {
                Does::Pans => ViewMove::Pan(by),
                Does::Scrolls(way) => ViewMove::Pan(way.along(by)),
                Does::Zooms(about) => ViewMove::drawn(*about, by.y),
            }));
            return;
        }
        if self.swallowed == Some(e.id) || self.aside.is_some_and(|a| a.id == e.id) {
            return;
        }
        let p = Point::of(e);
        match &mut self.contact {
            Some(c) if c.pressed && c.id == e.id => {
                self.taps.moved(e.at);
                c.last = p;
                out.push(Gesture::Move { p });
            }
            Some(c) if c.latched && !c.pressed && c.pointer == e.pointer => {
                c.last = p;
                out.push(Gesture::Move { p });
            }
            _ => out.push(Gesture::Hover { p }),
        }
    }

    fn up(&mut self, e: &PointerInput, out: &mut Vec<Gesture>, cancelled: bool) {
        if let Some(pinch) = self.pinch {
            if pinch.a.0 == e.id || pinch.b.0 == e.id {
                let other = if pinch.a.0 == e.id { pinch.b.0 } else { pinch.a.0 };
                // Two fingers that lifted soon and never moved were a tap, unless a third is still down.
                if !cancelled
                    && self.touches.is_empty()
                    && pinch.tap.is_some_and(|(t0, _, _)| e.t_ms - t0 <= TWO_TAP_MS)
                {
                    out.push(Gesture::Values { at: pinch.a.1.lerp(pinch.b.1, 0.5), fingers: true });
                }
                self.pinch = self.touches.pop().map(|t| Pinch {
                    a: t,
                    b: if pinch.a.0 == e.id { pinch.b } else { pinch.a },
                    tap: None,
                });
                if self.pinch.is_none() {
                    self.swallowed = Some(other);
                }
            } else {
                self.touches.retain(|t| t.0 != e.id);
            }
            return;
        }
        self.touches.retain(|t| t.0 != e.id);
        if self.pan.is_some_and(|d| d.id == e.id) {
            self.pan = None;
            return;
        }
        if let Some(a) = self.aside.filter(|a| a.id == e.id) {
            self.aside = None;
            if !cancelled && !a.held {
                let quick = e.t_ms - a.t_ms < HOLD_MS;
                out.push(if quick {
                    Gesture::Aside { at: a.at }
                } else {
                    Gesture::Values { at: a.at, fingers: false }
                });
            }
            return;
        }
        if self.swallowed == Some(e.id) {
            self.swallowed = None;
            self.taps.up(e.t_ms);
            return;
        }
        let Some(c) = &mut self.contact else { return };
        if c.id != e.id || !c.pressed {
            return;
        }
        let p = Point::of(e);
        let tap = self.taps.up(e.t_ms);
        if c.latched && !cancelled {
            (c.pressed, c.last) = (false, p);
            return;
        }
        self.contact = None;
        self.latch.down = false;
        if cancelled && tap.is_some() {
            out.push(Gesture::Cancel);
        } else {
            out.push(Gesture::End { p, tap: if cancelled { None } else { tap } });
        }
    }
}
