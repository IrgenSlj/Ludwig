//! The washes of one sheet, played as they were laid: each at its time, and the water goes on between them ([`crate::water`]).
//!
//! What is shown follows from the washes alone: drawn live, in slices or all at once, it is the same to the bit. So a dab that comes
//! after its time was played, and a wash taken back, go back to the last time that all was dry, and play on from there.

use crate::grain::{Grain, Heights};
use crate::run::At;
use crate::spare::Spare;
use crate::stick::Touch;
use crate::surface::SIDE;
use crate::water::{Brush, LOOKS, PAPER, Water};

/// Water cells along a tile's side.
const ACROSS: i32 = SIDE as i32 / PAPER;
/// How often it is kept as it was when dry, beside the empty sheet: the last ones.
const KEPT: usize = 2;
/// So much paint lets a third of the light through (one part in e).
pub(crate) const DEEP: f32 = 96_000.0;

/// Where the brush is, and how many steps of the water after it came down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dab {
    pub touch: Touch,
    pub after: u32,
}

/// One stroke of a wet brush, in one way or more. It begins `at` this step of the clock, or when the one before it
/// ends. One that is older than the one before it, as a copy is, begins when all is dry, and those after it keep their distance to it.
#[derive(Clone, Debug, PartialEq)]
pub struct Wash {
    pub brush: Brush,
    pub at: u64,
    pub ways: Vec<Vec<Dab>>,
    /// Where tape lay as it was drawn, in the water's cells.
    pub spares: Vec<Spare>,
}

impl Wash {
    fn long(&self) -> u64 {
        self.ways.iter().flatten().map(|d| u64::from(d.after)).max().unwrap_or(0)
    }

    /// Whether `to` is this wash and more.
    fn leads_to(&self, to: &Wash) -> bool {
        let ([was], [way]) = (&self.ways[..], &to.ways[..]) else { return false };
        self.brush == to.brush && self.at == to.at && self.spares == to.spares && way.starts_with(was)
    }
}

/// The next dab: of which wash, which way of it, and where in that.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Next {
    wash: usize,
    way: usize,
    dab: usize,
}

/// The sheet's own time: how far it is ahead of the clock that the washes were drawn by, and which wash began last, and when.
#[derive(Clone, Copy, Debug, Default)]
struct Time {
    ahead: u64,
    last: Option<usize>,
    began: u64,
}

/// A part of the sheet in water cells: its lowest and its highest.
type Part = [[i32; 2]; 2];

/// A sheet's washes and how far they are played.
pub struct Washes {
    paper: Heights,
    water: Water,
    washes: Vec<Wash>,
    time: Time,
    next: Next,
    /// All dry, before the wash of this number: the empty sheet first.
    dry: Vec<(usize, Water, Time)>,
    changed: Option<Part>,
}

impl Washes {
    pub fn new(grain: Grain) -> Self {
        let water = Water::new(grain);
        Self {
            paper: Heights::new(grain),
            dry: vec![(0, water.clone(), Time::default())],
            water,
            washes: Vec::new(),
            time: Time::default(),
            next: Next::default(),
            changed: None,
        }
    }

    pub fn washes(&self) -> &[Wash] {
        &self.washes
    }

    /// Has the first `keep` of its washes, and then `new` ones. Nothing is played yet.
    pub fn show(&mut self, keep: usize, new: &[Wash]) {
        let same = self.washes.iter().skip(keep).zip(new).take_while(|(a, b)| a == b).count();
        let (keep, new) = (keep.min(self.washes.len()) + same, &new[same..]);
        let grows = self.washes.get(keep).zip(new.first()).is_some_and(|(was, to)| was.leads_to(to));
        // One that only grows is played as far as it was known; what has begun of any other is taken back.
        let stays = keep + usize::from(grows);
        let begun = self.time.last.map_or(0, |last| last + 1);
        self.washes.truncate(keep);
        self.washes.extend_from_slice(new);
        self.skip();
        let late = !self.waits() && self.due().is_some_and(|due| due < self.water.steps());
        if begun > stays || late {
            self.back(keep);
        }
    }

    /// Plays on until the step `until` of the clock, or until all is dry, but no more than `most` steps of water. Whether it came there.
    pub fn go(&mut self, until: u64, mut most: u32) -> bool {
        loop {
            let (now, wet, waits) = (self.water.steps(), self.water.wet(), self.waits());
            let end = until.saturating_add(self.time.ahead);
            let comes = if waits { !wet } else { self.due().is_some_and(|due| due <= end && (due <= now || !wet)) };
            if comes {
                self.lay();
                continue;
            }
            if !wet || (now >= end && !waits) {
                return true;
            }
            if most == 0 {
                return false;
            }
            self.touched(self.water.part());
            self.water.go(1);
            most -= 1;
        }
    }

