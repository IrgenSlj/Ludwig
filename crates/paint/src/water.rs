//! Water on paper, and the paint in it (7.4, A11): what a wash does from the brush until it is dry.
//!
//! Water runs from high to low, paper and water together, and takes its paint along. It stays within the edge that the brush gave it, as
//! dry paper holds it back. While the hand goes on nearby all stays wet, so a field that is laid row by row is one. When it rests the water
//! dries, fastest at the edge; more water follows there, and the paint that comes with it stays: so the dark rim comes by itself.
//! Two that are wet together run into each other; one on a dry one lies over it.
//!
//! The water's cells are coarser than the paper's: half a millimetre looks as a quarter does and costs a sixteenth. Water and paint are
//! whole numbers that go from cell to cell, so no paint is made or lost. Time is counted in steps, so a wash that is played again is the
//! same to the bit.

use crate::grain::{self, Grain};
use crate::spare::Spare;
use crate::stick::Touch;
use crate::surface;
use std::collections::BTreeMap;

/// A water cell's side in mm.
pub const CELL_MM: f64 = 0.5;
/// Steps that the water makes in a second.
pub const STEPS_A_SECOND: u32 = 60;

/// Paper cells along a water cell.
pub(crate) const PAPER: i32 = (CELL_MM / surface::CELL_MM) as i32;
/// Water cells after which the paper repeats, along and up.
const PERIOD: i32 = grain::PERIOD / PAPER;
/// How much water a brush leaves, and the most that stands on a cell.
const LAID: i32 = 14_400;
const DEEPEST: i32 = 30_000;
/// Dry paper lets water in only from one that stands higher than this, and than its own hill: than half as much again as one stroke leaves.
const HOLDS: i32 = 22_000;
/// Water stays as it is for so many steps after a brush was near, and then dries slowly at first.
const RESTS: u64 = 180;
const SLOWLY: u64 = 60;
/// Near is in the same square of so many cells, or in one of the next ones.
const SQUARE: i32 = 16;
const NEAR: i32 = 2;
/// What dries in a step everywhere, and what more where all around is dry.
const DRIES: i32 = 48;
const AT_RIM: i32 = 1_200;
/// Deep water runs easier than shallow, but no more than this share of 16384 of a difference goes to each side in a step: from a quarter on,
/// two cells would pass it to and fro for ever.
const FASTEST: i32 = 3_400;
/// The share of the water on two cells that mixes in a step, so that paints bleed into each other where no water runs: of what stands higher
/// than this. Shallow water only brings paint to the rim.
const BLEEDS: f32 = 0.2;
const STANDS: i32 = 11_000;
/// How fast paint sinks to the paper: in the hollows faster.
const SINKS: i32 = 1_280;
/// How far around a cell looks for dry paper, in cells.
const AROUND: usize = 2;
/// So far from any water paper is dry again, and a later wash has an edge there.
const DRY: usize = 4;
/// Steps after which it looks again where the water's edge is.
pub(crate) const LOOKS: u64 = 8;
/// Until the next look water goes a cell a step at most: so far beyond it there are cells, and something may move.
const BEYOND: i32 = LOOKS as i32 + DRY as i32 + 1;
/// Cells that are made beyond those asked for, so that a brush on its way seldom asks.
const MARGIN: i32 = 32;

/// A wet brush: how wide it is in mm at half the hand's force, and how much red, green and blue its paint takes from the light,
/// on each cell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Brush {
    pub width: f64,
    pub paint: [i32; 3],
}

/// A field of cells: where its first one is, and how many it has along and up.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Frame {
    x: i32,
    y: i32,
    wide: usize,
    high: usize,
}

impl Frame {
    fn at(&self, x: i32, y: i32) -> Option<usize> {
        let (i, j) = (usize::try_from(x - self.x).ok()?, usize::try_from(y - self.y).ok()?);
        (i < self.wide && j < self.high).then_some(j * self.wide + i)
    }

