//! Which boxes hold a point, without asking each one.
//!
//! Every box lies in cells of a grid as coarse as the box is large, so it is in four of them at most, and a point is looked up
//! once in each grid. Asking for every box of a drawing takes steps that grow with the drawing, not with its square.

use ludwig_math::interval::Box2;
use ludwig_math::tol::Tol;
use ludwig_math::vec::Point2;
use std::collections::{BTreeSet, HashMap};

/// A cell: the grid's cells are `2^.0` mm wide.
type Cell = (i32, i64, i64);

pub(super) struct Around {
    boxes: Vec<(usize, Box2)>,
    grids: BTreeSet<i32>,
    cells: HashMap<Cell, Vec<usize>>,
    tol: Tol,
}

impl Around {
    /// Boxes with a number each; `tol` is how far beside one a point is still in it.
    pub(super) fn new(boxes: impl Iterator<Item = (usize, Box2)>, tol: Tol) -> Around {
        let mut around = Around { boxes: boxes.collect(), grids: BTreeSet::new(), cells: HashMap::new(), tol };
        for (i, (_, b)) in around.boxes.iter().enumerate() {
            let t = 2.0 * tol.mm();
            let (min, max) = ([b.min.x - t, b.min.y - t], [b.max.x + t, b.max.y + t]);
            let grid = grid_of((max[0] - min[0]).max(max[1] - min[1]));
            let (_, x0, y0) = cell(grid, min);
            let (_, x1, y1) = cell(grid, max);
            around.grids.insert(grid);
            for place in (x0..=x1).flat_map(|x| (y0..=y1).map(move |y| (grid, x, y))) {
                around.cells.entry(place).or_default().push(i);
            }
        }
        around
    }

    /// The numbers of the boxes that hold `p`.
    pub(super) fn holding(&self, p: Point2) -> impl Iterator<Item = usize> {
        self.asked(p).filter(move |(_, b)| b.contains(p, self.tol)).map(|&(number, _)| number)
    }

    /// The boxes of the cells that `p` lies in: those a point is compared with.
    fn asked(&self, p: Point2) -> impl Iterator<Item = &(usize, Box2)> {
        let lists = self.grids.iter().filter_map(move |&grid| self.cells.get(&cell(grid, [p.x, p.y])));
        lists.flatten().map(|&i| &self.boxes[i])
    }
}

/// The finest grid whose cells are wider than `size`, by the exponent of its number.
fn grid_of(size: f64) -> i32 {
    (size.to_bits() >> 52) as i32 - 1022
}

fn cell(grid: i32, [x, y]: [f64; 2]) -> Cell {
    let wide = f64::from_bits(((grid + 1023) as u64) << 52);
    (grid, (x / wide).floor() as i64, (y / wide).floor() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A frame round `n` by `n` rooms of 3 m, in each of them a table with a cup on it.
    fn plan(n: usize) -> Vec<Box2> {
        let square = |x: f64, y: f64, side: f64| Box2 { min: Point2::new(x, y), max: Point2::new(x + side, y + side) };
        let rooms = (0..n * n).flat_map(|k| {
            let (x, y) = ((k % n) as f64 * 3000.0 - 40_000.0, (k / n) as f64 * 3000.0 - 700.0);
            [square(x, y, 2800.0), square(x + 900.0, y + 300.0, 800.0), square(x + 1000.0, y + 400.0, 80.0)]
        });
        rooms.chain([square(-41_000.0, -1700.0, 3000.0 * n as f64 + 2000.0)]).collect()
    }

    fn corner_of_each(boxes: &[Box2], tol: Tol) -> usize {
        let around = Around::new(boxes.iter().copied().enumerate(), tol);
        let mut asked = 0;
        for b in boxes {
            // On a box's own corner, and as far beside it as the tolerance still takes.
            for p in [b.min, Point2::new(b.max.x + tol.mm(), b.max.y)] {
                let mut found: Vec<usize> = around.holding(p).collect();
                ludwig_math::sorted::sort_by(&mut found, Ord::cmp);
                let all: Vec<usize> = (0..boxes.len()).filter(|&k| boxes[k].contains(p, tol)).collect();
                assert_eq!(found, all, "{p:?}");
                asked += around.asked(p).count();
            }
        }
        asked
    }

    #[test]
    fn a_drawing_four_times_as_large_asks_four_times_as_often() {
        let tol = Tol::new(0.01).unwrap();
        let (small, large) = (corner_of_each(&plan(8), tol), corner_of_each(&plan(16), tol));
        assert!(large < 5 * small, "{small} boxes compared, then {large}");
        assert!(small < 2 * 193 * 12, "{small} for 193 boxes");
    }
}
