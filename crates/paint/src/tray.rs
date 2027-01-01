//! The slots of a palette, in which paints are mixed: with water (7.4, A12), or thick ones with each other (7.5).
//!
//! A brush comes down in a slot and leaves a brushful there; as it is moved it pushes what lies under it along, and stirs it; when it lifts
//! it has the colour that is under it. What lies in a slot runs together slowly by itself, where it is wet; thick paint stays where it is put. The brush has one colour, and takes
//! one only from a slot, never from the sheet.
//!
//! No document holds any of this: a stroke is told its colour alone.

use crate::tuft::{DARK, SCATTERS};
use crate::wash::{DEEP, paint, through};

/// Cells along a slot's side; what lies in it stays within the circle.
pub const SIDE: usize = 64;
/// How far the brush reaches, in cells.
const REACH: f32 = 13.0;
/// A cell holds so many brushfuls; what comes more runs over.
const DEEPEST: f32 = 4.0;
/// Water runs onto a dry cell only from one with more than this.
const HOLDS: f32 = 0.35;
/// The share of a difference that goes to each side in a step.
const RUNS: f32 = 0.12;
/// How much of what lies under the brush goes with it, and how much of it is stirred to one in a cell's way.
const PUSHED: f32 = 0.5;
const STIRRED: f32 = 0.06;
/// Steps after which a slot lies still when nobody touches it.
const STILL: u32 = 240;

/// How much lies in a cell, in brushfuls. Then its paint: how much red, green and blue it takes from the light; of thick paint, how much of each it
/// swallows, and last how much it throws back. All of it adds up, so stirring is a sum.
type Cell = [f32; 7];
/// The light of white, as a tile counts it.
const WHITE: f32 = 65_025.0;

/// One slot, and the brush if it is in it.
#[derive(Clone)]
pub struct Slot {
    thick: bool,
    cells: Vec<Cell>,
    brush: Option<[f32; 2]>,
    left: u32,
}

impl Default for Slot {
    fn default() -> Self {
        Self { thick: false, cells: vec![[0.0; 7]; SIDE * SIDE], brush: None, left: 0 }
    }
}

impl Slot {
    /// One for oil and acrylic: white makes a colour lighter there, and nothing runs.
    pub fn thick() -> Self {
        Self { thick: true, ..Self::default() }
    }

    /// All that lies in it is wiped out.
    pub fn empty(&mut self) {
        *self = Self { thick: self.thick, ..Self::default() };
    }

    /// The brush comes down and leaves a brushful of its colour; of white, clear water, or white paint in a slot of thick ones.
    pub fn press(&mut self, at: [f32; 2], colour: [u8; 3]) {
        let paint = if self.thick { paste(colour) } else { thin(colour) };
        for (i, share) in under(at) {
            let cell = &mut self.cells[i];
            cell[0] += share;
            cell[1..].iter_mut().zip(paint).for_each(|(had, new)| *had += new * share);
            let over = (DEEPEST / cell[0].max(1e-6)).min(1.0);
            cell.iter_mut().for_each(|v| *v *= over);
        }
        self.brush = Some(at);
        self.left = self.runs();
    }

    /// For how many steps what was touched runs.
    fn runs(&self) -> u32 {
        if self.thick { 0 } else { STILL }
    }

    /// The brush goes on to a place, a cell at a time.
    pub fn stir(&mut self, to: [f32; 2]) {
        let Some(from) = self.brush else { return };
        let way = [to[0] - from[0], to[1] - from[1]];
        let steps = (way[0].abs().max(way[1].abs()).ceil() as usize).min(4 * SIDE);
        for k in 0..steps {
            let at = [0, 1].map(|a| from[a] + way[a] * k as f32 / steps as f32);
            self.push(at, way.map(|v| v / steps as f32));
        }
        self.brush = Some(to);
        self.left = self.runs();
    }

    /// The brush lifts, with the colour that lies under it; none where it is dry.
    pub fn lift(&mut self) -> Option<[u8; 3]> {
        let at = self.brush.take()?;
        let mean = self.mean(at);
        (mean[0] > 0.01).then(|| self.colour(&mean))
    }

    /// What lies there runs on for some steps. Whether it still does.
    pub fn go(&mut self, steps: u32) -> bool {
        for _ in 0..steps.min(self.left) {
            self.run();
        }
        self.left = self.left.saturating_sub(steps);
        self.left > 0
    }

    /// Its picture: red, green, blue and how much it covers, a byte each, the top row first.
    pub fn picture(&self) -> Vec<u8> {
        let shown = |cell: &Cell| {
            let [red, green, blue] = self.colour(cell);
            [red, green, blue, ((cell[0] / HOLDS).min(1.0) * 255.0) as u8]
        };
        self.cells.iter().flat_map(shown).collect()
    }

    /// All the water and paint in it.
    pub fn all(&self) -> [f32; 4] {
        [0, 1, 2, 3].map(|k| self.cells.iter().map(|c| c[k]).sum())
    }

    /// What a brushful of this leaves on white paper.
    fn colour(&self, cell: &Cell) -> [u8; 3] {
        let all = cell[0].max(1e-6);
        let light = |k: usize| {
            let swallowed = WHITE * all / cell[1 + k].max(1e-6);
            let light = swallowed + SCATTERS * (cell[4 + k] * WHITE / all - swallowed);
            (light / WHITE).clamp(0.0, 1.0).sqrt()
        };
        let share = |k: usize| if self.thick { light(k) } else { through(cell[1 + k] / all / DEEP) };
        [0, 1, 2].map(|k| (share(k) * 255.0 + 0.5) as u8)
    }