    /// It, or a larger one that has these cells and some around them.
    fn with(&self, [x, y]: [i32; 2], [to_x, to_y]: [i32; 2]) -> Frame {
        if self.at(x, y).is_some() && self.at(to_x, to_y).is_some() {
            return *self;
        }
        let (mut low, mut high) = ([x - MARGIN, y - MARGIN], [to_x + MARGIN, to_y + MARGIN]);
        if self.wide > 0 {
            low = [low[0].min(self.x), low[1].min(self.y)];
            high = [high[0].max(self.x + self.wide as i32 - 1), high[1].max(self.y + self.high as i32 - 1)];
        }
        Frame { x: low[0], y: low[1], wide: (high[0] - low[0] + 1) as usize, high: (high[1] - low[1] + 1) as usize }
    }
}

/// The rows and columns in which something may move.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Span {
    low: [usize; 2],
    /// One past the last.
    high: [usize; 2],
}

/// What a row held before a step.
#[derive(Clone, Default)]
struct Old {
    water: Vec<i32>,
    /// The paint in a drop of it, of each colour.
    thick: [Vec<f32>; 3],
}

/// A sheet's water and the paint that came with it.
#[derive(Clone)]
pub struct Water {
    grain: Grain,
    /// The paper's heights until it repeats, as far as they are known; the others are less than 0.
    hills: Vec<i32>,
    frame: Frame,
    /// How high the paper stands, 0 to 1023.
    paper: Vec<i32>,
    water: Vec<i32>,
    /// The paint that swims, and what lies on the paper.
    swims: [Vec<i32>; 3],
    lies: [Vec<i32>; 3],
    /// All ones where the paper is wet, though its water may be gone; else 0.
    wet: Vec<i32>,
    /// How much water goes from a cell into the air in a step, if it has as much.
    airs: Vec<i32>,
    /// When a brush came last to a square, by how far up that is and along.
    came: BTreeMap<(i32, i32), u64>,
    /// The last stroke that came to a cell.
    stroke: Vec<u32>,
    steps: u64,
    span: Option<Span>,
}

impl Water {
    pub fn new(grain: Grain) -> Self {
        let none = || [(); 3].map(|()| Vec::new());
        Self {
            grain,
            hills: vec![-1; (PERIOD * PERIOD) as usize],
            frame: Frame::default(),
            paper: Vec::new(),
            water: Vec::new(),
            swims: none(),
            lies: none(),
            wet: Vec::new(),
            airs: Vec::new(),
            came: BTreeMap::new(),
            stroke: Vec::new(),
            steps: 0,
            span: None,
        }
    }

    /// Whether there is water that is not dry yet.
    pub fn wet(&self) -> bool {
        self.span.is_some()
    }

    /// The paint on a cell, in the water and under it, of each colour.
    pub fn paint(&self, x: i32, y: i32) -> [i32; 3] {
        let Some(i) = self.frame.at(x, y) else { return [0; 3] };
        [0, 1, 2].map(|k| self.swims[k][i] + self.lies[k][i])
    }

    /// A brush goes straight from one place to the next. A stroke wets a cell once, and more of them the harder the hand; none where
    /// one of the `spares`, in cells, keeps it off.
    pub fn lay(&mut self, stroke: u32, brush: &Brush, spares: &[Spare], from: &Touch, to: &Touch) {
        let cells = |t: &Touch| [(t.x / CELL_MM) as f32, (t.y / CELL_MM) as f32];
        let wide = |t: &Touch| (brush.width / CELL_MM / 2.0 * (0.5 + t.press.clamp(0.0, 1.0))) as f32;
        let ([a, b], [thin, thick]) = ([cells(from), cells(to)], [wide(from), wide(to)]);
        let far = thin.max(thick) + 1.0;
        let low = [0, 1].map(|k| (a[k].min(b[k]) - far).floor() as i32);
        let high = [0, 1].map(|k| (a[k].max(b[k]) + far).ceil() as i32);
        self.reach(low.map(|v| v - BEYOND), high.map(|v| v + BEYOND));
        let squares = [0, 1].map(|k| low[k].div_euclid(SQUARE)..=high[k].div_euclid(SQUARE));
        for j in squares[1].clone() {
            self.came.extend(squares[0].clone().map(|i| ((j, i), self.steps)));
        }
        let way = [b[0] - a[0], b[1] - a[1]];
        let long = (way[0] * way[0] + way[1] * way[1]).max(1e-6);
        let mut open = vec![true; (high[0] - low[0] + 1) as usize];
        for (x, y) in (low[1]..=high[1]).flat_map(|y| (low[0]..=high[0]).map(move |x| (x, y))) {
            if x == low[0] && !spares.is_empty() {
                open.fill(true);
                spares.iter().for_each(|spare| spare.fill(x, y, &mut open, false));
            }
            let Some(i) = self.frame.at(x, y).filter(|_| open[(x - low[0]) as usize]) else { continue };
            let off = [x as f32 + 0.5 - a[0], y as f32 + 0.5 - a[1]];
            let t = ((off[0] * way[0] + off[1] * way[1]) / long).clamp(0.0, 1.0);
            let (over, up) = (off[0] - way[0] * t, off[1] - way[1] * t);
            // The paper's hills make the edge uneven.
            let reach = thin + (thick - thin) * t + (self.paper[i] - 512) as f32 / 1024.0;
            if over * over + up * up >= reach * reach || reach <= 0.0 || self.stroke[i] == stroke {
                continue;
            }
            self.stroke[i] = stroke;
            self.water[i] = (self.water[i] + LAID).min(DEEPEST);
            self.wet[i] = -1;
            self.swims.iter_mut().zip(brush.paint).for_each(|(swims, paint)| swims[i] += paint);
        }
        let Frame { x, y, .. } = self.frame;
        let within = |at: [i32; 2], by: i32| [(at[0] - x + by) as usize, (at[1] - y + by) as usize];
        let (low, high) = (within(low, -BEYOND), within(high, BEYOND));
        let span = self.span.unwrap_or(Span { low, high });
        let least = [0, 1].map(|k| span.low[k].min(low[k]));
        self.span = Some(Span { low: least, high: [0, 1].map(|k| span.high[k].max(high[k])) });
        self.rims(Span { low, high });
    }

