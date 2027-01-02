//! Where a tool takes its next place (V150, T3). A tool that draws a place to what is near it tells here what it saw, so
//! that a length typed in the command line starts from the same point, and goes the same way, as the line on the screen.

use crate::{Point2, Vec2};
use ludwig_math::angle;
use ludwig_math::tol::Tol;
use ludwig_plane::guide::Guide;
use std::cell::Cell;

/// Which of the directions that a place can be drawn to `by` goes in: every angle step is so many times 5 degrees. A place drawn
/// to one can still be a rounding unit off it.
pub fn polar(by: Vec2) -> Option<i32> {
    let deg = (angle::degrees(by) / 5.0).round() as i32 * 5;
    (angle::degree(deg).vec().cross(by).abs() <= Tol::RESOLUTION.mm()).then_some(deg)
}

/// The place `n` from `base` at an angle. A whole degree is a guide, which keeps its x or its y where it is upright or
/// level.
pub(crate) fn along(base: Point2, n: f64, degrees: f64) -> Option<Point2> {
    if degrees.fract() == 0.0 && degrees.abs() <= f64::from(i32::MAX) {
        return Some(Guide { through: base, deg: degrees as i32 }.at(n));
    }
    Some(base + angle::direction(degrees)?.vec() * n)
}

/// What the next place is held to, from the one before it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hold {
    /// One way along the sheet; none at all while it is held upright in 3D.
    Way(Vec2),
    /// A typed angle, `<45`: on the line at so many degrees.
    Turn(f64),
    /// A typed first number, `3000,`: the x it says.
    Side(f64),
}

impl Hold {
    /// Where `at` is held to.
    pub(crate) fn of(self, from: Option<Point2>, at: Point2) -> Point2 {
        match (self, from) {
            (Hold::Way(way), Some(from)) => from + way * (at - from).dot(way),
            (Hold::Turn(degrees), Some(from)) => {
                let far = angle::direction(degrees).map(|way| (at - from).dot(way.vec()));
                far.and_then(|n| along(from, n, degrees)).unwrap_or(at)
            }
            (Hold::Side(x), _) => Point2::new(x, at.y),
            _ => at,
        }
    }
}

/// What a tool saw by the pointer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sight {
    /// The place it draws from, where it has one.
    pub from: Option<Point2>,
    /// The place it would take.
    pub at: Point2,
}

/// How a tool is to take its place, and what it saw there.
#[derive(Debug, Default)]
pub struct Aim {
    /// The place is typed: nothing near it draws it aside.
    pub exact: bool,
    first: Cell<Option<Sight>>,
    last: Cell<Option<Sight>>,
    drawn: Cell<bool>,
}

/// How far the pointer says, to a step of at least 2 px, so that the hand can hold still on it.
pub fn steady(by: f64, units_per_px: f64) -> f64 {
    let step = steady_step(units_per_px);
    (by / step).round() * step
}

/// That step: 1, 5, 10, 50, 100 and so on.
pub(crate) fn steady_step(units_per_px: f64) -> f64 {
    let mut step = 1.0;
    for times in [5.0, 2.0].into_iter().cycle().take(12) {
        if step >= 2.0 * units_per_px {
            break;
        }
        step *= times;
    }
    step
}

impl Aim {
    /// For a typed place.
    pub(crate) fn exact() -> Self {
        Self { exact: true, ..Self::default() }
    }

    /// For what is no place, such as a typed number: the pointer is still where the tool last saw it.
    pub(crate) fn after(sight: Option<Sight>) -> Self {
        Self { last: Cell::new(sight), ..Self::default() }
    }

    /// The tool looks: it draws from `from`, and would take `at`. A call says its places so too: what it makes lies as high as the first.
    pub fn saw(&self, from: Option<Point2>, at: Point2) {
        let sight = Some(Sight { from, at });
        if self.first.get().is_none() {
            self.first.set(sight);
        }
        self.last.set(sight);
    }

    /// Whether something near drew that place to it.
    pub fn draws(&self, drawn: bool) {
        self.drawn.set(drawn);
    }

    pub(crate) fn drawn(&self) -> bool {
        self.drawn.get()
    }

    /// Where the pointer is, as the tool saw it last.
    pub fn at(&self) -> Option<Point2> {
        self.last.get().map(|s| s.at)
    }

    /// The place it took, which is what it saw first.
    pub(crate) fn took(&self) -> Option<Point2> {
        self.first.get().map(|s| s.at)
    }

    /// What it saw first, which is the place it took, and last, which is what it shows.
    pub(crate) fn seen(&self) -> Option<[Sight; 2]> {
        Some([self.first.get()?, self.last.get()?])
    }
}
