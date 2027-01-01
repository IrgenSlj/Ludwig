//! What a page asks of the paint, in bytes: to show a run of strokes as it is now, and a tile's picture. All numbers are 4 bytes, little end
//! first.
//!
//! A question is `run, grain, keep, n`, then `n` marks: `kind, width: f32, worth: f32, colour, ways`, then for each way its count and as many touches of
//! `x: f32, y: f32, press: f32`, of a can also `t: f32` and its lean along x and y, then the count of its spares and for each its count and as many corners `x: f32, y: f32`. Kinds are as [`Kind::of`] has them, grains places in [`Grain::ALL`], the colour is `0xRRGGBB`, and widths and places
//! are in cells. The first `keep` marks of the run stay, the new ones follow. The answer is `i: i32, j: i32, there` for each tile that changed;
//! one that is not there any more shows nothing.
//!
//! Washes need time to dry, so they have two questions. The first is as above, with `width: f32, colour, began` and the ways for each wash,
//! a touch being `x: f32, y: f32, press: f32, t: f32`, and then its spares; `began` is the time in ms (f64) and `t` the ms after it. It has no answer but
//! that it was taken. The second has the water go on, and is answered by whether it came to the end, and then the tiles.

use crate::grain::Grain;
use crate::light::Light;
use crate::run::{At, Mark, Run};
use crate::spare::Spare;
use crate::stick::{Kind, Stick, Touch};
use crate::surface::CELL_MM;
use crate::wash::{self, Dab, Wash, Washes};
use crate::water::{self, Brush};
use std::collections::BTreeMap;

/// A stick as wide as so many cells. Cells come as `f32`, here and from a book, so the two are the same to the bit.
pub fn stick(kind: Kind, wide: f32, worth: f32, colour: [u8; 3]) -> Stick {
    Stick { kind, width: f64::from(wide) * CELL_MM, colour, worth }
}

/// A touch at a place in cells.
pub fn touch([x, y, press]: [f32; 3]) -> Touch {
    Touch { x: f64::from(x) * CELL_MM, y: f64::from(y) * CELL_MM, press: f64::from(press), ..Touch::default() }
}

/// A touch of a can, with its time in ms and how it leans.
pub fn puff([x, y, press, t, along, up]: [f32; 6]) -> Touch {
    Touch { t: f64::from(t), lean: [along, up].map(f64::from), ..touch([x, y, press]) }
}

/// So many steps behind the clock are near enough to be shown: half a second.
const NEAR: u64 = 30;

/// Steps of the water by a time in ms.
pub fn steps(ms: f64) -> u64 {
    (ms.max(0.0) * f64::from(water::STEPS_A_SECOND) / 1000.0) as u64
}

/// A wash of a brush as wide as so many cells, which came down at a time in ms and went these ways: places in cells, how hard, and how
/// many ms after. The corners of its spares are in cells too.
pub fn wash(wide: f32, colour: [u8; 3], began: f64, ways: &[Vec<[f32; 4]>], spares: &[Vec<[f32; 2]>]) -> Wash {
    let at = steps(began);
    let dab = |&[x, y, press, t]: &[f32; 4]| {
        let after = steps(began + f64::from(t)).saturating_sub(at);
        Dab { touch: touch([x, y, press]), after: u32::try_from(after).unwrap_or(u32::MAX) }
    };
    // The water's cells are larger.
    let larger = (CELL_MM / water::CELL_MM) as f32;
    let spare = |ring: &Vec<[f32; 2]>| Spare::new(ring.iter().map(|p| p.map(|v| v * larger)).collect());
    Wash {
        brush: Brush { width: f64::from(wide) * CELL_MM, paint: wash::paint(colour) },
        at,
        ways: ways.iter().map(|way| way.iter().map(dab).collect()).collect(),
        spares: spares.iter().map(spare).collect(),
    }
}

/// The runs that a page shows, by its own numbers.
#[derive(Default)]
pub struct Runs {
    runs: BTreeMap<u32, (u32, Run)>,
    wet: BTreeMap<u32, (u32, Washes)>,
}

impl Runs {
    /// Answers a question; none for bytes that are not one.
    pub fn show(&mut self, question: &[u8]) -> Option<Vec<u8>> {
        let mut r = Reader(question);
        let [id, paper, keep, n] = [r.word()?, r.word()?, r.word()?, r.word()?];
        let grain = *Grain::ALL.get(paper as usize)?;
        let marks: Vec<Mark> = (0..n).map(|_| r.mark()).collect::<Option<_>>()?;
        // On another paper it is another run.
        let fresh = || (paper, Run::new(grain));
        let run = self.runs.entry(id).or_insert_with(fresh);
        if run.0 != paper {
            *run = fresh();
        }
        if keep as usize > run.1.marks().len() {
            return None;
        }
        let changed = run.1.show(keep as usize, &marks);
        Some(tiles(changed.iter().map(|at| (*at, run.1.surface().has(*at)))).collect())
    }

