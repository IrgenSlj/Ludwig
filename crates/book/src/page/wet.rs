//! What sticks drew on a page, as pictures of their paint: worked out from the same strokes as on the screen, in the same runs, so a
//! print shows the same cells.

use super::{Ink, Mark};
use crate::dry::Dry;
use crate::model::Rect;
use crate::paint::Rgba;
use crate::{Point2, Vec2};
use ludwig_paint::grain::Grain;
use ludwig_paint::run::{self, Run};
use ludwig_paint::surface::SIDE;
use std::collections::BTreeSet;

/// Cells of paint, or of any picture.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    /// Its top left corner on the page, and how large it is there, in mm.
    pub at: Point2,
    pub size: Vec2,
    /// Cells in a row.
    pub wide: usize,
    /// Red, green, blue and how much it covers, a byte each, the top row first. A cell that covers nothing has the colour of the one
    /// before it, so that no reader that smooths it finds a dark edge.
    pub cells: Vec<u8>,
}

/// So many tiles at most in a row or a column of one picture: half a metre of paper at true size.
const TILES: i32 = 64;

/// The strokes of sticks on a page that follow each other with one cell and one opacity, as their paint mixes.
pub(super) struct Wet {
    grain: Grain,
    cell: f64,
    alpha: u32,
    marks: Vec<run::Mark>,
}

impl Wet {
    pub fn new(grain: Grain) -> Self {
        Self { grain, cell: 0.0, alpha: 0, marks: Vec::new() }
    }

    /// The stroke goes on with those before it, or begins anew after they are on the page.
    pub fn lay(&mut self, dry: &Dry, colour: Rgba, rect: &Rect, page: &mut Vec<Mark>) {
        let alpha = colour.0 & 0xff;
        if self.cell != dry.cell || self.alpha != alpha {
            self.ends(rect, page);
            (self.cell, self.alpha) = (dry.cell, alpha);
        }
        self.marks.push(dry.mark(colour));
    }

    /// Something else comes: what was drawn till now goes on the page.
    pub fn ends(&mut self, rect: &Rect, page: &mut Vec<Mark>) {
        if self.marks.is_empty() {
            return;
        }
        let mut run = Run::new(self.grain);
        run.show(0, &std::mem::take(&mut self.marks));
        // From the run's own corner, so that what fits in one picture is one, without a seam.
        let corner = run.surface().places().reduce(|a, b| (a.0.min(b.0), a.1.min(b.1))).unwrap_or_default();
        let block = |(i, j): (i32, i32)| ((j - corner.1) / TILES, (i - corner.0) / TILES);
        let blocks: BTreeSet<_> = run.surface().places().map(block).collect();
        for of in blocks {
            let tiles: Vec<_> = run.surface().places().filter(|&at| block(at) == of).collect();
            let picture = self.picture(&run, &tiles, rect);
            page.push(Mark { ink: Ink::Picture(picture), colour: Rgba(self.alpha) });
        }
    }

    fn picture(&self, run: &Run, tiles: &[run::At], rect: &Rect) -> Picture {
        let bounds = |of: fn(&run::At) -> i32| {
            let all = tiles.iter().map(of);
            (all.clone().min().unwrap_or(0), all.max().unwrap_or(0) + 1)
        };
        let ((left, right), (low, top)) = (bounds(|at| at.0), bounds(|at| at.1));
        let (wide, high) = ((right - left) as usize * SIDE, (top - low) as usize * SIDE);
        let mut cells = vec![0; wide * high * 4];
        for &(i, j) in tiles {
            let (x, below) = ((i - left) as usize * SIDE, (j - low) as usize * SIDE);
            for (k, row) in run.surface().picture((i, j)).chunks_exact(SIDE * 4).enumerate() {
                let to = ((high - 1 - below - k) * wide + x) * 4;
                cells[to..to + row.len()].copy_from_slice(row);
            }
        }
        let mut ink = [0; 3];
        for cell in cells.chunks_exact_mut(4) {
            if cell[3] == 0 { cell[..3].copy_from_slice(&ink) } else { ink.copy_from_slice(&cell[..3]) }
        }
        let side = SIDE as f64 * self.cell;
        let at = Point2::new(f64::from(left) * side - rect.min.x, rect.max.y - f64::from(top) * side);
        Picture { at, size: Vec2::new(wide as f64 * self.cell, high as f64 * self.cell), wide, cells }
    }
}