    /// Steps that went by.
    pub fn steps(&self) -> u64 {
        self.steps
    }

    /// Nothing moves until this step: for a sheet that is dry.
    pub fn wait(&mut self, until: u64) {
        self.steps = self.steps.max(until);
    }

    /// The cells among which something may move: the lowest and the highest.
    pub fn part(&self) -> Option<[[i32; 2]; 2]> {
        let Frame { x, y, .. } = self.frame;
        let place = |at: [usize; 2], less: i32| [x + at[0] as i32 - less, y + at[1] as i32 - less];
        self.span.map(|span| [place(span.low, 0), place(span.high, 1)])
    }

    /// All the cells that there are.
    pub fn whole(&self) -> Option<[[i32; 2]; 2]> {
        let Frame { x, y, wide, high } = self.frame;
        (wide > 0).then(|| [[x, y], [x + wide as i32 - 1, y + high as i32 - 1]])
    }

    /// Time goes by.
    pub fn go(&mut self, steps: u32) {
        for _ in 0..steps {
            if self.wet() {
                self.step();
            }
            self.steps += 1;
        }
    }

    /// Makes the cells from `low` to `high`, where there are none yet.
    fn reach(&mut self, low: [i32; 2], high: [i32; 2]) {
        let (was, now) = (self.frame, self.frame.with(low, high));
        if was == now {
            return;
        }
        fn laid<T: Copy + Default>(old: &[T], was: Frame, now: Frame) -> Vec<T> {
            let mut all = vec![T::default(); now.wide * now.high];
            for (j, row) in old.chunks_exact(was.wide.max(1)).enumerate() {
                if let Some(at) = now.at(was.x, was.y + j as i32) {
                    all[at..at + was.wide].copy_from_slice(row);
                }
            }
            all
        }
        let fields = self.swims.iter_mut().chain(&mut self.lies);
        for field in fields.chain([&mut self.water, &mut self.wet, &mut self.airs]) {
            *field = laid(field, was, now);
        }
        self.stroke = laid(&self.stroke, was, now);
        let (grain, hills) = (self.grain, &mut self.hills);
        let places = (0..now.high as i32).flat_map(|j| (0..now.wide as i32).map(move |i| (now.x + i, now.y + j)));
        let paper = places.map(|(x, y)| {
            let (x, y) = (x.rem_euclid(PERIOD), y.rem_euclid(PERIOD));
            let known = &mut hills[(y * PERIOD + x) as usize];
            if *known < 0 {
                *known = hill(grain, x, y);
            }
            *known
        });
        self.paper = paper.collect();
        // What may move is told by its place in the frame.
        let by = [(was.x - now.x) as usize, (was.y - now.y) as usize];
        let moved = |at: [usize; 2]| [at[0] + by[0], at[1] + by[1]];
        self.span = self.span.map(|span| Span { low: moved(span.low), high: moved(span.high) });
        self.frame = now;
    }

