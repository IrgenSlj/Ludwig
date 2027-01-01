//! Dry contact: chalk, pastel and charcoal.
//!
//! Stick and paper are both uneven. The stick sinks until what it presses away carries the hand's force: the heights over its level,
//! added up, are the force. It leaves pigment where they touch, the more the harder and the longer, and the less the fuller the
//! cell is. So a light hand marks only the peaks of the paper, a second pass and a firm hand fill the hollows, and nothing
//! has to say so. A rubber takes pigment away again. Model: contact of two height fields after the published work on wax crayons; the rule is our own.

use crate::cloud::Can;
use crate::spare::Spare;
use crate::surface::{CELL_MM, FINE, SIDE, Surface, Tooth, over, top};
use crate::tuft::Tuft;
use std::ops::Range;
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Hard and dusty: it stays on the peaks.
    Chalk,
    /// Soft and thick: it fills the paper and covers what is there.
    Pastel,
    /// Soft and thin: it goes on in one breath and never gets thick.
    Charcoal,
    /// It leaves nothing and takes away what others left, but for a trace.
    Rubber,
    /// A can of spray paint, which touches nothing ([`crate::cloud`]).
    Spray,
    /// Oil, which stays wet: what is laid over it mixes with it ([`crate::tuft`]).
    Oil,
    /// Acrylic, which is dry when the next stroke comes, and covers.
    Acrylic,
    /// Oil from the blade of a palette knife, which also scrapes ([`crate::knife`]).
    Knife,
    /// Ink from soft hair, which spreads under the hand ([`crate::hair`]).
    Hair,
    /// Ink from a flat row of stiff bristles.
    Bristle,
}

/// What a kind does, in the surface's own steps.
struct Nature {
    /// How deep a full press sinks, the mean over the stick's end.
    soft: f32,
    /// What it leaves for each step of depth and cell of way.
    leaves: f32,
    /// All that a cell takes.
    full: f32,
    /// How much of the old colour is taken up: 1 mixes evenly, 0 covers.
    mixes: f32,
    /// How uneven the stick's own end is: its streaks.
    grit: i32,
    /// How far under its end loose powder is rubbed into a hollow, in quarters of a step.
    rubs: i32,
    /// Crumbs, in 256 of the cells it passes closely over.
    dust: u32,
}

impl Kind {
    /// The sticks that leave paint.
    pub const ALL: [Kind; 3] = [Kind::Chalk, Kind::Pastel, Kind::Charcoal];

    /// The kind with this number, which is its `as u32`.
    pub fn of(number: u32) -> Option<Kind> {
        use Kind::{Acrylic, Bristle, Chalk, Charcoal, Hair, Knife, Oil, Pastel, Rubber, Spray};
        [Chalk, Pastel, Charcoal, Rubber, Spray, Oil, Acrylic, Knife, Hair, Bristle].get(number as usize).copied()
    }

    /// Whether it has an end of its own that grinds on the paper.
    fn grinds(self) -> bool {
        Kind::ALL.contains(&self)
    }

    const fn nature(self) -> Nature {
        match self {
            Kind::Chalk => {
                Nature { soft: 105.0, leaves: 0.8, full: 22_000.0, mixes: 0.6, grit: 150, rubs: 40, dust: 4 }
            }
            Kind::Pastel => {
                Nature { soft: 300.0, leaves: 1.4, full: 48_000.0, mixes: 0.25, grit: 90, rubs: 130, dust: 1 }
            }
            Kind::Charcoal => {
                Nature { soft: 210.0, leaves: 1.5, full: 22_000.0, mixes: 0.9, grit: 190, rubs: 90, dust: 3 }
            }
            _ => Nature { soft: 0.0, leaves: 0.0, full: 1.0, mixes: 1.0, grit: 0, rubs: 0, dust: 0 },
        }
    }
}

/// Where the stick is on the sheet, in mm, and how hard it is pressed, 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Touch {
    pub x: f64,
    pub y: f64,
    pub press: f64,
    /// When, in ms after the first, and how far it leans along x and y, as the tangent of its angle: both of a can alone.
    pub t: f64,
    pub lean: [f64; 2],
}

/// A stick: its kind, how wide its end is, in mm, and its colour, red, green and blue. `worth` is how many cells of a stroke at true size one of
/// its cells stands for: a stroke drawn from nearer or farther has fewer cells across or more, and is as strong.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stick {
    pub kind: Kind,
    pub width: f64,
    pub colour: [u8; 3],
    pub worth: f32,
}

