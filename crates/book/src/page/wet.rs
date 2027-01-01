//! What sticks and wet brushes drew on a page, as pictures of their paint: worked out from the same strokes as on the screen, in the same runs, so a
//! print shows the same cells.

use super::{Ink, Mark};
use crate::dry::{Dry, Tool};
use crate::model::Rect;
use crate::paint::Rgba;
use crate::{Point2, Vec2};
use ludwig_paint::grain::Grain;
use ludwig_paint::light::Light;
use ludwig_paint::run::{self, Run};
use ludwig_paint::stick::Kind;
use ludwig_paint::surface::SIDE;
use ludwig_paint::wash::{self, Washes};
use std::collections::{BTreeMap, BTreeSet};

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

/// The strokes of sticks, or of wet brushes, that follow each other with one cell and one opacity on one layer: their paint mixes.
struct Paint {
    cell: f64,
    alpha: u32,
    on: u32,
    strokes: Strokes,
    /// How many of the page's marks lie under it.
    over: usize,
}

enum Strokes {
    Dry(Vec<run::Mark>),
    Wet(Vec<wash::Wash>),
}

impl Strokes {
    /// Goes on with these, if they are of one kind; else gives them back.
    fn join(&mut self, more: Strokes) -> Result<(), Strokes> {
        match (self, more) {
            (Strokes::Dry(all), Strokes::Dry(mut more)) => all.append(&mut more),
            (Strokes::Wet(all), Strokes::Wet(mut more)) => all.append(&mut more),
            (_, more) => return Err(more),
        }
        Ok(())
    }

    /// The tiles that have paint, and their pictures.
    fn tiles(&self, grain: Grain, light: Light) -> BTreeMap<run::At, Vec<u8>> {
        match self {
            Strokes::Dry(marks) => {
                let mut run = Run::new(grain);
                run.show(0, marks);
                run.lit(light);
                run.surface().places().map(|at| (at, run.surface().picture(at))).collect()
            }
            Strokes::Wet(all) => {
                let mut washes = Washes::new(grain);
                washes.show(0, all);
                washes.go(u64::MAX, u32::MAX);
                let places = washes.changed();
                places.into_iter().filter(|(_, there)| *there).map(|(at, _)| (at, washes.picture(at))).collect()
            }
        }
    }
}

/// What they drew on a page, until all of it is known: a rubber reaches what lies under ink too.
pub(super) struct Wet {
    grain: Grain,
    light: Light,
    all: Vec<Paint>,
    /// Something else was drawn since the last stroke.
    parted: bool,
}

impl Wet {
    pub fn new(grain: Grain, light: Light) -> Self {
        Self { grain, light, all: Vec::new(), parted: false }
    }

    /// Something else comes between two strokes, seen on a page or not: as on the screen, they do not mix.
    pub fn parts(&mut self) {
        self.parted = true;
    }

    /// The stroke lies over the first `over` marks of the page: it goes on with those before it, or begins anew. A rubber goes over all
    /// that lies on its layer.
    pub fn lay(&mut self, dry: &Dry, colour: Rgba, over: usize) {
        let strokes = match dry.tool {
            Tool::Stick(Kind::Rubber) => {
                for paint in self.all.iter_mut().filter(|p| p.on == dry.on) {
                    if let Strokes::Dry(marks) = &mut paint.strokes {
                        marks.push(dry.in_cells(paint.cell).mark(Kind::Rubber, colour));
                    }
                }
                return;
            }
            Tool::Stick(kind) => Strokes::Dry(vec![dry.mark(kind, colour)]),
            Tool::Wet(began) => Strokes::Wet(vec![dry.wash(began, colour)]),
        };
        let (cell, alpha, on) = (dry.cell, colour.0 & 0xff, dry.on);
        let parted = std::mem::take(&mut self.parted);
        let strokes = match self.all.last_mut() {
            Some(p) if !parted && (p.cell, p.alpha, p.on) == (cell, alpha, on) => match p.strokes.join(strokes) {
                Ok(()) => return,
                Err(strokes) => strokes,
            },
            _ => strokes,
        };
        self.all.push(Paint { cell, alpha, on, strokes, over });
    }

    /// Puts the paint on the page, each at its place among the marks.
    pub fn ends(self, rect: &Rect, page: &mut Vec<Mark>) {
        for paint in self.all.iter().rev() {
            let tiles = paint.strokes.tiles(self.grain, self.light);
            // From the run's own corner, so that what fits in one picture is one, without a seam.
            let corner = tiles.keys().copied().reduce(|a, b| (a.0.min(b.0), a.1.min(b.1))).unwrap_or_default();
            let block = |(i, j): (i32, i32)| ((j - corner.1) / TILES, (i - corner.0) / TILES);
            let blocks: BTreeSet<_> = tiles.keys().map(|at| block(*at)).collect();
            let pictures = blocks.into_iter().map(|of| {
                let tiles: Vec<_> =
                    tiles.iter().filter(|(at, _)| block(**at) == of).map(|(at, t)| (*at, &t[..])).collect();
                Mark { ink: Ink::Picture(paint.picture(&tiles, rect)), colour: Rgba(paint.alpha) }
            });
            page.splice(paint.over..paint.over, pictures);
        }
    }
}

impl Paint {
    fn picture(&self, tiles: &[(run::At, &[u8])], rect: &Rect) -> Picture {
        let bounds = |of: fn(&run::At) -> i32| {
            let all = tiles.iter().map(|(at, _)| of(at));
            (all.clone().min().unwrap_or(0), all.max().unwrap_or(0) + 1)
        };
        let ((left, right), (low, top)) = (bounds(|at| at.0), bounds(|at| at.1));
        let (wide, high) = ((right - left) as usize * SIDE, (top - low) as usize * SIDE);
        let mut cells = vec![0; wide * high * 4];
        for &((i, j), tile) in tiles {
            let (x, below) = ((i - left) as usize * SIDE, (j - low) as usize * SIDE);
            for (k, row) in tile.chunks_exact(SIDE * 4).enumerate() {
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