    /// Looks again where the water is, how near its edge, and which paper is dry.
    fn look(&mut self) {
        let Frame { wide, .. } = self.frame;
        let holds = |v: &[i32]| -> Option<Span> {
            let rows = || v.chunks_exact(wide).enumerate().filter(|(_, row)| row.iter().any(|v| *v != 0));
            let (first, last) = (rows().next()?.0, rows().next_back()?.0);
            let left = rows().filter_map(|(_, row)| row.iter().position(|v| *v != 0)).min()?;
            let right = rows().filter_map(|(_, row)| row.iter().rposition(|v| *v != 0)).max()?;
            Some(Span { low: [left, first], high: [right + 1, last + 1] })
        };
        let Some(Span { low, high: to }) = holds(&self.water) else {
            self.wet.fill(0);
            self.came.clear();
            self.span = None;
            return;
        };
        let Frame { x, y, .. } = self.frame;
        let corner = |at: [usize; 2], by: i32| [x + at[0] as i32 + by, y + at[1] as i32 + by];
        let (low, to) = (corner(low, -BEYOND), corner(to, BEYOND));
        self.reach(low, to);
        let Frame { x, y, wide, .. } = self.frame;
        let within = |at: [i32; 2]| [(at[0] - x) as usize, (at[1] - y) as usize];
        let span = Span { low: within(low), high: within(to) };
        let rows = |j: usize| j * wide + span.low[0]..j * wide + span.high[0];
        let within = |field: &[i32], of: fn(i32) -> i32| -> Vec<i32> {
            (span.low[1]..span.high[1]).flat_map(|j| field[rows(j)].iter().map(move |v| of(*v))).collect()
        };
        let across = span.high[0] - span.low[0];
        let near = mean(within(&self.water, |v| i32::from(v > 0)), across, DRY);
        let was = within(&self.wet, |v| v & 256);
        let wet: Vec<i32> = was.iter().zip(near).map(|(wet, near)| if near > 0 { *wet } else { 0 }).collect();
        self.wet.fill(0);
        for (j, row) in (span.low[1]..).zip(wet.chunks_exact(across)) {
            self.wet[rows(j)].iter_mut().zip(row).for_each(|(now, v)| *now = -(v >> 8));
        }
        self.span = Some(span);
        self.rims(span);
    }

    /// Works out how fast each cell of a part dries: by how near the edge it is, and how long ago a brush was near.
    fn rims(&mut self, Span { low, high }: Span) {
        let Frame { wide, high: top, .. } = self.frame;
        // The mean is taken twice, so it looks twice as far.
        let from = low.map(|v| v.saturating_sub(2 * AROUND));
        let to = [(high[0] + 2 * AROUND).min(wide), (high[1] + 2 * AROUND).min(top)];
        let across = to[0] - from[0];
        let row = |j: usize| self.wet[j * wide + from[0]..j * wide + to[0]].iter().map(|v| v & 256);
        let near = mean((from[1]..to[1]).flat_map(row).collect(), across, AROUND);
        let (mut up, mut share) = (None, Vec::new());
        for (j, row) in (from[1]..).zip(near.chunks_exact(across)).skip(low[1] - from[1]).take(high[1] - low[1]) {
            let square = (self.frame.y + j as i32).div_euclid(SQUARE);
            if up.replace(square) != Some(square) {
                share = self.rested(square, self.frame.x + low[0] as i32, high[0] - low[0]);
            }
            let airs = self.airs[j * wide + low[0]..j * wide + high[0]].iter_mut();
            for (airs, (around, share)) in airs.zip(row[low[0] - from[0]..].iter().zip(&share)) {
                *airs = ((DRIES + ((AT_RIM * (256 - around)) >> 8)) * share) >> 8;
            }
        }
    }

