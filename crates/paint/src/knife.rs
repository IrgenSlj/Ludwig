//! The palette knife: a blade across its way.
//!
//! It spreads the paint it has, thick and flat, and that is soon gone. What stands higher than the blade it takes along: each cell gives what is
//! too much to one before the blade, or beside it, and gets it again when the blade is there. So nothing is kept on the blade, nothing
//! that lay there is lost, and a ridge goes before it and stays along its edges.

use crate::stick::{End, Line, Row, noise};
use crate::surface::{CELL_MM, SIDE, Surface, Tooth, over};
use crate::tuft::{DARK, FULL, PIGMENT, SHOWS, stirred};

/// How thick a full blade lays it, in thousandths of a mm, and what is left where it scrapes.
const LAYS: f32 = 420.0;
const LEAVES: f32 = 30.0;
/// It has paint for so many of its widths.
const LASTS: f32 = 6.0;
/// Of the brush's width, how wide the blade is, and how long what of it touches.
const WIDE: f32 = 0.92;
const LONG: f32 = 0.16;
/// From here on, of the blade's half, paint goes to the side and not before it.
const EDGE: f32 = 0.86;
/// How far before the blade its roll of paint reaches, of the room there is.
const ROLL: f32 = 0.25;
/// So much of its paint over another covers that, in thousandths of a mm.
const COVERS: f32 = 50.0;
/// No heap is higher.
const HIGHEST: f32 = 60_000.0;
/// How uneven the blade's own edge leaves the paint, in bands so wide, mm.
const UNEVEN: f32 = 0.25;
const BAND: f32 = 1.3;

/// What a cell has too much of, and where it goes.
struct Heap {
    to: (i32, i32),
    much: u16,
    hue: [f32; 3],
}

impl Surface {
    /// The blade where it stands, for the way it goes until the next place.
    pub(crate) fn scrapes(&mut self, line: &mut Line, [cx, cy, press]: [f32; 3], tooth: Tooth) {
        line.tuft.follows(line.gap);
        let ([px, py], radius) = (line.tuft.points, line.radius);
        let still = (px, py) == (0.0, 0.0);
        let end = End::at(line, cx, cy);
        let near = line.near(&end);
        let (half, long) = (radius * WIDE, (radius * LONG).max(1.5));
        // Set down and not drawn on yet, it leaves a spot.
        let (half, [px, py]) = if still { (long, [1.0, 0.0]) } else { (half, [px, py]) };
        let full = (1.0 - line.tuft.gone / (LASTS * 2.0 * radius)).max(0.0);
        let band = (BAND / (CELL_MM as f32 * line.stick.worth)).max(2.0);
        let uneven = |across: f32| {
            let (of, t) = ((across / band).floor(), across / band - (across / band).floor());
            let part = |k: i32| (noise(k, 0x4b1f) & 0xff) as f32 / 255.0;
            1.0 + UNEVEN * (part(of as i32) * (1.0 - t) + part(of as i32 + 1) * t - 0.5)
        };
        let new = line.stick.colour.map(|c| (f32::from(c) * f32::from(c)).max(DARK));
        let mut heaps = Vec::new();
        for at in over(end.xs, end.ys) {
            let tile = self.tile(at, tooth);
            for Row { y, x, cells, .. } in end.rows(at) {
                let up = y as f32 + 0.5 - cy;
                let mut free = [1.0f32; SIDE];
                near.iter().for_each(|s| s.fill(x, y, &mut free[..cells.len()], 0.0));
                for (k, i) in cells.enumerate() {
                    let over = (x + k as i32) as f32 + 0.5 - cx;
                    let (along, across) = (over * px + up * py, over * -py + up * px);
                    if across.abs() >= half || along.abs() >= long || free[k] == 0.0 {
                        continue;
                    }
                    let thick = tile.thick.get_or_insert_with(|| vec![0; SIDE * SIDE].into());
                    let was = f32::from(thick[i]);
                    let lays = LAYS * full * (1.35 - 0.9 * press) * uneven(across);
                    let hills = (128.0 - f32::from(tile.paper[i])) * SHOWS;
                    let level = (LEAVES * (1.5 - press) + lays + hills).max(4.0);
                    if was > level {
                        let much = (was - level) as u16;
                        // To the side from near its edge, else before it.
                        let goes = if across.abs() > half * EDGE {
                            let far = (half - across.abs() + 1.0) * across.signum();
                            [over - py * far, up + px * far]
                        } else {
                            // A roll of paint, as deep as the brush's circle leaves room for.
                            let room = ((radius * radius - across * across).max(0.0).sqrt() - long).max(0.0);
                            let luck = (noise(x + k as i32, y) & 0xff) as f32 / 255.0;
                            let far = long - along + 1.0 + room * luck * luck * ROLL;
                            [over + px * far, up + py * far]
                        };
                        let to = ((cx + goes[0]).floor() as i32, (cy + goes[1]).floor() as i32);
                        // Nothing is pushed under tape: what would go there stays.
                        let mut bare = [1.0f32];
                        near.iter().for_each(|s| s.fill(to.0, to.1, &mut bare, 0.0));
                        if bare[0] == 0.0 {
                            continue;
                        }
                        thick[i] -= much;
                        let hue = [0, 1, 2].map(|c| f32::from(tile.hue[c][i]));
                        heaps.push(Heap { to, much, hue });
                    } else if lays > 0.0 && was < level {
                        // It lies over what is there, and a little of that comes through.
                        let covers = ((level - was) / COVERS).min(1.0);
                        let covers = covers * (0.8 + 0.2 * uneven(across * 5.0)).min(1.0);
                        let covers = if was > 0.0 { covers } else { 1.0 };
                        thick[i] = level as u16;
                        for (plane, new) in tile.hue.iter_mut().zip(new) {
                            let old = f32::from(plane[i]).max(DARK);
                            plane[i] = (stirred(old, new, covers) + 0.5) as u16;
                        }
                    }
                    let stands = f32::from(thick[i]);
                    if stands > 0.0 {
                        tile.much[i] = (stands * PIGMENT).min(FULL) as u16;
                    }
                }
            }
        }
        let side = SIDE as i32;
        for Heap { to: (x, y), much, hue } in heaps {
            let tile = self.tile((x.div_euclid(side), y.div_euclid(side)), tooth);
            let i = (y.rem_euclid(side) * side + x.rem_euclid(side)) as usize;
            let thick = tile.thick.get_or_insert_with(|| vec![0; SIDE * SIDE].into());
            let was = f32::from(thick[i]);
            let all = (was + f32::from(much)).min(HIGHEST);
            thick[i] = all as u16;
            for (plane, new) in tile.hue.iter_mut().zip(hue) {
                let old = f32::from(plane[i]).max(DARK);
                plane[i] = (stirred(old, new.max(DARK), f32::from(much) / (was + f32::from(much))) + 0.5) as u16;
            }
            tile.much[i] = (all * PIGMENT).min(FULL).max(f32::from(tile.much[i])) as u16;
        }
    }
}
