//! The plane that corners in space lie in.

use crate::tol::Tol;
use crate::transform::Frame;
use crate::vec::{Dir3, Point3, Vec3};

/// So far off their plane, mm, corners still count as flat: they are laid on it.
pub const LAID: f64 = 0.01;

/// Why corners span no plane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Unflat {
    /// Fewer than three, or all on one line.
    Line,
    /// This one, counted from 0, is farthest off the plane between them, by so much, mm.
    Bent { corner: usize, off: f64 },
}

/// The plane of these corners, each joined to the next and the last to the first: its origin at the first, its x towards the
/// second, and its z to the side from where they go round to the left. Corners off it by [`LAID`] at the most are fine.
pub fn flat(corners: &[Point3], tol: Tol) -> Result<Frame, Unflat> {
    let n = corners.len();
    let (Some(first), true) = (corners.first(), n > 2) else { return Err(Unflat::Line) };
    // Seen from the first corner, so that far from the origin nothing cancels.
    let from: Vec<Vec3> = corners.iter().map(|p| *p - *first).collect();
    // Twice the area of what each side spans with it, as an arrow square to that: together the way the plane looks.
    let area = (0..n).fold(Vec3::ZERO, |sum, i| sum + from[i].cross(from[(i + 1) % n]));
    let long = from.iter().map(|v| v.length()).fold(0.0, f64::max);
    let up = Dir3::new(area).filter(|_| area.length() > long * tol.mm()).ok_or(Unflat::Line)?;
    let middle = from.iter().fold(Vec3::ZERO, |sum, v| sum + *v) * (1.0 / n as f64);
    let off = |i: usize| (from[i] - middle).dot(up.vec());
    let farthest = |best: usize, i: usize| if off(i).abs() > off(best).abs() { i } else { best };
    let corner = (1..n).fold(0, farthest);
    if off(corner).abs() > LAID {
        return Err(Unflat::Bent { corner, off: off(corner).abs() });
    }
    let way = (1..n).find_map(|i| Dir3::new(from[i] - up.vec() * from[i].dot(up.vec())));
    Ok(Frame::new(*first - up.vec() * off(0), up, way))
}
