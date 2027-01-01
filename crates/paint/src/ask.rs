//! What a page asks of the paint, in bytes: to show a run of strokes as it is now, and a tile's picture. All numbers are 4 bytes, little end
//! first.
//!
//! A question is `run, grain, keep, n`, then `n` marks: `kind, width: f32, worth: f32, colour, ways`, then for each way its count and as many touches of
//! `x: f32, y: f32, press: f32`, then the count of its spares and for each its count and as many corners `x: f32, y: f32`. Kinds are as [`Kind::of`] has them, grains places in [`Grain::ALL`], the colour is `0xRRGGBB`, and widths and places
//! are in cells. The first `keep` marks of the run stay, the new ones follow. The answer is `i: i32, j: i32, there` for each tile that changed;
//! one that is not there any more shows nothing.

use crate::grain::Grain;
use crate::run::{Mark, Run};
use crate::spare::Spare;
use crate::stick::{Kind, Stick, Touch};
use crate::surface::CELL_MM;
use std::collections::BTreeMap;

/// A stick as wide as so many cells. Cells come as `f32`, here and from a book, so the two are the same to the bit.
pub fn stick(kind: Kind, wide: f32, worth: f32, colour: [u8; 3]) -> Stick {
    Stick { kind, width: f64::from(wide) * CELL_MM, colour, worth }
}

/// A touch at a place in cells.
pub fn touch([x, y, press]: [f32; 3]) -> Touch {
    Touch { x: f64::from(x) * CELL_MM, y: f64::from(y) * CELL_MM, press: f64::from(press) }
}

/// The runs that a page shows, by its own numbers.
#[derive(Default)]
pub struct Runs {
    runs: BTreeMap<u32, (u32, Run)>,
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
        let there = |at| u32::from(run.1.surface().has(at));
        Some(
            changed.iter().flat_map(|&(i, j)| [i as u32, j as u32, there((i, j))]).flat_map(u32::to_le_bytes).collect(),
        )
    }

    /// A tile's picture ([`crate::surface::Surface::picture`]).
    pub fn tile(&self, id: u32, at: (i32, i32)) -> Option<Vec<u8>> {
        self.runs.get(&id).map(|(_, run)| run.surface().picture(at))
    }

    /// Forgets a run.
    pub fn end(&mut self, id: u32) {
        self.runs.remove(&id);
    }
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
        let ways = (0..self.word()?).map(|_| self.way()).collect::<Option<_>>()?;
        let spares = (0..self.word()?).map(|_| self.spare()).collect::<Option<_>>()?;
        Some(Mark { stick: stick(kind, wide, worth, [red, green, blue]), ways, spares })
    }

    fn spare(&mut self) -> Option<Spare> {
        (0..self.word()?).map(|_| Some([self.number()?, self.number()?])).collect::<Option<_>>().map(Spare::new)
    }

    fn way(&mut self) -> Option<Vec<Touch>> {
        (0..self.word()?).map(|_| Some(touch([self.number()?, self.number()?, self.number()?]))).collect()
    }
}
