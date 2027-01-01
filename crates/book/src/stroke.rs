//! A hand-drawn stroke: what the pen gave, and what the hand was held to.

use crate::json::names;
use crate::{Point2, Vec2};

/// Where a stroke's pressure came from. A mouse or trackpad reports a constant, so its pressure is not stored and
/// the outline derives weight from speed instead.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pressure {
    Device,
    Simulated,
}

names!(Pressure { Device: "device", Simulated: "simulated" });

/// One input sample, stored as `[x, y, pressure, tilt_deg, t_ms]`, and a sixth number, `toward_deg`, where that is not 0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    /// Position in sheet units.
    pub at: Point2,
    /// 0..=1; ignored when the stroke's pressure is simulated.
    pub pressure: f64,
    /// Angle from upright, degrees (0 = upright pen).
    pub tilt_deg: f64,
    /// Time since the stroke started, ms.
    pub t_ms: f64,
    /// Which way its upper end leans, degrees counter-clockwise from the sheet's x. Kept of a pen whose mark shows it, else 0.
    pub toward_deg: f64,
}

impl From<[f64; 5]> for Sample {
    fn from([x, y, pressure, tilt_deg, t_ms]: [f64; 5]) -> Self {
        Self { at: Point2::new(x, y), pressure, tilt_deg, t_ms, toward_deg: 0.0 }
    }
}

impl From<Sample> for [f64; 5] {
    fn from(s: Sample) -> Self {
        [s.at.x, s.at.y, s.pressure, s.tilt_deg, s.t_ms]
    }
}

/// What a stroke's hand was held to. The samples are still what the pen drew; the guide says what it followed, so a
/// reader (or the agent) can take the intended line rather than the wobble.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Guide {
    #[default]
    Hand,
    /// Along a straight edge through `a` and `b` (a rule, a set square, a protractor's ray).
    Ruler { a: Point2, b: Point2 },
    /// Around a centre: a compass needle, a round template hole, a protractor's arc.
    Compass { centre: Point2, radius: f64 },
    /// Round a template hole that is not round: `size` along `axis` (a unit vector) and across it.
    Template { hole: Hole, centre: Point2, axis: Vec2, size: Vec2 },
}

/// The shape of a template hole that is not a circle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hole {
    Square,
    Ellipse,
}

names!(Hole { Square: "square", Ellipse: "ellipse" });

impl Guide {
    pub fn is_hand(&self) -> bool {
        *self == Guide::Hand
    }
}

/// Which part of the ink touches a drafting edge.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EdgeAlignment {
    #[default]
    Outer,
    Centerline,
    Inner,
}

names!(EdgeAlignment { Outer: "outer", Centerline: "centerline", Inner: "inner" });

/// Alignment captured at the start of a guided stroke. An inset boundary faces into a hole.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EdgeInk {
    pub alignment: EdgeAlignment,
    pub inset: bool,
}

/// Where a guided stroke goes on along another edge of its instrument: from the sample at the corner on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GuideTurn {
    pub from: u32,
    pub guide: Guide,
}

/// A hand-drawn stroke: the raw samples as the device gave them.
#[derive(Clone, Debug, PartialEq)]
pub struct Stroke {
    pub pressure: Pressure,
    /// Sheet units per screen pixel when it was drawn, so a stroke drawn zoomed in stays fine.
    pub scale: f64,
    pub samples: Vec<Sample>,
    pub guide: Guide,
    /// The corners it went round, in order. Empty for a stroke along one edge.
    pub turns: Vec<GuideTurn>,
    /// Present on ink aligned against a physical instrument edge.
    pub edge_ink: Option<EdgeInk>,
    /// Positional stabilization percent. Absent for the medium's original response.
    pub stabilization: Option<u32>,
    /// When a wet brush came down, ms since 1970: what was wet together runs together again. Absent for what does not flow.
    pub began: Option<f64>,
    /// The stretches of the stroke on this sheet, where it crossed papers: each from one place on its centreline to
    /// another ([`crate::outline::stretch`]), in order. The samples are the whole stroke's, so the ink does not thin or
    /// jump at a cut. Empty for a stroke that is all here.
    pub kept: Vec<[f64; 2]>,
}