/// The widest end a stick has, mm.
pub const WIDEST: f64 = 40.0;
/// A rubber also goes over strokes that were drawn from much nearer, which are finer.
const WIDEST_RUBBER: f64 = 5_000.0;
const WIDEST_CLOUD: f64 = 120.0;
/// Over this no height goes: the paper's 256 steps and the thickest pigment, in quarters.
const HIGHEST: usize = 256 * FINE as usize + 256;

#[inline(always)]
pub(crate) fn noise(x: i32, y: i32) -> u32 {
    let mut v = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
    v = (v ^ (v >> 15)).wrapping_mul(0x2C1B_3C6D);
    v = (v ^ (v >> 12)).wrapping_mul(0x297A_2D39);
    v ^ (v >> 15)
}

/// A stick on the paper, between two of its touches.
#[derive(Clone, Debug)]
pub struct Line {
    pub(crate) stick: Stick,
    /// Nothing reaches the paper inside these.
    pub(crate) spares: Rc<[Spare]>,
    grit: Rc<[i32]>,
    /// In cells: how far the end reaches, and how far apart it is set down.
    pub(crate) radius: f32,
    pub(crate) gap: f32,
    last: [f32; 3],
    /// The way still to go until it is set down again.
    left: f32,
    /// Of the powder it gave last, the share that the full peaks did not take: it goes on into the hollows.
    spare: f32,
    pub(crate) can: Can,
    pub(crate) tuft: Tuft,
}

fn in_cells(t: &Touch) -> [f32; 3] {
    [(t.x / CELL_MM) as f32, (t.y / CELL_MM) as f32, t.press.clamp(0.0, 1.0) as f32]
}

impl Line {
    /// Those of the spares that the end may reach where it stands.
    pub(crate) fn near(&self, end: &End) -> Vec<&Spare> {
        let [low, high] = [0, 1].map(|k| [end.xs, end.ys].map(|v| (v[k] + k as i32) as f32));
        self.spares.iter().filter(|s| s.meets(low, high)).collect()
    }

    /// Takes these spares in place of its own, if all that it did along `way` is the same with them: its own are among them, and the others
    /// lie clear of it.
    pub(crate) fn keeps_off(&mut self, spares: &[Spare], way: &[Touch]) -> bool {
        if *self.spares == *spares {
            return true;
        }
        // Its runs go anywhere.
        if self.stick.kind == Kind::Spray {
            return false;
        }
        let far = reach(self.radius) as f32 + 1.0;
        let end = |start: f32, of: fn(f32, f32) -> f32| {
            way.iter().map(in_cells).fold([start; 2], |e, [x, y, _]| [of(e[0], x), of(e[1], y)])
        };
        let (low, high) = (end(f32::INFINITY, f32::min), end(f32::NEG_INFINITY, f32::max));
        let clear = |s: &Spare| !s.meets(low.map(|v| v - far), high.map(|v| v + far));
        let same = self.spares.iter().all(|s| spares.contains(s))
            && spares.iter().all(|s| self.spares.contains(s) || clear(s));
        if same {
            self.spares = spares.into();
        }
        same
    }
}

impl Surface {
    /// A stick drawn over the paper along `way`; a way of one touch is a dab.
    pub fn draw(&mut self, stick: &Stick, way: &[Touch], tooth: Tooth) {
        let Some((first, rest)) = way.split_first() else { return };
        let mut line = self.set(stick, &Rc::default(), first, tooth);
        rest.iter().for_each(|t| self.go(&mut line, t, tooth));
    }

    /// The stick is set on the paper, of which it cannot reach what lies under `spares`.
    pub fn set(&mut self, stick: &Stick, spares: &Rc<[Spare]>, at: &Touch, tooth: Tooth) -> Line {
        let can = stick.kind == Kind::Spray;
        let widest = match stick.kind {
            Kind::Rubber => WIDEST_RUBBER,
            Kind::Spray => WIDEST_CLOUD,
            _ => WIDEST,
        };
        let tuft = matches!(stick.kind, Kind::Hair | Kind::Bristle);
        let radius = (stick.width.clamp(CELL_MM, widest) / CELL_MM / 2.0) as f32;
        // Close enough together that the end's own edge does not show, and no closer than a cell.
        let gap = (radius / if stick.kind == Kind::Knife { 12.0 } else { 6.0 }).max(1.0);
        let radius = if tuft { radius * crate::hair::widest(stick.kind) } else { radius };
        let last = in_cells(at);
        let grit = if stick.kind.grinds() { grit(stick.kind, reach(radius)) } else { Rc::default() };
        let mut line = Line {
            stick: *stick,
            spares: Rc::clone(spares),
            grit,
            radius,
            gap,
            last,
            left: gap,
            spare: 0.0,
            can: Can::default(),
            tuft: Tuft::default(),
        };
        if can {
            self.opens(&mut line, at, tooth);
        } else {
            self.settle(&mut line, last, tooth);
        }
        line
    }

