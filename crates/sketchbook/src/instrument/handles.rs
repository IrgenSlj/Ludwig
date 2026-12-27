//! The controls drawn on an instrument in one thin line, in its own mm: the turn ring at its grip, the size sign
//! beside it on those that come in sizes, and the centre mark that a turn and a resize keep still, which the person drags where they need it (D16, D17).
use super::Place;
use crate::{Point2, Vec2};
use ludwig_book::paint::{Geom, Part, SELECT};
use ludwig_math::angle;

/// The turn ring's radius: the size knob's half-width, so the two read as a pair.
pub const RING_MM: f64 = 5.0;
/// How near the centre mark a press takes it, and the reach of its cross.
pub const CENTRE_MM: f64 = 4.0;
/// The knob's line, in px.
pub const WEIGHT_PX: f64 = 1.15;

fn lines(segs: Vec<[Point2; 2]>, px: f64) -> Part {
    Part { geom: Geom::Lines { segs, width: WEIGHT_PX * px }, colour: SELECT }
}

/// The turn ring about `c`: open on one side, with an arrowhead going round, so it reads as turning.
pub fn ring(c: Point2, place: &Place, px: f64) -> Part {
    let dirs = angle::circle(2);
    let on = |i: usize| c + dirs[i] * RING_MM;
    let mut segs: Vec<_> = (8..88).map(|i| [place.sheet(on(i)), place.sheet(on(i + 1))]).collect();
    let (tip, d) = (on(88), dirs[88]);
    let back = tip - d.perp() * 2.0;
    segs.push([place.sheet(tip), place.sheet(back + d * 1.3)]);
    segs.push([place.sheet(tip), place.sheet(back - d * 1.3)]);
    lines(segs, px)
}

/// The size sign about `c`, `h` to each side: an arrow with a head at both ends, slanting up as a thing grows.
pub fn size(c: Point2, h: f64, place: &Place, px: f64) -> Part {
    let on = |x: f64, y: f64| place.sheet(c + Vec2::new(x, y) * h);
    let mut segs = vec![[on(-0.8, -0.8), on(0.8, 0.8)]];
    for s in [0.8, -0.8] {
        segs.push([on(s, s), on(s, 0.0)]);
        segs.push([on(s, s), on(0.0, s)]);
    }
    lines(segs, px)
}

/// The centre mark at `c`: a cross through a small ring, as a pivot is drawn.
pub fn centre(c: Point2, place: &Place, px: f64) -> Part {
    let dirs = angle::circle(2);
    let on = |i: usize| place.sheet(c + dirs[i % 96] * (0.45 * CENTRE_MM));
    let mut segs: Vec<_> = (0..96).step_by(4).map(|i| [on(i), on(i + 4)]).collect();
    for v in [Vec2::new(CENTRE_MM, 0.0), Vec2::new(0.0, CENTRE_MM)] {
        segs.push([place.sheet(c - v), place.sheet(c + v)]);
    }
    lines(segs, px)
}
