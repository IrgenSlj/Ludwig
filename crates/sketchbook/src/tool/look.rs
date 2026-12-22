//! Tools drawn as things (D7): what a tool shows at the pointer, in sheet units sized in screen px so it reads the
//! same at any zoom. The eraser first: a rubber block in a card sleeve, leaning up and to the right, its worn round
//! end on the pointer at the width the eraser takes.

use super::eraser::GUIDE;
use crate::{Dir2, Point2};
use ludwig_book::paint::{Geom, Part, Rgba};
use ludwig_math::angle;

/// The rubber: a pale warm rose, a little clear so the ink under it shows.
const RUBBER: Rgba = Rgba(0xf2d3_c9d0);
/// The sleeve: a slate blue card.
const SLEEVE: Rgba = Rgba(0x5873_98d8);
/// How far the rubber shows past the round end's centre, then where the sleeve ends, in widths.
const BARE: f64 = 0.9;
const LONG: f64 = 2.3;

/// A rubber block whose round end, `width` across, is centred on `tip`: the rubber, its sleeve, and their edges at
/// one screen px.
pub(crate) fn rubber(tip: Point2, width: f64, units_per_px: f64) -> [Part; 3] {
    let along = angle::degree(45);
    let side = along.perp();
    let r = width / 2.0;
    let at = |s: f64, a: f64| tip + side.vec() * (s * r) + along.vec() * (a * width);
    // The round end: the half circle away from the body, from one side round to the other.
    let dirs = angle::circle(1);
    let n = dirs.len();
    let end = (n / 2..=n).map(|i| local(dirs[i % n], side, along)).map(|d| tip + d * r);
    let body: Vec<Point2> = end.chain([at(1.0, LONG), at(-1.0, LONG)]).collect();
    let sleeve = vec![at(1.0, BARE), at(-1.0, BARE), at(-1.0, LONG), at(1.0, LONG)];
    let mut segs = ring_segs(&body);
    segs.push([sleeve[0], sleeve[1]]);
    [
        Part { geom: Geom::Ink(body), colour: RUBBER },
        Part { geom: Geom::Ink(sleeve), colour: SLEEVE },
        Part { geom: Geom::Lines { segs, width: units_per_px }, colour: GUIDE },
    ]
}

/// A table direction (x across, y along) in the block's frame.
fn local(d: Dir2, side: Dir2, along: Dir2) -> Dir2 {
    Dir2::new(side.vec() * d.x() + along.vec() * d.y()).unwrap_or(side)
}

fn ring_segs(pts: &[Point2]) -> Vec<[Point2; 2]> {
    (0..pts.len()).map(|i| [pts[i], pts[(i + 1) % pts.len()]]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_round_end_is_the_erasing_width_and_the_body_leans_away() {
        let tip = Point2::new(10.0, 20.0);
        let [body, sleeve, edges] = rubber(tip, 4.0, 0.5);
        let Geom::Ink(ring) = &body.geom else { panic!("a filled body") };
        // Every point of the round end is on the circle the eraser takes; the far end is up and to the right.
        let end = &ring[..ring.len() - 2];
        assert!(end.iter().all(|p| (p.distance(tip) - 2.0).abs() < 1e-9));
        let back = ring[ring.len() - 1];
        assert!(back.x > tip.x && back.y > tip.y, "{back:?}");
        // The side away from the body is round: its lowest point is a radius below the tip.
        let low = end.iter().map(|p| p.y).fold(f64::MAX, f64::min);
        assert!(low < tip.y - 1.9, "{low}");
        assert!(matches!(sleeve.geom, Geom::Ink(ref s) if s.len() == 4));
        assert!(matches!(edges.geom, Geom::Lines { width, .. } if width == 0.5));
    }
}