    /// The stick goes on, straight, to its next touch.
    pub fn go(&mut self, line: &mut Line, to: &Touch, tooth: Tooth) {
        if line.stick.kind == Kind::Spray {
            return self.blows(line, to, tooth);
        }
        let (a, b) = (line.last, in_cells(to));
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let long = (dx * dx + dy * dy).sqrt();
        if long > 0.0 {
            line.tuft.goes = [dx / long, dy / long];
        }
        let mut along = line.left;
        while along <= long {
            let t = along / long;
            let here = [a[0] + dx * t, a[1] + dy * t, a[2] + (b[2] - a[2]) * t];
            self.settle(line, here, tooth);
            along += line.gap;
        }
        (line.left, line.last) = (along - long, b);
    }

    /// One place of the stick, for the way it goes until the next. Row by row and without a branch in a row, so that the compiler makes
    /// vector instructions of it: a branch that hangs on the paper's grain is guessed wrong at every other cell.
    #[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
    fn settle(&mut self, line: &mut Line, [cx, cy, press]: [f32; 3], tooth: Tooth) {
        if press <= 0.0 {
            return;
        }
        if line.stick.kind == Kind::Rubber {
            return self.rub(line, [cx, cy, press], tooth);
        }
        match line.stick.kind {
            Kind::Oil | Kind::Acrylic => return self.brushes(line, [cx, cy, press], tooth),
            Kind::Knife => return self.scrapes(line, [cx, cy, press], tooth),
            Kind::Hair | Kind::Bristle => return self.inks(line, [cx, cy, press], tooth),
            _ => {}
        }
        let end = End::at(line, cx, cy);
        let near = line.near(&end);
        let mut high = vec![BESIDE; (end.wide * end.wide) as usize];
        for at in over(end.xs, end.ys) {
            let tile = self.tile(at, tooth);
            for row in end.rows(at) {
                end.stands(&row, &tile.paper[row.cells.clone()], &tile.much[row.cells.clone()], &mut high);
                near.iter().for_each(|s| s.fill(row.x, row.y, &mut high[row.under.clone()], BESIDE));
            }
        }
        let (stick, way) = (line.stick, line.gap * line.stick.worth);
        let n = stick.kind.nature();
        let level = sunk(&high, press * n.soft);
        let rubs = n.rubs + (line.spare * HOLLOWS) as i32;
        let new = stick.colour.map(|c| i32::from(c) * i32::from(c));
        let (mut given, mut refused) = (0.0f32, 0.0f32);
        for at in over(end.xs, end.ys) {
            let tile = self.tile(at, tooth);
            for Row { y, x, cells, under } in end.rows(at) {
                let (mut deep, mut share, mut lost) = ([0.0f32; SIDE], [0.0f32; SIDE], [0.0f32; SIDE]);
                let high = &high[under];
                let long = high.len();
                let (deep, share, lost) = (&mut deep[..long], &mut share[..long], &mut lost[..long]);
                for (k, (deep, high)) in deep.iter_mut().zip(high).enumerate() {
                    let down = high - level;
                    let falls = (down > -CRUMBS) & (noise(x + k as i32, y) & 0xff < n.dust);
                    let under = if falls { 12.0 } else { 0.0 };
                    let under = if down > -rubs { (down.max(-rubs) + rubs) as f32 * RUBBED } else { under };
                    *deep = if down > 0 { down as f32 } else { under };
                }
                let much = tile.much[cells.clone()].iter_mut();
                for (((share, lost), deep), much) in share.iter_mut().zip(&mut *lost).zip(&*deep).zip(much) {
                    let was = f32::from(*much);
                    let free = 1.0 - was / n.full;
                    *lost = deep * (1.0 - free);
                    let gains = (n.leaves * deep * way * free.max(COVERING)).min(n.full);
                    *share = if *deep > 0.0 { gains / (gains + was * n.mixes) } else { 0.0 };
                    *much = (was + gains).min(n.full.max(was)) as u16;
                }
                for (plane, new) in tile.hue.iter_mut().zip(new) {
                    for (old, share) in plane[cells.clone()].iter_mut().zip(&*share) {
                        let was = i32::from(*old);
                        *old = (was + ((new - was) as f32 * share) as i32) as u16;
                    }
                }
                for (deep, lost) in deep.iter().zip(&*lost) {
                    given += deep;
                    refused += lost;
                }
            }
        }
        line.spare = refused / given.max(1.0);
    }

