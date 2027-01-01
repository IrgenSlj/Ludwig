//! The paper as cells, in tiles.

use crate::light::Light;
use std::collections::BTreeMap;

/// A cell's side in mm: 203 to the inch, as fine as the finest of the paper's grain.
pub const CELL_MM: f64 = 0.125;
/// Cells along a tile's side: a tile is 8 mm of paper.
pub const SIDE: usize = 64;
/// Heights are counted in quarters of the paper's 256 steps.
pub const FINE: i32 = 4;

/// The paper's height at a cell, 0 to 255.
pub type Tooth<'a> = &'a dyn Fn(i32, i32) -> u8;

/// A square of cells. Row 0 is the lowest, as y runs up.
#[derive(Clone)]
pub struct Tile {
    pub(crate) paper: Box<[u8]>,
    /// How much pigment lies on a cell, in steps so fine that a light touch is one at least.
    pub(crate) much: Box<[u16]>,
    /// Its colour: red, green and blue, each for itself and squared, so that a mean of two is as light as both.
    pub(crate) hue: [Box<[u16]>; 3],
    /// How thick oil or acrylic lies there, in thousandths of a mm; none where no brush of it came.
    pub(crate) thick: Option<Box<[u16]>>,
    /// How much pigment there was when ink came last, which binds it: what is bound lies flat, and only dust over it stands on the paper's hills.
    pub(crate) bound: Option<Box<[u16]>>,
}

impl Tile {
    fn new(at: (i32, i32), tooth: Tooth) -> Tile {
        let side = SIDE as i32;
        let cell = |i: usize| tooth(at.0 * side + (i % SIDE) as i32, at.1 * side + (i / SIDE) as i32);
        let paper = (0..SIDE * SIDE).map(cell).collect();
        Tile {
            paper,
            much: vec![0; SIDE * SIDE].into(),
            hue: [(); 3].map(|()| vec![0; SIDE * SIDE].into()),
            thick: None,
            bound: None,
        }
    }

    /// How high a cell stands with what lies on it, in quarters of a step: pigment fills the hollows.
    #[inline]
    pub(crate) fn top(&self, i: usize) -> i32 {
        top(self.paper[i], self.much[i])
    }

    /// How high thick paint stands on a cell, in thousandths of a mm; 0 where there is none.
    #[inline]
    fn body(&self, i: usize) -> f32 {
        self.thick.as_ref().map_or(0.0, |t| f32::from(t[i]))
    }
}

/// How high a cell of paper stands with so much pigment on it.
#[inline]
pub(crate) fn top(paper: u8, much: u16) -> i32 {
    i32::from(paper) * FINE + i32::from(much >> 8)
}

/// A sheet's paint: the tiles that have some.
#[derive(Clone, Default)]
pub struct Surface {
    tiles: BTreeMap<(i32, i32), Tile>,
    pub(crate) light: Light,
    /// Each tile that a stick came to since [`Surface::touched`], as it was before; none where it was made then.
    was: BTreeMap<(i32, i32), Option<Tile>>,
}

/// The tiles that a box of cells touches, its corners included.
pub(crate) fn over(x: [i32; 2], y: [i32; 2]) -> impl Iterator<Item = (i32, i32)> {
    let side = SIDE as i32;
    let of = move |v: [i32; 2]| v[0].div_euclid(side)..=v[1].div_euclid(side);
    of(y).flat_map(move |j| of(x).map(move |i| (i, j)))
}

impl Surface {
    pub(crate) fn tile(&mut self, at: (i32, i32), tooth: Tooth) -> &mut Tile {
        let Self { tiles, was, .. } = self;
        was.entry(at).or_insert_with(|| tiles.get(&at).cloned());
        tiles.entry(at).or_insert_with(|| Tile::new(at, tooth))
    }

    /// Takes all paint away; the light stays.
    pub(crate) fn clear(&mut self) {
        *self = Self { light: self.light, ..Self::default() };
    }

    /// The tiles that were touched since this was asked last, as they were then.
    pub(crate) fn touched(&mut self) -> BTreeMap<(i32, i32), Option<Tile>> {
        std::mem::take(&mut self.was)
    }

    /// Puts a tile back as it was, or takes it away.
    pub(crate) fn put(&mut self, at: (i32, i32), tile: Option<Tile>) {
        match tile {
            Some(tile) => self.tiles.insert(at, tile),
            None => self.tiles.remove(&at),
        };
    }

    pub fn has(&self, at: (i32, i32)) -> bool {
        self.tiles.contains_key(&at)
    }

