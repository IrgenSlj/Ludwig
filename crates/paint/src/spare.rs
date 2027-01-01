//! Where a tape lay on the paper as a stroke was drawn: nothing of it reaches the cells inside.

/// A closed outline in cells.
#[derive(Clone, Debug, PartialEq)]
pub struct Spare {
    ring: Vec<[f32; 2]>,
    /// The corners of the box it lies in.
    low: [f32; 2],
    high: [f32; 2],
}

impl Spare {
    pub fn new(ring: Vec<[f32; 2]>) -> Self {
        let end = |start: f32, of: fn(f32, f32) -> f32| [0, 1].map(|k| ring.iter().map(|p| p[k]).fold(start, of));
        Self { low: end(f32::INFINITY, f32::min), high: end(f32::NEG_INFINITY, f32::max), ring }
    }

    /// Whether its box meets the one from `low` to `high`.
    pub(crate) fn meets(&self, low: [f32; 2], high: [f32; 2]) -> bool {
        (0..2).all(|k| self.low[k] <= high[k] && low[k] <= self.high[k])
    }

    /// Gives `cells`, a row of them from `(x, y)` on, this `value` where their middle lies inside (even-odd).
    pub(crate) fn fill<T: Copy>(&self, x: i32, y: i32, cells: &mut [T], value: T) {
        let level = y as f32 + 0.5;
        if level < self.low[1] || level > self.high[1] {
            return;
        }
        let next = self.ring.iter().cycle().skip(1);
        // Where the row crosses the outline, from the left.
        let mut ends: Vec<f32> = Vec::new();
        for (a, b) in self.ring.iter().zip(next).filter(|(a, b)| (a[1] <= level) != (b[1] <= level)) {
            let end = a[0] + (level - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
            ends.insert(ends.partition_point(|e| *e < end), end);
        }
        let cell = |at: f32| ((at - 0.5).ceil() as i32).saturating_sub(x).clamp(0, cells.len() as i32) as usize;
        let inside: Vec<_> = ends.chunks_exact(2).map(|e| cell(e[0])..cell(e[1])).collect();
        inside.into_iter().for_each(|cells_in| cells[cells_in].fill(value));
    }
}