    /// For so many cells of a row of squares, from `x` on: the share of its full speed at which each dries, 0 to 256.
    fn rested(&self, row: i32, x: i32, many: usize) -> Vec<i32> {
        let share = |square: i32| {
            let near = (row - NEAR..=row + NEAR).flat_map(|j| self.came.range((j, square - NEAR)..=(j, square + NEAR)));
            near.map(|(_, at)| self.steps.saturating_sub(at + RESTS).min(SLOWLY) * 256 / SLOWLY).min().unwrap_or(256)
                as i32
        };
        let mut out = Vec::with_capacity(many + SQUARE as usize);
        let mut at = x;
        while out.len() < many {
            let square = at.div_euclid(SQUARE);
            let end = (square + 1) * SQUARE;
            out.resize(out.len() + (end - at) as usize, share(square));
            at = end;
        }
        out.truncate(many);
        out
    }

    fn step(&mut self) {
        if self.steps.is_multiple_of(LOOKS) {
            self.look();
        }
        let Some(Span { low, high }) = self.span else { return };
        let wide = self.frame.wide;
        let row = |j: usize| j * wide + low[0]..j * wide + high[0];
        let mut flow = Flow::new(high[0] - low[0]);
        let (mut here, mut next) = (self.old(row(low[1])), Old::default());
        for j in low[1]..high[1] {
            let (this, above) = (row(j), row(j + 1));
            flow.along(self, this.clone(), &here);
            if j + 1 < high[1] {
                next = self.old(above.clone());
                flow.up(self, [this.clone(), above], [&here, &next]);
            }
            self.dries(this);
            std::mem::swap(&mut here, &mut next);
        }
    }

    fn old(&self, row: std::ops::Range<usize>) -> Old {
        let water = self.water[row.clone()].to_vec();
        let thick = [0, 1, 2].map(|k| {
            let swims = &self.swims[k][row.clone()];
            swims.iter().zip(&water).map(|(c, h)| *c as f32 / (*h).max(1) as f32).collect()
        });
        Old { water, thick }
    }

    /// Water goes into the air, and paint to the paper.
    fn dries(&mut self, row: std::ops::Range<usize>) {
        let water = &mut self.water[row.clone()];
        water.iter_mut().zip(&self.airs[row.clone()]).for_each(|(h, airs)| *h = (*h - airs).max(0));
        let (water, paper) = (&self.water[row.clone()], &self.paper[row.clone()]);
        for (swims, lies) in self.swims.iter_mut().zip(&mut self.lies) {
            let paint = swims[row.clone()].iter_mut().zip(&mut lies[row.clone()]);
            for ((swims, lies), (h, z)) in paint.zip(water.iter().zip(paper)) {
                let sinks = if *h > 0 { ((*swims >> 4) * (SINKS - z)) >> 16 } else { *swims };
                *swims -= sinks;
                *lies += sinks;
            }
        }
    }
}

/// What goes between two rows of cells, or along one.
struct Flow {
    /// Water, more than 0 from the first to the second.
    water: Vec<i32>,
    paint: [Vec<i32>; 3],
    /// How much of the water that stands on both mixes.
    shared: Vec<f32>,
}

impl Flow {
    fn new(long: usize) -> Self {
        Self { water: vec![0; long], paint: [(); 3].map(|()| vec![0; long]), shared: vec![0.0; long] }
    }

    /// Works out what goes from the cells `a` to `b`, by their water, paper and whether they are wet.
    fn between(&mut self, a: [&[i32]; 3], b: [&[i32]; 3], thick: [[&[f32]; 3]; 2]) {
        let ([water, paper, wet], [water_b, paper_b, wet_b]) = (a, b);
        let of = water.iter().zip(paper).zip(wet).zip(water_b.iter().zip(paper_b).zip(wet_b));
        for (flow, (((h, z), wet), ((h_b, z_b), wet_b))) in self.water.iter_mut().zip(of) {
            // A quarter at most to each side. Into dry paper only from deep water.
            let open = |from: i32, wet: i32, z: i32| (from >> 2) & (wet | -i32::from(from > HOLDS + z));
            let falls = ((z + h - z_b - h_b) * ((h + h_b) >> 3).min(FASTEST)) / 16_384;
            *flow = falls.min(open(*h, *wet_b, *z_b)).max(-open(*h_b, *wet, *z));
        }
        for (shared, (h, h_b)) in self.shared.iter_mut().zip(water.iter().zip(water_b)) {
            *shared = ((*h).min(*h_b) - STANDS).max(0) as f32 * BLEEDS;
        }
        for (k, paint) in self.paint.iter_mut().enumerate() {
            let thick = thick[0][k].iter().zip(thick[1][k]);
            let both = self.water.iter().zip(&self.shared);
            for ((paint, (q, both)), (a, b)) in paint.iter_mut().zip(both).zip(thick) {
                *paint = (*q as f32 * if *q > 0 { *a } else { *b } + *both * (*a - *b)) as i32;
            }
        }
    }