    /// Has the light on a run of sticks come from elsewhere ([`Light::from`]); answers with the tiles that changed. None for a run there is not.
    pub fn lit(&mut self, id: u32, to: [f32; 3]) -> Option<Vec<u8>> {
        let changed = self.runs.get_mut(&id)?.1.lit(Light::from(to));
        Some(tiles(changed.into_iter().map(|at| (at, true))).collect())
    }

    /// Takes the washes of a question; none for bytes that are not one.
    pub fn wet(&mut self, question: &[u8]) -> Option<()> {
        let mut r = Reader(question);
        let [id, paper, keep, n] = [r.word()?, r.word()?, r.word()?, r.word()?];
        let grain = *Grain::ALL.get(paper as usize)?;
        let new: Vec<Wash> = (0..n).map(|_| r.wash()).collect::<Option<_>>()?;
        let fresh = || (paper, Washes::new(grain));
        let run = self.wet.entry(id).or_insert_with(fresh);
        if run.0 != paper {
            *run = fresh();
        }
        (keep as usize <= run.1.washes().len()).then(|| run.1.show(keep as usize, &new))
    }

    /// Has the water of a run go on to the time `until`, in ms, or without end until it is dry, but no more than `most` steps. Answers
    /// whether it is there (0), nearly (1) or far behind (2), and whether any of it is wet; then the tiles that changed, but from far behind
    /// none: what is shown stays until the water is where it was.
    pub fn flow(&mut self, id: u32, until: f64, most: u32) -> Option<Vec<u8>> {
        let (_, washes) = self.wet.get_mut(&id)?;
        let until = steps(until);
        let state = match washes.go(until, most) {
            true => 0,
            false if washes.behind(until) <= NEAR => 1,
            false => 2,
        };
        let changed = if state < 2 { washes.changed() } else { Vec::new() };
        let head = [state, u32::from(washes.wet())].into_iter().flat_map(u32::to_le_bytes);
        Some(head.chain(tiles(changed.into_iter())).collect())
    }

    /// A tile's picture ([`crate::surface::Surface::picture`]).
    pub fn tile(&self, id: u32, at: (i32, i32)) -> Option<Vec<u8>> {
        let dry = self.runs.get(&id).map(|(_, run)| run.surface().picture(at));
        dry.or_else(|| self.wet.get(&id).map(|(_, washes)| washes.picture(at)))
    }

    /// Forgets a run.
    pub fn end(&mut self, id: u32) {
        self.runs.remove(&id);
        self.wet.remove(&id);
    }
}

/// Tiles and whether they are there, in bytes.
fn tiles(of: impl Iterator<Item = (At, bool)>) -> impl Iterator<Item = u8> {
    of.flat_map(|((i, j), there)| [i as u32, j as u32, u32::from(there)]).flat_map(u32::to_le_bytes)
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn word(&mut self) -> Option<u32> {
        let (word, rest) = self.0.split_first_chunk::<4>()?;
        self.0 = rest;
        Some(u32::from_le_bytes(*word))
    }

    fn number(&mut self) -> Option<f32> {
        self.word().map(f32::from_bits).filter(|v| v.is_finite())
    }

    fn mark(&mut self) -> Option<Mark> {
        let kind = Kind::of(self.word()?)?;
        let (wide, worth) = (self.number()?, self.number()?);
        let [_, red, green, blue] = self.word()?.to_be_bytes();
        let ways = (0..self.word()?).map(|_| self.way(kind)).collect::<Option<_>>()?;
        let spares = (0..self.word()?).map(|_| self.row::<2>().map(Spare::new)).collect::<Option<_>>()?;
        Some(Mark { stick: stick(kind, wide, worth, [red, green, blue]), ways, spares })
    }

    fn wash(&mut self) -> Option<Wash> {
        let wide = self.number()?;
        let [_, red, green, blue] = self.word()?.to_be_bytes();
        let (low, high) = (self.word()?, self.word()?);
        let began = Some(f64::from_bits(u64::from(high) << 32 | u64::from(low))).filter(|v| v.is_finite())?;
        let ways: Vec<_> = (0..self.word()?).map(|_| self.row::<4>()).collect::<Option<_>>()?;
        let spares: Vec<_> = (0..self.word()?).map(|_| self.row::<2>()).collect::<Option<_>>()?;
        Some(wash(wide, [red, green, blue], began, &ways, &spares))
    }

    /// A count, and then as many times so many numbers.
    fn row<const N: usize>(&mut self) -> Option<Vec<[f32; N]>> {
        let some = |r: &mut Self| {
            let mut all = [0.0; N];
            for v in &mut all {
                *v = r.number()?;
            }
            Some(all)
        };
        (0..self.word()?).map(|_| some(self)).collect()
    }

    fn way(&mut self, kind: Kind) -> Option<Vec<Touch>> {
        if kind == Kind::Spray {
            return self.row::<6>().map(|all| all.into_iter().map(puff).collect());
        }
        self.row::<3>().map(|all| all.into_iter().map(touch).collect())
    }
}
