//! What a material is like at a point in space (4.20): no picture is laid on a face, a recipe of a few numbers is asked at each point.
//! So nothing repeats, it is sharp from near by, and a cut shows what lies inside.
//!
//! The page paints by the same recipe in the graphics' own language (`apps/pad/matter3d.js`). Here is how it is meant; the points in
//! `fixtures/matter` hold the two together. Lengths are mm, and all is counted as the graphics do, in `f32`.

type At = [f32; 3];

/// Concrete, as its mould left it. All but the boards are shares from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Concrete {
    /// How wide the boards of its mould were; 0 for a smooth one.
    pub boards: f32,
    /// How uneven its colour is.
    pub clouds: f32,
    /// How many holes the air left in its face.
    pub pores: f32,
    /// How clearly the stones stand out where it is cut.
    pub stones: f32,
}

/// Concrete of which no more is said.
pub const POURED: Concrete = Concrete { boards: 0.0, clouds: 0.6, pores: 0.5, stones: 1.0 };

/// Where a face is looked at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    /// In the part's own space.
    pub at: At,
    /// Over the ground.
    pub high: f32,
    /// The way the face looks.
    pub normal: At,
    /// How wide a px of the picture is there. What is smaller is not told, or it would flicker.
    pub px: f32,
}

/// What is found there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Found {
    /// What to multiply the material's own red, green and blue by.
    pub shade: At,
    /// How far under the face it lies.
    pub deep: f32,
}

/// How long a board is.
const BOARD: f32 = 2400.0;

impl Concrete {
    /// What its face is like.
    pub fn face(&self, spot: &Spot) -> Found {
        let Spot { at, px, .. } = *spot;
        let p = askew(at);
        let mut shade = self.clouded(p, px);
        let (marks, mut deep) = self.boarded(spot);
        shade += marks;
        if px < 20.0 {
            let hole = pores(p, 46.0, 0.5 * self.pores, px).max(pores(moved(p, 19.0), 21.0, 0.35 * self.pores, px));
            shade -= 0.5 * hole;
            deep += 2.0 * hole;
        }
        Found { shade: warmed(p, 1.0 + shade), deep }
    }

    /// What it is like inside, where it is cut: the same stone on both sides of the cut.
    pub fn inside(&self, at: At, px: f32) -> Found {
        let at = askew(at);
        let mut shade = self.clouded(at, px);
        // The edge of a stone is no circle.
        let bent = [0.0, 40.0, 80.0].map(|aside| 2.4 * cloud(scaled(moved(at, aside), 7.0)));
        let p = [at[0] + bent[0], at[1] + bent[1], at[2] + bent[2]];
        // The large ones first: a small one is seen only where none of those is.
        let mut free = 1.0;
        for (cell, aside) in [(34.0, 0.0), (27.0, 11.0), (19.0, 5.0), (12.0, 3.0), (8.0, 1.0)] {
            let (much, tone) = stone(moved(p, aside), cell, px);
            shade += free * much * self.stones * (0.34 * tone - 0.16);
            free *= 1.0 - much;
        }
        Found { shade: warmed(at, 1.0 + shade), deep: 0.0 }
    }

    fn clouded(&self, at: At, px: f32) -> f32 {
        let mut shade =
            self.clouds * (0.055 * cloud(scaled(at, 1900.0)) + 0.045 * cloud(moved(scaled(at, 430.0), 7.3)));
        for (size, much, aside) in [(110.0, 0.035 * self.clouds, 3.1), (9.0, 0.05, 0.0), (2.3, 0.05, 0.0)] {
            if px < size {
                shade += much * cloud(moved(scaled(at, size), aside)) * told(size, px);
            }
        }
        shade
    }

    /// What the boards of the mould left on an upright face: each with its own tone and grain, and a line between two.
    fn boarded(&self, spot: &Spot) -> (f32, f32) {
        let Spot { at, high, normal, px } = *spot;
        if self.boards <= 0.0 || normal[2].abs() >= 0.5 {
            return (0.0, 0.0);
        }
        let row = (high / self.boards).floor();
        let over = high - row * self.boards;
        let run = at[1] * normal[0] - at[0] * normal[1];
        let own = chance([row as i32, 17, 5]);
        let along = run + own * BOARD;
        let board = (along / BOARD).floor();
        let past = along - board * BOARD;
        let mut shade = 0.07 * (chance([row as i32, board as i32, 3]) - 0.5);
        shade += 0.05 * cloud([run / 190.0 + 31.0 * own, high / 5.0, 1.0]) * told(5.0, px);
        let line = |off: f32, wide: f32| 1.0 - smooth(wide, wide + px.max(0.8), off);
        let joint = line(over.min(self.boards - over), 1.2).max(line(past.min(BOARD - past), 0.8));
        (shade - 0.3 * joint * (3.0 / px.max(0.01)).min(1.0), joint)
    }
}

