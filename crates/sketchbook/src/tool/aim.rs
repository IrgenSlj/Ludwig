//! Where a tool takes its next place (V150, T3). A tool that draws a place to what is near it tells here what it saw, so
//! that a length typed in the command line starts from the same point, and goes the same way, as the line on the screen.

use crate::{Point2, Vec2};
use ludwig_math::angle;
use ludwig_math::tol::Tol;
use std::cell::Cell;

/// The directions a tool draws a place to from its last one are this many degrees apart.
pub const POLAR_DEG: u16 = 15;

/// Which of those directions `by` goes in. A place drawn to one can still be a rounding unit off it.
pub fn polar(by: Vec2) -> Option<i32> {
    let step = i32::from(POLAR_DEG);
    let deg = (angle::degrees(by) / f64::from(step)).round() as i32 * step;
    (angle::degree(deg).vec().cross(by).abs() <= Tol::RESOLUTION.mm()).then_some(deg)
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

    /// The tool looks: it draws from `from`, and would take `at`.
    pub fn saw(&self, from: Option<Point2>, at: Point2) {
        let sight = Some(Sight { from, at });
        if self.first.get().is_none() {
            self.first.set(sight);
        }
        self.last.set(sight);
    }

    /// Where the pointer is, as the tool saw it last.
    pub fn at(&self) -> Option<Point2> {
        self.last.get().map(|s| s.at)
    }

    /// What it saw first, which is the place it took, and last, which is what it shows.
    pub(crate) fn seen(&self) -> Option<[Sight; 2]> {
        Some([self.first.get()?, self.last.get()?])
    }
}
