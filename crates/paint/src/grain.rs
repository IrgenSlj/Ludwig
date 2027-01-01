//! How high a paper stands at each of its cells: what a stick touches first, and what the light falls on.
//!
//! One rule for both, so that chalk lies on the bumps that one sees. Hills of a few sizes are added up, each size a smooth
//! field over a square lattice. The field repeats after [`PERIOD`] cells, so a page can show it as one tile.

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
        let mut up = self.fibre * part(x.rem_euclid(PERIOD), y.rem_euclid(PERIOD), 0);
        for (i, share) in self.hills.iter().enumerate() {
            if *share > 0.0 {
                up += share * hill(x, y, 16 >> i);
            }
        }
        // Hills seldom add up to their whole height, so the sum is stretched, and cut where they do.
        (127.5 + 1.5 * 127.5 * up).clamp(0.0, 255.0) as u8
    }
}

/// A value of -1 to 1 that belongs to a place of the lattice of `size`.
fn part(x: i32, y: i32, size: i32) -> f32 {
    let mut v = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ (size as u32) << 20;
    v = (v ^ (v >> 15)).wrapping_mul(0x2C1B_3C6D);
    v = (v ^ (v >> 12)).wrapping_mul(0x297A_2D39);
    ((v ^ (v >> 15)) >> 8) as f32 / 8_388_607.5 - 1.0
}

/// A smooth field between the values of a lattice `size` cells wide.
fn hill(x: i32, y: i32, size: i32) -> f32 {
    let (i, j) = (x.div_euclid(size), y.div_euclid(size));
    let ease = |v: i32| {
        let t = v.rem_euclid(size) as f32 / size as f32;
        t * t * (3.0 - 2.0 * t)
    };
    let (u, v) = (ease(x), ease(y));
    let at = |i: i32, j: i32| part(i.rem_euclid(PERIOD / size), j.rem_euclid(PERIOD / size), size);
    let low = at(i, j) + (at(i + 1, j) - at(i, j)) * u;
    let top = at(i, j + 1) + (at(i + 1, j + 1) - at(i, j + 1)) * u;
    low + (top - low) * v
}