    /// How many steps it is behind the step `until` of the clock; without end while a wash waits until all is dry.
    pub fn behind(&self, until: u64) -> u64 {
        let end = until.saturating_add(self.time.ahead);
        if self.waits() { u64::MAX } else { end.saturating_sub(self.water.steps()) }
    }

    /// Whether there is water that is not dry yet.
    pub fn wet(&self) -> bool {
        self.water.wet()
    }

    /// The tiles whose picture may have changed since it was asked last, and whether there is paint on them.
    pub fn changed(&mut self) -> Vec<(At, bool)> {
        let Some([low, high]) = self.changed.take() else { return Vec::new() };
        // A cell's paint shows a little into the next one.
        let tile = |v: i32, by: i32| (v + by).div_euclid(ACROSS);
        let places = (tile(low[1], -1)..=tile(high[1], 1))
            .flat_map(|j| (tile(low[0], -1)..=tile(high[0], 1)).map(move |i| (i, j)));
        places.map(|at| (at, self.has(at))).collect()
    }

    /// Whether any paint shows on a tile.
    pub fn has(&self, at: At) -> bool {
        (-1..=ACROSS).any(|y| (-1..=ACROSS).any(|x| self.water.paint(at.0 * ACROSS + x, at.1 * ACROSS + y) != [0; 3]))
    }

    /// Whether the next wash has to wait until all is dry.
    fn waits(&self) -> bool {
        let next = self.next.wash;
        let older = || Some(self.washes.get(next)?.at < self.washes.get(next.checked_sub(1)?)?.at);
        self.time.last != Some(next) && older().unwrap_or(false)
    }

    /// When the next dab comes, by the sheet's own time.
    fn due(&self) -> Option<u64> {
        let Next { wash: next, way, dab } = self.next;
        let wash = self.washes.get(next)?;
        let after = u64::from(wash.ways.get(way)?.get(dab)?.after);
        Some(match self.time.last {
            Some(last) if last == next => self.time.began + after,
            last => {
                let end = last.and_then(|last| self.washes.get(last)).map_or(0, |last| self.time.began + last.long());
                (wash.at + self.time.ahead).max(end)
            }
        })
    }

    fn lay(&mut self) {
        let Next { wash: at, way, dab } = self.next;
        let (waits, due) = (self.waits(), self.due());
        let (Some(mut due), Some(wash)) = (due, self.washes.get(at)) else { return };
        let dry = !self.water.wet();
        if self.time.last != Some(at) {
            if dry && self.dry.last().is_none_or(|(before, ..)| *before < at) {
                self.dry.push((at, self.water.clone(), self.time));
                if self.dry.len() > KEPT + 1 {
                    self.dry.remove(1);
                }
            }
            if waits {
                // Whole looks of the water, so that it goes as it did where this is a copy of.
                self.time.ahead = self.water.steps().saturating_sub(wash.at).next_multiple_of(LOOKS);
                due = wash.at + self.time.ahead;
            }
            (self.time.last, self.time.began) = (Some(at), due);
        }
        if dry {
            self.water.wait(due);
        }
        let way = &wash.ways[way];
        let (from, to) = (&way[dab.saturating_sub(1)].touch, &way[dab].touch);
        self.water.lay(at as u32 + 1, &wash.brush, &wash.spares, from, to);
        self.next.dab += 1;
        self.skip();
        self.touched(self.water.part());
    }

    /// On to a dab that there is, or to where the last wash goes on when it grows.
    fn skip(&mut self) {
        while let Some(wash) = self.washes.get(self.next.wash) {
            let last = self.next.wash + 1 == self.washes.len();
            if wash.ways.get(self.next.way).is_some_and(|way| self.next.dab < way.len()) {
                return;
            }
            if self.next.way + 1 < wash.ways.len() {
                self.next = Next { way: self.next.way + 1, dab: 0, ..self.next };
            } else if last {
                return;
            } else {
                self.next = Next { wash: self.next.wash + 1, way: 0, dab: 0 };
            }
        }
    }

    /// Back to the last time that all was dry before the wash `keep` came.
    fn back(&mut self, keep: usize) {
        self.touched(self.water.whole());
        self.dry.retain(|(before, ..)| *before <= keep);
        if let Some((before, water, time)) = self.dry.last() {
            (self.water, self.time) = (water.clone(), *time);
            self.next = Next { wash: *before, way: 0, dab: 0 };
        }
        self.skip();
    }

