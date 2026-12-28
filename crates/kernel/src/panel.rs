//! A flat panel from its corners in space: the plane they lie in, and a thickness.

use crate::fault::Fault;
use crate::sweep::{Sweep, sweep};
use ludwig_math::area::Span;
use ludwig_math::tol::Tol;
use ludwig_math::transform::Frame;
use ludwig_math::vec::{Dir3, Point2, Point3, Vec3};
use std::fmt;

/// So far off their plane, mm, corners still make a flat panel: they are laid on it.
const LAID: f64 = 0.01;

/// Why there is no panel. Corners are counted from 0, and told from 1.
#[derive(Clone, Debug, PartialEq)]
pub enum Unpanelled {
    /// Fewer than three corners, or all on one line.
    Line,
    /// The corners do not lie in one plane: this one is farthest off the plane between them, by so much, mm.
    Bent { corner: usize, off: f64 },
    /// What it makes is no solid.
    Unsound(Vec<Fault>),
}

impl fmt::Display for Unpanelled {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Unpanelled::Line => write!(f, "a panel wants three corners that are not on one line"),
            Unpanelled::Bent { corner, off } => {
                write!(f, "the corners do not lie in one plane: corner {} is {off:.2} mm off it", corner + 1)
            }
            Unpanelled::Unsound(faults) => {
                let all: Vec<_> = faults.iter().map(Fault::to_string).collect();
                write!(f, "{}", all.join("; "))
            }
        }
    }
}

impl std::error::Error for Unpanelled {}

/// The panel with these corners, each joined to the next by a line and the last to the first. It is `thick` towards the side from where
/// they go round to the left, or the other way when that is below zero. Corners off their plane by a hundredth of a mm at the most are laid
/// on it.
pub fn panel(corners: &[Point3], thick: f64, tol: Tol) -> Result<Sweep, Unpanelled> {
    let n = corners.len();
    let (Some(first), true) = (corners.first(), n > 2) else { return Err(Unpanelled::Line) };
    // Seen from the first corner, so that far from the origin nothing cancels.
    let from: Vec<Vec3> = corners.iter().map(|p| *p - *first).collect();
    // Twice the area of what each side spans with it, as an arrow square to that: together the way the panel looks.
    let area = (0..n).fold(Vec3::ZERO, |sum, i| sum + from[i].cross(from[(i + 1) % n]));
    let long = from.iter().map(|v| v.length()).fold(0.0, f64::max);
    let up = Dir3::new(area).filter(|_| area.length() > long * tol.mm()).ok_or(Unpanelled::Line)?;
    let middle = from.iter().fold(Vec3::ZERO, |sum, v| sum + *v) * (1.0 / n as f64);
    let off = |i: usize| (from[i] - middle).dot(up.vec());
    let corner = (0..n).max_by(|a, b| off(*a).abs().total_cmp(&off(*b).abs())).expect("three or more");
    // Nor is it told of a place that is no number.
    if off(corner).abs() > LAID {
        return Err(Unpanelled::Bent { corner, off: off(corner).abs() });
    }
    let way = (1..n).find_map(|i| Dir3::new(from[i] - up.vec() * from[i].dot(up.vec())));
    let frame = Frame::new(*first - up.vec() * off(0), if thick < 0.0 { -up } else { up }, way);
    let ring: Vec<(Point2, Span)> = corners.iter().map(|p| (frame.to_uv(*p), Span::Line)).collect();
    sweep(&[ring], &frame, thick.abs(), tol).map_err(Unpanelled::Unsound)
}
