//! Copies in rows and columns or round a centre, as the motion that takes the original to each.
//!
//! Each motion is made from the original, never from the copy before: `k` spacings are one product and `k` shares of
//! a turn one quotient, so nothing adds up along the array. A copy a whole number of quarter turns on is exact.

use crate::place::Motion;
use ludwig_math::angle;
use ludwig_math::tol::Tol;
use ludwig_math::vec::{Dir2, Point2, Vec2};

/// The most copies one array makes.
pub const MOST: usize = 10_000;

/// Why numbers make no array.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// Fewer than two places: there is only the original.
    Alone,
    /// More than [`MOST`] copies.
    Many,
    /// The spacing or the turn between neighbours is nothing, so copies would lie on each other.
    Together,
    /// The turn is not a number, or more than a full one.
    Turn,
    /// Rows and columns, where each place is to stand higher than the one before.
    Rising,
}

/// The copies of an array of `columns` along x by `rows` along y, a row at a time. One row or one column alone follows
/// the spacing itself, in whatever direction it points.
pub fn grid(columns: u32, rows: u32, spacing: Vec2, tol: Tol) -> Result<Vec<Motion>, Fault> {
    let places = count(u64::from(columns) * u64::from(rows))?;
    // A spacing that is not a number keeps nothing apart.
    let apart = |d: f64| d.abs() > tol.mm();
    let line = columns == 1 || rows == 1;
    if if line { !apart(spacing.length()) } else { !(apart(spacing.x) && apart(spacing.y)) } {
        return Err(Fault::Together);
    }
    let by = |place: u32| {
        let (c, r) = if line { (place, place) } else { (place % columns, place / columns) };
        Vec2::new(spacing.x * f64::from(c), spacing.y * f64::from(r))
    };
    Ok((1..places).map(|place| Motion::moved(by(place))).collect())
}

/// The copies of an array of `count` places round `centre`, each turned with it. The last is `degrees` on from the
/// original, counter-clockwise; a full turn either way is shared evenly, so the last stands one step before it.
pub fn ring(centre: Point2, places: u32, degrees: f64) -> Result<Vec<Motion>, Fault> {
    let places = count(u64::from(places))?;
    if degrees.is_nan() || degrees.abs() > 360.0 {
        return Err(Fault::Turn);
    }
    let turn = shared(places, degrees);
    (1..places)
        .map(|k| turn(k).filter(|d| *d != Dir2::X).map(|by| Motion::turned(centre, by)).ok_or(Fault::Together))
        .collect()
}

/// As [`grid`], where each place stands higher than the one before: one row or one column, which may go straight up.
pub fn climb(columns: u32, rows: u32, spacing: Vec2) -> Result<Vec<Motion>, Fault> {
    let places = count(u64::from(columns) * u64::from(rows))?;
    match (columns == 1 || rows == 1, spacing.is_finite()) {
        (false, _) => Err(Fault::Rising),
        (_, false) => Err(Fault::Together),
        _ => Ok((1..places).map(|k| Motion::moved(spacing * f64::from(k))).collect()),
    }
}

/// As [`ring`], where each place stands higher than the one before: it may go round more than once, or not at all.
pub fn spiral(centre: Point2, places: u32, degrees: f64) -> Result<Vec<Motion>, Fault> {
    let places = count(u64::from(places))?;
    let turn = shared(places, degrees);
    (1..places).map(|k| turn(k).map(|by| Motion::turned(centre, by)).ok_or(Fault::Turn)).collect()
}

/// How far round each place is: whole turns are shared evenly, and any other turn ends at the last place.
fn shared(places: u32, degrees: f64) -> impl Fn(u32) -> Option<Dir2> {
    let whole = degrees != 0.0 && angle::direction(degrees) == Some(Dir2::X);
    let shares = f64::from(if whole { places } else { places - 1 });
    move |k| angle::direction(f64::from(k) * degrees / shares)
}

fn count(places: u64) -> Result<u32, Fault> {
    match places {
        0 | 1 => Err(Fault::Alone),
        n if n > MOST as u64 + 1 => Err(Fault::Many),
        n => Ok(n as u32),
    }
}