    fn touched(&mut self, part: Option<Part>) {
        let Some([low, high]) = part else { return };
        let [was_low, was_high] = self.changed.unwrap_or([low, high]);
        let of = |a: [i32; 2], b: [i32; 2], f: fn(i32, i32) -> i32| [f(a[0], b[0]), f(a[1], b[1])];
        self.changed = Some([of(low, was_low, i32::min), of(high, was_high, i32::max)]);
    }

    /// A tile as red, green, blue and how much it covers, a byte each, the lowest row first. On white it is the paper's light after
    /// the paint took its share. The paint is that of the water's cells, smoothly from one to the next; its edge and its grain are the
    /// paper's own, four times as fine.
    pub fn picture(&self, at: At) -> Vec<u8> {
        let wide = ACROSS + 2;
        let cell = |i: i32| self.water.paint(at.0 * ACROSS + i % wide - 1, at.1 * ACROSS + i / wide - 1);
        let paint: Vec<[f32; 4]> = (0..wide * wide)
            .map(cell)
            .map(|p| [p[0] as f32, p[1] as f32, p[2] as f32, if p == [0; 3] { 0.0 } else { 1.0 }])
            .collect();
        let side = SIDE as i32;
        let mut out = Vec::with_capacity(SIDE * SIDE * 4);
        for (x, y) in (0..side).flat_map(|y| (0..side).map(move |x| (x, y))) {
            // Between the middles of four cells.
            let place = |v: i32| {
                let v = 2 * v + 1 + PAPER;
                (v / (2 * PAPER), (v % (2 * PAPER)) as f32 / (2 * PAPER) as f32)
            };
            let ((i, s), (j, t)) = (place(x), place(y));
            let four = [(0, (1.0 - s) * (1.0 - t)), (1, s * (1.0 - t)), (wide, (1.0 - s) * t), (wide + 1, s * t)];
            let sum =
                |k: usize| four.iter().map(|(by, share)| paint[(j * wide + i + by) as usize][k] * share).sum::<f32>();
            let there = sum(3);
            if there == 0.0 {
                out.extend([0; 4]);
                continue;
            }
            let height = f32::from(self.paper.at(at.0 * side + x, at.1 * side + y)) / 255.0;
            let edge = ((there - 0.5 + (height - 0.5) * RAGGED) * SHARP + 0.5).clamp(0.0, 1.0);
            let share = edge / there.max(0.3) * (1.0 + GRAIN - 2.0 * GRAIN * height) / DEEP;
            out.extend(glass([0, 1, 2].map(|k| through(sum(k) * share))));
        }
        out
    }
}

/// How far the paper's height moves a wash's edge, and how sharp that is.
const RAGGED: f32 = 0.3;
const SHARP: f32 = 4.0;
/// How much more paint shows in a hollow, and less on a peak.
const GRAIN: f32 = 0.3;

/// The share of light that so much paint lets through: e to the power of minus it. Of sums and products only, so it is the same everywhere.
pub(crate) fn through(paint: f32) -> f32 {
    let part = paint / 8.0;
    let part = 1.0 + part * (1.0 + part * (0.5 + part / 6.0));
    let two = part * part;
    let four = two * two;
    1.0 / (four * four)
}

/// How much paint lets through such a share of the light: the other way round from [`through`], and like it of sums and products only.
fn takes(mut light: f32) -> f32 {
    light = light.clamp(0.02, 1.0);
    let mut paint = 0.0;
    while light < 0.7 {
        light *= 2.0;
        paint += std::f32::consts::LN_2;
    }
    let v = (1.0 - light) / (1.0 + light);
    let square = v * v;
    paint + 2.0 * v * (1.0 + square * (1.0 / 3.0 + square * (0.2 + square / 7.0)))
}

/// The paint of a brush that leaves this colour on white paper.
pub fn paint(colour: [u8; 3]) -> [i32; 3] {
    colour.map(|v| (takes(f32::from(v) / 255.0) * DEEP) as i32)
}

/// What lets through such shares of red, green and blue, as a colour and how much of it there is: as little as can be.
fn glass(light: [f32; 3]) -> [u8; 4] {
    let cover = 1.0 - light[0].min(light[1]).min(light[2]);
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    let [red, green, blue] = light.map(|v| byte((v - (1.0 - cover)) / cover.max(1e-6)));
    [red, green, blue, byte(cover)]
}