    fn mean(&self, at: [f32; 2]) -> Cell {
        let (mut sum, mut shares) = ([0.0; 7], 0.0);
        for (i, share) in under(at) {
            sum.iter_mut().zip(self.cells[i]).for_each(|(sum, v)| *sum += v * share);
            shares += share;
        }
        sum.map(|v| v / f32::max(shares, 1e-6))
    }

    /// Each cell under the brush gives a share to where the brush takes it, and a little of itself to all the others.
    fn push(&mut self, at: [f32; 2], way: [f32; 2]) {
        let mean = self.mean(at);
        let mut comes = vec![[0.0; 7]; self.cells.len()];
        for (i, share) in under(at) {
            let (x, y) = ((i % SIDE) as f32 + way[0], (i / SIDE) as f32 + way[1]);
            let (left, low) = (x.floor(), y.floor());
            let (s, t) = (x - left, y - low);
            let goes = self.cells[i].map(|v| v * PUSHED * share);
            let four = [(0, 0, (1.0 - s) * (1.0 - t)), (1, 0, s * (1.0 - t)), (0, 1, (1.0 - s) * t), (1, 1, s * t)];
            for (a, b, part) in four {
                // What would go over the edge stays.
                let to = inside(left as i32 + a, low as i32 + b).unwrap_or(i);
                comes[to].iter_mut().zip(goes).for_each(|(v, goes)| *v += goes * part);
            }
            self.cells[i].iter_mut().zip(goes).for_each(|(v, goes)| *v -= goes);
        }
        self.cells
            .iter_mut()
            .zip(comes)
            .for_each(|(c, comes)| c.iter_mut().zip(comes).for_each(|(v, more)| *v += more));
        // Of each the same share goes into one pot, which is given back evenly: nothing is lost by it.
        let shares: f32 = under(at).map(|(_, share)| share).sum();
        let pot = self.mean(at).map(|v| v * STIRRED * shares);
        if mean[0] > 0.0 {
            for (i, share) in under(at) {
                let cell = &mut self.cells[i];
                cell.iter_mut().zip(pot).for_each(|(v, pot)| *v += share * (pot / shares - STIRRED * *v));
            }
        }
    }

    /// Water and paint go from a cell to the next by how much more there is.
    fn run(&mut self) {
        let was = self.cells.clone();
        for (i, j) in PAIRS.iter().flat_map(|by| (0..was.len()).map(move |i| (i, i + by))) {
            let beside = j < was.len() && (j % SIDE != 0 || j - i == SIDE);
            if !beside || !open(i) || !open(j) {
                continue;
            }
            let (a, b) = (&was[i], &was[j]);
            if a[0].min(b[0]) <= 0.0 && a[0].max(b[0]) < HOLDS {
                continue;
            }
            for k in 0..7 {
                let goes = (a[k] - b[k]) * RUNS;
                self.cells[i][k] -= goes;
                self.cells[j][k] += goes;
            }
        }
    }
}

/// From a cell to the one beside it, and to the one below.
const PAIRS: [usize; 2] = [1, SIDE];

/// Whether a cell is within the slot's circle.
fn open(i: usize) -> bool {
    inside((i % SIDE) as i32, (i / SIDE) as i32).is_some()
}

fn inside(x: i32, y: i32) -> Option<usize> {
    let off = [x, y].map(|v| v as f32 + 0.5 - SIDE as f32 / 2.0);
    let far = SIDE as f32 / 2.0 - 1.0;
    (off[0] * off[0] + off[1] * off[1] < far * far).then(|| y as usize * SIDE + x as usize)
}

/// The cells under a brush, and how much it lies on each: wholly in its middle, less at its edge.
fn under(at: [f32; 2]) -> impl Iterator<Item = (usize, f32)> {
    let range = |v: f32| (v - REACH).floor() as i32..=(v + REACH).ceil() as i32;
    let cells = range(at[1]).flat_map(move |y| range(at[0]).map(move |x| (x, y)));
    cells.filter_map(move |(x, y)| {
        let off = [x as f32 + 0.5 - at[0], y as f32 + 0.5 - at[1]];
        let share = ((1.0 - (off[0] * off[0] + off[1] * off[1]) / (REACH * REACH)) * 2.0).min(1.0);
        Some((inside(x, y)?, share)).filter(|_| share > 0.0)
    })
}

/// The paint of a brushful that is mostly water.
fn thin(colour: [u8; 3]) -> [f32; 6] {
    let [red, green, blue] = paint(colour).map(|v| v as f32);
    [red, green, blue, 0.0, 0.0, 0.0]
}

/// The paint of one that is all paint. Two of them mix as they do on the sheet (`crate::tuft::stirred`).
fn paste(colour: [u8; 3]) -> [f32; 6] {
    let light = colour.map(|c| (f32::from(c) * f32::from(c)).max(DARK) / WHITE);
    let [red, green, blue] = light;
    [1.0 / red, 1.0 / green, 1.0 / blue, red, green, blue]
}
