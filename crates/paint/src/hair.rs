//! Ink, laid with a tuft: soft hair that comes to a point, or a flat row of stiff bristles.
//!
//! The tuft is a row of strands across its way, as in [`crate::tuft`], and ink has no thickness. Soft hair spreads under the hand: the harder it is
//! pressed, the wider the row, and the strands go apart with it. Each strand has ink for a way of its own length; then it dries, touches only the
//! paper's hills, and leaves nothing. So a long stroke ends in streaks. What a strand has left follows from its number and its way alone.

use crate::spare::Spare;
use crate::stick::{End, Kind, Line, Row, noise};
use crate::surface::{CELL_MM, SIDE, Surface, Tooth, over};

/// What a tuft is made of.
struct Hair {
    /// How wide it is under no hand, and how much a full press adds, of its width.
    least: f32,
    spreads: f32,
    /// A strand is so wide, mm, and has ink for so many widths of the tuft, the poorest and the richest.
    strand: f32,
    lasts: [f32; 2],
    /// How much the strands differ in the ink they leave.
    uneven: f32,
    /// How long the end of the tuft is, of its half width, and whether it is round.
    long: f32,
    round: bool,
}

const fn hair(kind: Kind) -> Hair {
    match kind {
        Kind::Bristle => {
            Hair { least: 1.0, spreads: 0.0, strand: 0.4, lasts: [3.0, 45.0], uneven: 0.9, long: 0.2, round: false }
        }
        _ => Hair { least: 0.1, spreads: 1.8, strand: 0.3, lasts: [25.0, 90.0], uneven: 0.4, long: 0.7, round: true },
    }
}

/// How wide a tuft gets under a full hand, of the width it has under half of one.
pub(crate) fn widest(kind: Kind) -> f32 {
    let h = hair(kind);
    h.least + h.spreads
}

/// The pigment of a full strand, in the surface's steps.
const INK: f32 = 22_000.0;
/// With less than this share of its ink a strand no longer reaches the hollows.
const DRY: f32 = 0.55;
/// Under a hand lighter than this it does not either, and how much of the paper's height each part of that is.
const LIGHT: f32 = 0.4;
const SKIPS: f32 = 1.1;
/// How sharply a strand leaves the paper between a hill and a hollow.
const SHARP: f32 = 8.0;
/// How wide a dab of soft hair is, of the tuft; one of bristles, of how long their end is.
const DAB: f32 = 0.7;

/// A strand: how high the paper must stand for it to touch, of 1, and how much of a full one's ink it leaves.
#[derive(Clone, Copy)]
struct Strand {
    from: f32,
    leaves: f32,
}

impl Surface {
    /// The tuft where it stands, for the way it goes until the next place.
    #[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
    pub(crate) fn inks(&mut self, line: &mut Line, [cx, cy, press]: [f32; 3], tooth: Tooth) {
        let h = hair(line.stick.kind);
        line.tuft.follows(line.gap);
        let (full, gone, [px, py]) = (line.radius / widest(line.stick.kind), line.tuft.gone, line.tuft.points);
        let reach = (full * (h.least + h.spreads * press)).max(0.5);
        let strands = strands(&h, full, line.stick.worth, gone, press);
        let middle = (strands.len() / 2) as f32;
        // The strands keep their places in the tuft: it is they that go apart.
        let apart = middle / reach;
        // Set down and not drawn on yet, it leaves a dab.
        let still = (px, py) == (0.0, 0.0);
        let long =
            if still { reach * if h.round { DAB } else { DAB * h.long } } else { (reach * h.long).max(line.gap) };
        let wide = if still { long } else { reach };
        let [ux, uy] = if still { [1.0, 0.0] } else { [px, py] };
        let round = still || h.round;
        let end = End::round(reach.max(long) + 1.0, cx, cy);
        let near = line.near(&end);
        let new = line.stick.colour.map(|c| f32::from(c) * f32::from(c));
        for at in over(end.xs, end.ys) {
            let tile = self.tile(at, tooth);
            for Row { y, x, cells, .. } in end.rows(at) {
                let (up, n) = (y as f32 + 0.5 - cy, cells.len());
                let (mut free, mut takes) = ([1.0f32; SIDE], [0.0f32; SIDE]);
                near.iter().for_each(|s: &&Spare| s.fill(x, y, &mut free[..n], 0.0));
                let thick = tile.thick.as_ref().map(|t| &t[cells.clone()]);
                let bound = &mut tile.bound.get_or_insert_with(|| vec![0; SIDE * SIDE].into())[cells.clone()];
                let there = tile.much[cells.clone()].iter_mut().zip(&tile.paper[cells.clone()]);
                for (k, (much, paper)) in there.enumerate() {
                    let over = (x + k as i32) as f32 + 0.5 - cx;
                    let (along, across) = (over * ux + up * uy, over * -uy + up * ux);
                    // How far inside its edge, in cells.
                    let inside = if round {
                        let (a, b) = (along / long, across / wide);
                        (1.0 - (a * a + b * b).sqrt()) * wide.min(long)
                    } else {
                        (wide - across.abs()).min(long - along.abs())
                    };
                    let strand = strands[((across * apart + middle).max(0.0) as usize).min(strands.len() - 1)];
                    let high = f32::from(*paper) / 255.0 + thick.map_or(0.0, |t| f32::from(t[k]) / 255.0);
                    let down = ((high - strand.from) * SHARP + 1.0).clamp(0.0, 1.0);
                    let here = (inside + 0.5).clamp(0.0, 1.0) * down * free[k];
                    let was = f32::from(*much);
                    takes[k] = if was > 0.0 { here } else { here.ceil() };
                    *much = (here * strand.leaves).max(was) as u16;
                    bound[k] = if here > 0.0 { *much } else { bound[k] };
                }
                for (plane, new) in tile.hue.iter_mut().zip(new) {
                    for (old, takes) in plane[cells.clone()].iter_mut().zip(takes) {
                        let was = f32::from(*old);
                        *old = (was + (new - was) * takes + 0.5) as u16;
                    }
                }
            }
        }
    }
}

/// The strands from one side of the tuft to the other, four places for each: between two it is a mean of them.
fn strands(h: &Hair, full: f32, worth: f32, gone: f32, press: f32) -> Vec<Strand> {
    let many = (2.0 * full * CELL_MM as f32 * worth / h.strand).clamp(3.0, 400.0) as i32;
    let part = |strand: i32, salt: i32| (noise(strand, salt) & 0xffff) as f32 / 65_536.0;
    let light = (LIGHT - press).max(0.0) * SKIPS;
    let one = |k: i32| {
        let (of, t) = (k / 4, (k % 4) as f32 / 4.0);
        let mix = |salt: i32| part(of, salt) * (1.0 - t) + part(of + 1, salt) * t;
        let lasts = (h.lasts[0] + (h.lasts[1] - h.lasts[0]) * mix(0x2b3d)) * 2.0 * full;
        let gone = (gone / lasts).min(1.0);
        let has = 1.0 - gone * gone;
        // A dry one goes over every hill at last.
        let from = (1.0 - has / DRY).max(0.0) * (1.0 + 1.0 / SHARP) + light * (0.5 + mix(0x6c11));
        let thin = mix(0x3e07);
        let from = if has > 0.0 { from } else { f32::INFINITY };
        Strand { from, leaves: INK * (1.0 - h.uneven * thin * thin) }
    };
    (0..=4 * many).map(one).collect()
}