    /// Takes what goes from the cells at `from` and brings it to those at `to`.
    fn moves(&self, water: &mut Water, from: std::ops::Range<usize>, to: std::ops::Range<usize>) {
        let swims = water.swims.iter_mut().zip(&self.paint);
        for (field, flow) in swims.chain([(&mut water.water, &self.water)]) {
            field[from.clone()].iter_mut().zip(flow).for_each(|(v, q)| *v -= q);
            field[to.clone()].iter_mut().zip(flow).for_each(|(v, q)| *v += q);
        }
        water.wet[from].iter_mut().zip(&self.water).for_each(|(wet, q)| *wet |= -i32::from(*q < 0));
        water.wet[to].iter_mut().zip(&self.water).for_each(|(wet, q)| *wet |= -i32::from(*q > 0));
    }

    /// Along a row.
    fn along(&mut self, water: &mut Water, row: std::ops::Range<usize>, old: &Old) {
        let (from, to) = (row.start..row.end - 1, row.start + 1..row.end);
        let n = from.len();
        let side = |at: usize, cells: &std::ops::Range<usize>| {
            [&old.water[at..at + n], &water.paper[cells.clone()], &water.wet[cells.clone()]]
        };
        let thick = [0, 1].map(|at| [0, 1, 2].map(|k| &old.thick[k][at..at + n]));
        self.between(side(0, &from), side(1, &to), thick);
        self.water[n..].fill(0);
        self.paint.iter_mut().for_each(|paint| paint[n..].fill(0));
        self.moves(water, from, to);
    }

    /// From a row to the one above it.
    fn up(&mut self, water: &mut Water, [from, to]: [std::ops::Range<usize>; 2], [old, above]: [&Old; 2]) {
        let a = [&old.water[..], &water.paper[from.clone()], &water.wet[from.clone()]];
        let b = [&above.water[..], &water.paper[to.clone()], &water.wet[to.clone()]];
        let thick = [old, above].map(|old| [0, 1, 2].map(|k| &old.thick[k][..]));
        self.between(a, b, thick);
        self.moves(water, from, to);
    }
}

/// How high the paper stands at a water cell, 0 to 1023: the mean of its own cells, stretched, as a mean leaves less of its hills.
fn hill(grain: Grain, x: i32, y: i32) -> i32 {
    let own = |i: i32| i32::from(grain.height(x * PAPER + i % PAPER, y * PAPER + i / PAPER));
    let mean = (0..PAPER * PAPER).map(own).sum::<i32>() * 4 / (PAPER * PAPER);
    (512 + (mean - 512) * 3 / 2).clamp(0, 1023)
}

/// Of each cell of a field, which has so many along, the mean around it: twice over a square of `by` cells to each side. Beyond the field
/// is nothing. One that holds anything is at least 1.
fn mean(mut field: Vec<i32>, wide: usize, by: usize) -> Vec<i32> {
    let square = 2 * by + 1;
    let share = |now: &mut [i32], sum: &[i32]| {
        now.iter_mut().zip(sum).for_each(|(now, sum)| *now = (sum + square as i32 - 1) / square as i32);
    };
    let mut sum = vec![0; wide];
    let mut row = vec![0; wide + 2 * by];
    for _ in 0..2 {
        for now in field.chunks_exact_mut(wide) {
            row[by..by + wide].copy_from_slice(now);
            sum.fill(0);
            (0..square).for_each(|d| sum.iter_mut().zip(&row[d..]).for_each(|(sum, v)| *sum += v));
            share(now, &sum);
        }
        let was = field.clone();
        for (j, now) in field.chunks_exact_mut(wide).enumerate() {
            sum.fill(0);
            let rows = was.chunks_exact(wide).skip(j.saturating_sub(by)).take(j.min(by) + by + 1);
            rows.for_each(|row| sum.iter_mut().zip(row).for_each(|(sum, v)| *sum += v));
            share(now, &sum);
        }
    }
    field
}