/// A number that says nothing of the cell it stands for, the same on each machine.
fn stir(cell: [i32; 3]) -> u32 {
    let mut v = cell.map(|n| (n as u32).wrapping_mul(1_664_525).wrapping_add(1_013_904_223));
    let mix = |v: &mut [u32; 3]| {
        for (to, a, b) in [(0, 1, 2), (1, 2, 0), (2, 0, 1)] {
            v[to] = v[to].wrapping_add(v[a].wrapping_mul(v[b]));
        }
    };
    mix(&mut v);
    v = v.map(|n| n ^ (n >> 16));
    mix(&mut v);
    v[0] ^ (v[1] >> 3) ^ (v[2] << 5)
}

/// The same from 0 to less than 1.
fn chance(cell: [i32; 3]) -> f32 {
    (stir(cell) >> 8) as f32 / 16_777_216.0
}

/// Four of them from 0 to 1.
fn chances(cell: [i32; 3]) -> [f32; 4] {
    let n = stir(cell);
    [0, 8, 16, 24].map(|shift| (n >> shift & 255) as f32 / 255.0)
}

/// Turned so that no wall and no floor lies along the cells: their rows would be seen on it.
fn askew(p: At) -> At {
    let [x, y, z] = p;
    [(2.0 * x - y + 2.0 * z) / 3.0, (2.0 * x + 2.0 * y - z) / 3.0, (2.0 * y - x + 2.0 * z) / 3.0]
}

fn moved(p: At, by: f32) -> At {
    p.map(|n| n + by)
}

fn scaled(p: At, size: f32) -> At {
    p.map(|n| n / size)
}

fn cell_of(p: At) -> [i32; 3] {
    p.map(|n| n.floor() as i32)
}

fn mix(a: f32, b: f32, much: f32) -> f32 {
    a * (1.0 - much) + b * much
}

fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A soft swell from -1 to 1, about one to each unit of length.
fn cloud(p: At) -> f32 {
    let c = cell_of(p);
    let f = p.map(|n| n - n.floor()).map(|f| f * f * (3.0 - 2.0 * f));
    let corner = |x: i32, y: i32| {
        let of = |z: i32| chance([c[0] + x, c[1] + y, c[2] + z]);
        mix(of(0), of(1), f[2])
    };
    let side = |x: i32| mix(corner(x, 0), corner(x, 1), f[1]);
    mix(side(0), side(1), f[0]) * 2.0 - 1.0
}

/// How much is still told of a thing so large where a px is so wide.
fn told(size: f32, px: f32) -> f32 {
    1.0 - smooth(0.25 * size, size, px)
}

/// How much of a ball is at `p` that lies whole in its cell, `n` of the way to each side and `r` from its middle.
fn ball(p: At, cell: f32, n: [f32; 4], r: f32, px: f32) -> f32 {
    let c = cell_of(scaled(p, cell));
    let off = [0, 1, 2].map(|i| p[i] - (c[i] as f32 + 0.3 + 0.4 * n[i]) * cell);
    let away = (off[0] * off[0] + off[1] * off[1] + off[2] * off[2]).sqrt();
    (1.0 - smooth(r - px, r + px, away)) * told(2.0 * r, px)
}

/// Holes, in so large a `share` of the cells; most of them are small.
fn pores(p: At, cell: f32, share: f32, px: f32) -> f32 {
    let n = chances(cell_of(scaled(p, cell)));
    if n[3] > share { 0.0 } else { ball(p, cell, n, cell * mix(0.06, 0.24, n[0] * n[0] * n[0]), px) }
}

/// The stone of a cell: how much of it is there, and its tone from 0 to 1.
fn stone(p: At, cell: f32, px: f32) -> (f32, f32) {
    let n = chances(cell_of(scaled(p, cell)));
    (ball(p, cell, n, cell * mix(0.3, 0.46, n[3]), px), n[1])
}

/// A little warmer here and cooler there.
fn warmed(at: At, shade: f32) -> At {
    let warm = cloud(moved(scaled(at, 900.0), 1.7));
    [0.012, 0.0, -0.02].map(|much| shade * (1.0 + much * warm))
}
