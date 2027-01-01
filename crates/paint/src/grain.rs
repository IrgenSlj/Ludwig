//! How high a paper stands at each of its cells: what a stick touches first, and what the light falls on.
//!
//! One rule for both, so that chalk lies on the bumps that one sees. Hills of a few sizes are added up, each size a smooth
//! field over a lattice that lies askew. The field repeats after [`PERIOD`] cells, so a page can show it as one tile.

use crate::surface::SIDE;
use std::cell::RefCell;

/// Cells after which a paper repeats, along and up: 64 mm.
pub const PERIOD: i32 = 512;

/// A paper's surface. Its mean height is half way; the parts say how far it leaves it, together at most 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grain {
    /// Hills of 2 mm, 1 mm and half a mm.
    pub hills: [f32; 3],
    /// Fibres: each cell for itself.
    pub fibre: f32,
}

impl Grain {
    /// All papers; a page names one by its place here.
    pub const ALL: [Grain; 4] = [Grain::SMOOTH, Grain::FINE, Grain::ROUGH, Grain::CARD];

    /// Pressed smooth: a pen runs over it, chalk lies evenly.
    pub const SMOOTH: Grain = Grain { hills: [0.0, 0.03, 0.05], fibre: 0.1 };
    /// Drawing paper with a fine tooth.
    pub const FINE: Grain = Grain { hills: [0.0, 0.08, 0.3], fibre: 0.2 };
    /// Watercolour paper: hills that water runs between.
    pub const ROUGH: Grain = Grain { hills: [0.25, 0.55, 0.1], fibre: 0.05 };
    /// Card: hard, with loose fibres.
    pub const CARD: Grain = Grain { hills: [0.04, 0.06, 0.15], fibre: 0.35 };

    /// The height of a cell, 0 to 255.
    pub fn height(&self, x: i32, y: i32) -> u8 {
        let mut up =
            self.fibre * ((part(x.rem_euclid(PERIOD), y.rem_euclid(PERIOD), 0) >> 8) as f32 / 8_388_607.5 - 1.0);
        for (i, share) in self.hills.iter().enumerate() {
            if *share > 0.0 {
                up += share * hill(x, y, 16 >> i, TURNS[i]);
            }
        }
        // Hills seldom add up to their whole height, so the sum is stretched, and cut where they do.
        (127.5 + 1.5 * 127.5 * up).clamp(0.0, 255.0) as u8
    }
}

/// So many tiles of paper, along and up, until it repeats.
const TILES: i32 = PERIOD / SIDE as i32;

/// A paper's heights, each tile of them worked out once: a run asks for the same ones with every stroke.
pub struct Heights {
    grain: Grain,
    tiles: RefCell<Vec<Option<Box<[u8]>>>>,
}

impl Heights {
    pub fn new(grain: Grain) -> Self {
        Self { grain, tiles: RefCell::new(vec![None; (TILES * TILES) as usize]) }
    }

    /// As [`Grain::height`].
    pub fn at(&self, x: i32, y: i32) -> u8 {
        let side = SIDE as i32;
        let (i, j) = (x.div_euclid(side).rem_euclid(TILES), y.div_euclid(side).rem_euclid(TILES));
        let tile = &mut self.tiles.borrow_mut()[(j * TILES + i) as usize];
        let of = |k: i32| self.grain.height(i * side + k % side, j * side + k / side);
        let cells = tile.get_or_insert_with(|| (0..side * side).map(of).collect());
        cells[(y.rem_euclid(side) * side + x.rem_euclid(side)) as usize]
    }
}

/// A number that belongs to a place of the lattice of `size`.
fn part(x: i32, y: i32, size: i32) -> u32 {
    let mut v = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ (size as u32) << 20;
    v = (v ^ (v >> 15)).wrapping_mul(0x2C1B_3C6D);
    v = (v ^ (v >> 12)).wrapping_mul(0x297A_2D39);
    v ^ (v >> 15)
}

/// How each size of hills is turned, as steps along and up: each way is about 4 long, so a lattice of four times the size has
/// hills of the size, it lies askew to the sheet, no two sizes alike, and still repeats with the paper.
const TURNS: [[i32; 2]; 3] = [[3, 2], [4, 1], [2, -3]];

/// A smooth field of -1 to 1 whose hills are about `size` cells wide: at each place of a lattice it has a slope of its own, and between
/// them it goes from one to the next. Heights in place of slopes would show the lattice's squares.
fn hill(x: i32, y: i32, size: i32, [a, b]: [i32; 2]) -> f32 {
    let wide = 4 * size;
    let (x, y) = (a * x + b * y, a * y - b * x);
    let (i, j) = (x.div_euclid(wide), y.div_euclid(wide));
    let (s, t) = (x.rem_euclid(wide) as f32 / wide as f32, y.rem_euclid(wide) as f32 / wide as f32);
    // One paper further along or up is (a, -b) or (b, a) blocks of `round` places here: blocks that differ by such have one number.
    let round = PERIOD / wide;
    let block = |i: i32, j: i32| (b * i.div_euclid(round) + a * j.div_euclid(round)).rem_euclid(a * a + b * b);
    let from = |di: i32, dj: i32| {
        let (i, j) = (i + di, j + dj);
        let slope = part(i.rem_euclid(round), j.rem_euclid(round), size + 32 * block(i, j));
        let share = |v: u32| (v & 0xffff) as f32 / 32_767.5 - 1.0;
        share(slope) * (s - di as f32) + share(slope >> 16) * (t - dj as f32)
    };
    let ease = |v: f32| v * v * (3.0 - 2.0 * v);
    let between = |low: f32, high: f32, v: f32| low + (high - low) * v;
    let low = between(from(0, 0), from(1, 0), ease(s));
    let top = between(from(0, 1), from(1, 1), ease(s));
    between(low, top, ease(t)) * STEEP
}

/// So that the field's own height is that of its share of a paper: few of its hills would reach 1 without.
const STEEP: f32 = 2.5;