    /// A rubber where it stands, for the way it goes until the next place. How far down it comes hangs on the hand alone, and nothing lies
    /// where there is no tile: so one as wide as the sheet costs no more than what lies there. It takes a share of what lies over the trace,
    /// of which the hollows keep more.
    #[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
    fn rub(&mut self, line: &Line, [cx, cy, press]: [f32; 3], tooth: Tooth) {
        let end = End::at(line, cx, cy);
        let near = line.near(&end);
        let (level, way) = (RESTS - press * YIELDS, line.gap * line.stick.worth);
        let [xs, ys] = [end.xs, end.ys].map(|v| v.map(|v| v.div_euclid(SIDE as i32)));
        let reached = |&(i, j): &(i32, i32)| (xs[0]..=xs[1]).contains(&i) && (ys[0]..=ys[1]).contains(&j);
        let there: Vec<_> = self.places().filter(reached).collect();
        for at in there {
            let tile = self.tile(at, tooth);
            for Row { y, x, cells, .. } in end.rows(at) {
                let up = y as f32 + 0.5 - cy;
                let mut free = [1.0f32; SIDE];
                near.iter().for_each(|s| s.fill(x, y, &mut free[..cells.len()], 0.0));
                let mut thick = tile.thick.as_mut().map(|t| &mut t[cells.clone()]);
                let there = tile.much[cells.clone()].iter_mut().zip(&tile.paper[cells]).zip(free);
                for (k, ((much, paper), free)) in there.enumerate() {
                    let over = (x + k as i32) as f32 + 0.5 - cx;
                    let r = (over * over + up * up) * end.round;
                    let down = (top(*paper, *much) as f32 - r * r * RIM - level).max(0.0);
                    let down = if r < 1.0 { down } else { 0.0 };
                    let more = (f32::from(*much) - f32::from(255 - *paper) * TRACE).max(0.0);
                    let was = f32::from(*much);
                    *much -= (more * free * (down * way * TAKES).min(1.0)) as u16;
                    // Thick paint goes as its pigment does.
                    if let Some(thick) = thick.as_mut().map(|t| &mut t[k]).filter(|t| **t > 0) {
                        *thick = (f32::from(*thick) * f32::from(*much) / was) as u16;
                    }
                }
            }
        }
    }
}

/// How low the end comes, where the paper stands so `high` under it: down until the heights over its level, added up, are the force, which
/// is so much `each` cell.
fn sunk(high: &[i32], each: f32) -> i32 {
    // Every place counts, those beside the end in a slot that is not read: so there is no branch.
    let mut heights = [0u16; HIGHEST + 1];
    for &h in high {
        let slot = if h == BESIDE { 0 } else { h.clamp(0, HIGHEST as i32 - 1) + 1 };
        heights[slot as usize] += 1;
    }
    let all = high.len() - usize::from(heights[0]);
    let force = (each * all as f32) as u32;
    let (mut level, mut load, mut above) = (HIGHEST, 0u32, 0u32);
    while level > 0 && load < force {
        above += u32::from(heights[level]);
        level -= 1;
        load += above;
    }
    level as i32
}

/// Where the paper does not lie under the end: lower than any height.
const BESIDE: i32 = -(1 << 20);

/// How far an end reaches from the cell its middle is in, a cell to spare.
fn reach(radius: f32) -> i32 {
    radius.ceil() as i32 + 1
}

/// How uneven a stick's end is at each cell of a square round its middle: the same all along a stroke.
fn grit(kind: Kind, far: i32) -> Rc<[i32]> {
    let much = kind.nature().grit;
    let cell = |x: i32, y: i32| ((noise(x >> 1, y >> 1) & 0xff) as i32 * much) >> 8;
    (-far..=far).flat_map(|y| (-far..=far).map(move |x| cell(x, y))).collect()
}