    /// The places of its tiles; the tile (0, 0) has its lowest left cell at the sheet's own zero.
    pub fn places(&self) -> impl Iterator<Item = (i32, i32)> + '_ {
        self.tiles.keys().copied()
    }

    /// The pigment on a cell; none where there is no tile.
    pub fn much(&self, x: i32, y: i32) -> u16 {
        self.cell(x, y).map_or(0, |(t, i)| t.much[i])
    }

    /// How thick oil or acrylic lies on a cell, in thousandths of a mm.
    pub fn thick(&self, x: i32, y: i32) -> u16 {
        self.cell(x, y).and_then(|(t, i)| Some(t.thick.as_ref()?[i])).unwrap_or(0)
    }

    fn cell(&self, x: i32, y: i32) -> Option<(&Tile, usize)> {
        let side = SIDE as i32;
        let tile = self.tiles.get(&(x.div_euclid(side), y.div_euclid(side)))?;
        Some((tile, (y.rem_euclid(side) * side + x.rem_euclid(side)) as usize))
    }

    /// A tile as red, green, blue and how much it covers, a byte each, the lowest row first. In the
    /// sheet's light thick pigment has a relief.
    pub fn picture(&self, at: (i32, i32)) -> Vec<u8> {
        let Some(tile) = self.tiles.get(&at) else { return vec![0; SIDE * SIDE * 4] };
        let side = SIDE as i32;
        let mut out = Vec::with_capacity(SIDE * SIDE * 4);
        for i in 0..SIDE * SIDE {
            let much = f32::from(tile.much[i]);
            if much == 0.0 {
                out.extend([0; 4]);
                continue;
            }
            let (x, y) = (i as i32 % side, i as i32 / side);
            let height = |x: i32, y: i32| {
                if (0..side).contains(&x) && (0..side).contains(&y) {
                    return tile.top((y * side + x) as usize);
                }
                self.cell(at.0 * side + x, at.1 * side + y).map_or(tile.top(i), |(t, i)| t.top(i))
            };
            // The slope towards the light; it shows the more, the more pigment there is.
            let [along, up] = [height(x + 1, y) - height(x - 1, y), height(x, y + 1) - height(x, y - 1)];
            let slope = along as f32 * self.light.grain[0] + up as f32 * self.light.grain[1];
            let cover = much / (much + COVERS);
            let dust = tile.bound.as_ref().map_or(cover, |b| {
                let over = (much - f32::from(b[i])).max(0.0);
                over / (over + COVERS)
            });
            let light = 1.0 + (slope * RELIEF).clamp(-0.3, 0.3) * dust;
            let (light, glint) = if tile.body(i) == 0.0 { (light, 0.0) } else { self.shines(tile, at, [x, y]) };
            let byte = |v: f32| v.clamp(0.0, 255.0) as u8;
            out.extend([0, 1, 2].map(|c| byte(f32::from(tile.hue[c][i]).sqrt() * light + glint + 0.5)));
            out.push(byte(cover * WHOLE + 0.5));
        }
        out
    }

    /// How light thick paint is at a cell of a tile, of 1 where it lies flat, and the glint on it, of 255.
    fn shines(&self, tile: &Tile, at: (i32, i32), [x, y]: [i32; 2]) -> (f32, f32) {
        let side = SIDE as i32;
        let here = tile.body((y * side + x) as usize);
        let high = |x: i32, y: i32| {
            if (0..side).contains(&x) && (0..side).contains(&y) {
                return tile.body((y * side + x) as usize);
            }
            self.cell(at.0 * side + x, at.1 * side + y).map_or(here, |(t, i)| t.body(i))
        };
        let steep = STEEP / (2.0 * CELL_MM as f32 * 1_000.0);
        let (u, v) = ((high(x + 1, y) - high(x - 1, y)) * steep, (high(x, y + 1) - high(x, y - 1)) * steep);
        let one = 1.0 / (1.0 + u * u + v * v).sqrt();
        let towards = |[a, b, c]: [f32; 3]| ((c - a * u - b * v) * one).max(0.0);
        let Light { to, half, glint: most, .. } = self.light;
        let mut glint = towards(half);
        (0..5).for_each(|_| glint *= glint);
        (DIM + (1.0 - DIM) * (towards(to) / to[2]).min(BRIGHTEST), most * glint)
    }
}

/// Slopes are drawn so much steeper than they are; the light from all round, of 1; and the most of the sun's own on a slope that faces it, of
/// what flat paint has.
const STEEP: f32 = 1.5;
const DIM: f32 = 0.4;
const BRIGHTEST: f32 = 1.6;

/// So much pigment covers half of what lies under it.
const COVERS: f32 = 2_880.0;
/// A cell as full as any stick leaves it covers all.
const WHOLE: f32 = 255.0 * 1.06;
const RELIEF: f32 = 0.0012;
