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

/// Strokes of sticks that follow each other with one cell and one opacity on one layer: their paint mixes.
struct Wash {
    cell: f64,
    alpha: u32,
    on: u32,
    marks: Vec<run::Mark>,
    /// How many of the page's marks lie under it.
    over: usize,
}

/// What the sticks drew on a page, until all of it is known: a rubber reaches what lies under ink too.
pub(super) struct Wet {
    grain: Grain,
    all: Vec<Wash>,
    /// Something else was drawn since the last stroke.
    parted: bool,
}

impl Wet {
    pub fn new(grain: Grain) -> Self {
        Self { grain, all: Vec::new(), parted: false }
    }

    /// Something else comes between two strokes, seen on a page or not: as on the screen, they do not mix.
    pub fn parts(&mut self) {
        self.parted = true;
    }

    /// The stroke lies over the first `over` marks of the page: it goes on with those before it, or begins anew. A rubber goes over all
    /// that lies on its layer.
    pub fn lay(&mut self, dry: &Dry, colour: Rgba, over: usize) {
        if dry.rubs() {
            for wash in self.all.iter_mut().filter(|w| w.on == dry.on) {
                wash.marks.push(dry.in_cells(wash.cell).mark(colour));
            }
            return;
        }
        let (cell, alpha, on) = (dry.cell, colour.0 & 0xff, dry.on);
        let mark = dry.mark(colour);
        let parted = std::mem::take(&mut self.parted);
        match self.all.last_mut() {
            Some(w) if !parted && (w.cell, w.alpha, w.on) == (cell, alpha, on) => w.marks.push(mark),
            _ => self.all.push(Wash { cell, alpha, on, marks: vec![mark], over }),
        }
    }

    /// Puts the paint on the page, each at its place among the marks.
    pub fn ends(self, rect: &Rect, page: &mut Vec<Mark>) {
        for wash in self.all.iter().rev() {
            let mut run = Run::new(self.grain);
            run.show(0, &wash.marks);
            // From the run's own corner, so that what fits in one picture is one, without a seam.
            let corner = run.surface().places().reduce(|a, b| (a.0.min(b.0), a.1.min(b.1))).unwrap_or_default();
            let block = |(i, j): (i32, i32)| ((j - corner.1) / TILES, (i - corner.0) / TILES);
            let blocks: BTreeSet<_> = run.surface().places().map(block).collect();
            let pictures = blocks.into_iter().map(|of| {
                let tiles: Vec<_> = run.surface().places().filter(|&at| block(at) == of).collect();
                Mark { ink: Ink::Picture(wash.picture(&run, &tiles, rect)), colour: Rgba(wash.alpha) }
            });
            page.splice(wash.over..wash.over, pictures);
        }
    }
}

impl Wash {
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