/// The stick's end where it stands on the paper, in cells.
pub(crate) struct End {
    grit: Rc<[i32]>,
    middle: [f32; 2],
    radius: f32,
    /// One over the radius, squared.
    round: f32,
    /// The square round it, its edges included, and how many cells lie along one.
    pub(crate) xs: [i32; 2],
    pub(crate) ys: [i32; 2],
    pub(crate) wide: i32,
}

/// A row of one tile's cells under the end.
pub(crate) struct Row {
    pub(crate) y: i32,
    /// The first cell's.
    pub(crate) x: i32,
    /// Their places in the tile.
    pub(crate) cells: Range<usize>,
    /// Their places in the square round the end.
    pub(crate) under: Range<usize>,
}

impl End {
    pub(crate) fn at(line: &Line, cx: f32, cy: f32) -> End {
        End { grit: Rc::clone(&line.grit), ..End::round(line.radius, cx, cy) }
    }

    /// One without a grit of its own.
    pub(crate) fn round(radius: f32, cx: f32, cy: f32) -> End {
        let (mx, my) = (cx.floor() as i32, cy.floor() as i32);
        let far = reach(radius);
        let (xs, ys) = ([mx - far, mx + far], [my - far, my + far]);
        let round = 1.0 / (radius * radius);
        End { grit: Rc::default(), middle: [cx, cy], radius, round, xs, ys, wide: 2 * far + 1 }
    }

    /// Writes how high the paper stands over the end at the cells of a row: what lies on the paper fills its hollows, and the end stands back
    /// where it is worn round, at its rim, and where it is uneven.
    #[inline]
    fn stands(&self, Row { y, x, under, .. }: &Row, paper: &[u8], much: &[u16], high: &mut [i32]) {
        let up = *y as f32 + 0.5 - self.middle[1];
        let (high, grit) = (&mut high[under.clone()], &self.grit[under.clone()]);
        for (k, (((high, grit), paper), much)) in high.iter_mut().zip(grit).zip(paper).zip(much).enumerate() {
            let over = (x + k as i32) as f32 + 0.5 - self.middle[0];
            let r = (over * over + up * up) * self.round;
            let back = (r * r * RIM) as i32 + grit;
            *high = if r < 1.0 { top(*paper, *much) - back } else { BESIDE };
        }
    }

    /// The rows of a tile under it.
    pub(crate) fn rows(&self, (i, j): (i32, i32)) -> impl Iterator<Item = Row> + '_ {
        let side = SIDE as i32;
        let (left, low) = (i * side, j * side);
        (self.ys[0].max(low)..=self.ys[1].min(low + side - 1)).map(move |y| {
            // As wide as the round end is at this height, a cell to spare.
            let up = y as f32 + 0.5 - self.middle[1];
            let half = (self.radius * self.radius - up * up).max(0.0).sqrt() + 1.0;
            let x = ((self.middle[0] - half).floor() as i32).max(self.xs[0]).max(left);
            let to = ((self.middle[0] + half).ceil() as i32).min(self.xs[1]).min(left + side - 1);
            let from = |first: i32| first as usize..(first + (to + 1 - x).max(0)) as usize;
            let (cells, under) = ((y - low) * side + x - left, (y - self.ys[0]) * self.wide + x - self.xs[0]);
            // A row that the round end does not come to has none.
            let none = to < x;
            Row { y, x, cells: if none { 0..0 } else { from(cells) }, under: if none { 0..0 } else { from(under) } }
        })
    }
}

/// How far the rim of a worn end stands back, in quarters of a step.
const RIM: f32 = 260.0;
/// What is rubbed in, of what the same depth of touch would leave.
const RUBBED: f32 = 0.05;
/// How far down powder gets when the peaks take none, in quarters of a step.
const HOLLOWS: f32 = 700.0;
/// How far under the end a crumb falls, in quarters of a step.
const CRUMBS: i32 = 400;
/// How high a rubber stands that is not pressed, in quarters of a step, and how far a full press brings it down.
const RESTS: f32 = 610.0;
const YIELDS: f32 = 600.0;
/// What it takes for each quarter of a step it is down and cell of way, and the trace it leaves for each step a cell lies under the top.
const TAKES: f32 = 0.000_3;
const TRACE: f32 = 2.0;
/// A full cell still takes a little of the new colour.
const COVERING: f32 = 0.08;
