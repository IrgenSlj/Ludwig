//! A spiral of arcs: its radius grows by as much on every turn, in even steps of the angle. Each step is two arcs that run
//! along the true curve at both ends, so the path is smooth, begins and ends where it should and is trimmed, offset and
//! measured like any other.

use crate::biarc::Biarc;
use crate::path::{Path, Span};
use ludwig_math::num::{cos, sin};
use ludwig_math::tol::{EXTENT, Tol};
use ludwig_math::vec::{Point2, Vec2};
use std::f64::consts::TAU;

/// It goes round so often at the most.
pub const MOST_TURNS: f64 = 100.0;
/// Of how many arcs a turn may be made, always an even number. With fewer than twelve a step out of the very middle bends too far for two.
pub const ARCS: [u32; 2] = [12, 96];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spiral {
    pub center: Point2,
    /// Where it begins. From the centre itself it sets out to the right.
    pub from: Point2,
    /// How far from the centre it ends.
    pub radius: f64,
    /// How often it goes round, counter-clockwise, below 0 clockwise.
    pub turns: f64,
    /// Of how many arcs a turn is made.
    pub arcs: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// It ends as far from its centre as it begins.
    Circle,
    /// It goes round not at all, or more than [`MOST_TURNS`] times.
    Turns,
    /// Its arcs are none of [`ARCS`].
    Arcs,
    /// An arc would be too short to keep, or as flat as a line.
    Small,
    /// It leaves model space.
    OutOfSpace,
}

/// A spiral as it is drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawn {
    pub path: Path,
    /// The arcs lie no farther than this from the true curve, mm.
    pub stray: f64,
}

impl Spiral {
    /// How often a spiral between these radii goes round that keeps `apart` from one turn to the next.
    pub fn turns_apart(from: f64, to: f64, apart: f64) -> f64 {
        (to - from).abs() / apart
    }

    /// How far one turn lies from the next.
    pub fn apart(&self) -> f64 {
        (self.radius - self.first()).abs() / self.turns.abs()
    }

    fn first(&self) -> f64 {
        self.from.distance(self.center)
    }

    pub fn draw(&self, tol: Tol) -> Result<Drawn, Fault> {
        let (first, turns) = (self.first(), self.turns.abs());
        let flat = |a: f64| a.is_nan() || a <= tol.mm();
        if !(turns > 0.0 && turns <= MOST_TURNS) {
            return Err(Fault::Turns);
        }
        if !(ARCS[0]..=ARCS[1]).contains(&self.arcs) || !self.arcs.is_multiple_of(2) {
            return Err(Fault::Arcs);
        }
        if flat((self.radius - first).abs()) || self.radius < 0.0 {
            return Err(Fault::Circle);
        }
        let far = first.max(self.radius);
        if !(self.center.x.abs() + far <= EXTENT && self.center.y.abs() + far <= EXTENT) {
            return Err(Fault::OutOfSpace);
        }
        // From a start this near the centre there is no way to go out by.
        let out = if flat(first) { Vec2::new(1.0, 0.0) } else { (self.from - self.center) * (1.0 / first) };
        let first = if flat(first) { 0.0 } else { first };
        let on = Curve { of: self, out, first, grows: (self.radius - first) / turns, way: self.turns.signum() };
        // A hair more than so many steps is no step of its own.
        let steps = (turns * f64::from(self.arcs) / 2.0 - 1e-3).ceil().max(1.0) as u32;
        let share = |n: u32| turns * (f64::from(n) / f64::from(steps));
        let (mut spans, mut stray) = (Vec::with_capacity(2 * steps as usize), 0.0_f64);
        let start = on.at(0.0);
        let mut last = (start, on.way(0.0));
        for n in 1..=steps {
            let (from, to) = (share(n - 1), share(n));
            let next = (on.at(to), on.way(to));
            let arcs = Biarc::new(last.0, last.1, next.0, next.1).ok_or(Fault::Small)?;
            // An arc as flat as a line would make corners of its ends.
            if arcs.spans.iter().any(|s| matches!(s, Span::Line { .. })) {
                return Err(Fault::Small);
            }
            stray = stray.max(arcs.off(|share| on.at(from + (to - from) * share)));
            spans.extend(arcs.spans);
            last = next;
        }
        let path = Path::new(start, &spans, tol).map_err(|_| Fault::Small)?;
        Ok(Drawn { path, stray })
    }
}

/// The true curve, by how often it has gone round.
struct Curve<'a> {
    of: &'a Spiral,
    /// The way from the centre to its start.
    out: Vec2,
    first: f64,
    /// How much its radius grows on a turn.
    grows: f64,
    /// 1 counter-clockwise, -1 clockwise.
    way: f64,
}

impl Curve<'_> {
    fn turned(&self, turns: f64) -> Vec2 {
        // A whole number of turns is where it was, to the bit.
        let angle = TAU * self.way * turns.fract();
        self.out * cos(angle) + self.out.perp() * sin(angle)
    }

    fn at(&self, turns: f64) -> Point2 {
        self.of.center + self.turned(turns) * (self.first + self.grows * turns)
    }

    /// The unit way it goes.
    fn way(&self, turns: f64) -> Vec2 {
        let out = self.turned(turns);
        let along = out * (self.grows / TAU) + out.perp() * (self.way * (self.first + self.grows * turns));
        along * (1.0 / along.length())
    }
}
