//! The corner of a stair that turns (OC15c2): two flights, and between them a landing, which is one step, or winders, several steps
//! that turn round the inner corner. Both fill the same rectangle, as deep as the stair is wide.

use super::{NUMBERS, OUTSIDE, Ring, corners};
use crate::refs::TOL;
use ludwig_math::angle;
use ludwig_math::vec::{Point2, Vec2};
use ludwig_plane::place::Motion;
use std::f64::consts::PI;

const NO_ROOM: &str = "a landing takes the place of a step, and winders that of several: one step at least lies under them, and one over them before the floor";
const FEW: &str = "two winders at least go round a corner: one is a landing";

#[derive(Clone, Copy)]
pub(super) struct Corner {
    pub on: On,
    pub steps: Steps,
    /// Which step it starts with; the one that puts it in the middle where it is not said.
    pub first: Option<f64>,
    /// How far the two flights lie apart where the stair comes back, in mm.
    pub gap: f64,
}

/// How the upper flight goes on.
#[derive(Clone, Copy)]
pub(super) enum On {
    Turned(Turn),
    /// To the side this place lies on: back where it is beside the lower flight, a quarter turn where it lies farther on.
    Towards(Point2),
}

#[derive(Clone, Copy)]
pub(super) enum Steps {
    Landing,
    /// So many, or as many as are nearly as deep as the others where one walks.
    Winders(Option<f64>),
}

/// A quarter or half a turn.
#[derive(Clone, Copy)]
pub(super) struct Turn {
    pub left: bool,
    pub back: bool,
}

/// A corner as it lies: the outlines of its steps, the first of them, how deep they are where one walks, and how the first tread
/// of the lower flight comes to be the first of the upper one.
pub(super) struct Laid {
    pub first: u32,
    pub steps: Vec<Ring>,
    /// Of winders alone.
    pub going: Option<f64>,
    onto: (f64, f64, Vec2),
    way: Vec2,
}

/// The rectangle of a corner, as far along the lower flight and to the side the stair turns to, from the middle of its front edge.
struct Place {
    front: Point2,
    way: Vec2,
    side: Vec2,
    deep: f64,
    across: [f64; 2],
}

impl Place {
    fn at(&self, [on, aside]: [f64; 2]) -> Point2 {
        self.front + self.way * on + self.side * aside
    }

    fn whole(&self) -> Ring {
        let ([low, high], deep) = (self.across, self.deep);
        corners([[0.0, low], [deep, low], [deep, high], [0.0, high]].map(|p| self.at(p)))
    }

    /// The rectangle in `count` pieces, each as much of the turn `all` as the others, seen from the place so far `aside` on its front.
    fn pieces(&self, aside: f64, all: f64, count: u32) -> Option<Vec<Ring>> {
        let [low, high] = self.across;
        let rays: Option<Vec<[f64; 2]>> =
            (0..=count).map(|k| self.edge(aside, all * f64::from(k) / f64::from(count))).collect();
        let far = [[self.deep, low], [self.deep, high]];
        let piece = |&[from, to]: &[[f64; 2]; 2]| {
            let left = |a: [f64; 2], b: [f64; 2]| a[0] * (b[1] - aside) - (a[1] - aside) * b[0];
            let within = |p: &&[f64; 2]| left(from, **p) > TOL.mm() && left(**p, to) > TOL.mm();
            let between = far.iter().filter(within);
            corners([[0.0, aside], from].iter().chain(between).chain([&to]).map(|p| self.at(*p)))
        };
        Some(rays?.array_windows().map(piece).collect())
    }

    /// Where the rectangle ends as one looks from its front edge, turned so far in degrees from the edge towards the side it starts at.
    fn edge(&self, aside: f64, degrees: f64) -> Option<[f64; 2]> {
        let turn = angle::direction(degrees)?;
        let (on, back) = (turn.y(), turn.x());
        let [low, high] = self.across;
        let along = if on > 0.0 { self.deep / on } else { f64::INFINITY };
        let beside = if back > 0.0 {
            (aside - low) / back
        } else if back < 0.0 {
            (high - aside) / -back
        } else {
            f64::INFINITY
        };
        let far = along.min(beside);
        Some([on * far, aside - back * far])
    }
}

impl Corner {
    /// How long the corner is where one walks, in the middle of the stair; how many steps it has, and the first of them.
    fn steps(&self, back: bool, wide: f64, going: f64, count: f64) -> Result<(f64, f64, f64), &'static str> {
        let long = if back { PI * (wide + self.gap) / 2.0 } else { PI * wide / 4.0 };
        let steps = match self.steps {
            Steps::Landing => 1.0,
            Steps::Winders(said) => said.unwrap_or_else(|| (long / going).round().max(2.0)),
        };
        if matches!(self.steps, Steps::Winders(_)) && steps < 2.0 {
            return Err(FEW);
        }
        let first = self.first.unwrap_or_else(|| ((count + 1.0 - steps) / 2.0).floor());
        if first >= 2.0 && first + steps < count && first.fract() == 0.0 && steps.fract() == 0.0 {
            Ok((long, steps, first))
        } else {
            Err(NO_ROOM)
        }
    }

    /// In a stair of `count` steps of `going`, that starts at `base` along `way`.
    pub fn laid(self, (base, way): (Point2, Vec2), wide: f64, going: f64, count: f64) -> Result<Laid, &'static str> {
        if !(self.gap.is_finite() && self.gap >= 0.0) {
            return Err(NUMBERS);
        }
        let front = |first: f64| base + way * (going * (first - 1.0));
        let turn = match self.on {
            On::Turned(turn) => turn,
            On::Towards(p) => {
                let (.., first) = self.steps(false, wide, going, count)?;
                Turn { left: way.cross(p - base) >= 0.0, back: way.dot(p - front(first)) < 0.0 }
            }
        };
        let (long, steps, first) = self.steps(turn.back, wide, going, count)?;
        let (half, sign) = (wide / 2.0, if turn.left { 1.0 } else { -1.0 });
        // What it turns round lies between the two flights, `walk` from the middle of each.
        let (all, far, walk) =
            if turn.back { (180.0, half + self.gap + wide, half + self.gap / 2.0) } else { (90.0, half, half) };
        let place = Place { front: front(first), way, side: way.perp() * sign, deep: wide, across: [-half, far] };
        let foot = place.at(if turn.back { [0.0, 2.0 * walk] } else { [half, half] });
        let by = angle::direction(all * sign).ok_or(OUTSIDE)?;
        let (a, b, stays) = Motion::turned(base, by).as_similar().ok_or(OUTSIDE)?;
        let (outlines, going) = match self.steps {
            Steps::Landing => (vec![place.whole()], None),
            Steps::Winders(_) => (place.pieces(walk, all, steps as u32).ok_or(OUTSIDE)?, Some(long / steps)),
        };
        let onto = (a, b, stays + (foot - base));
        Ok(Laid { first: first as u32, steps: outlines, going, onto, way: angle::rotate(way, by) })
    }
}

impl Laid {
    /// The first step after it.
    pub fn over(&self) -> u32 {
        self.first + self.steps.len() as u32
    }

    /// How the first tread lies `on` so far along the upper flight.
    pub fn upper(&self, on: f64) -> Option<Motion> {
        let (a, b, by) = self.onto;
        Motion::similar(a, b, by + self.way * on).ok()
    }
}
