//! Dry contact: chalk, pastel and charcoal.
//!
//! Stick and paper are both uneven. The stick sinks until what it presses away carries the hand's force: the heights over its level,
//! added up, are the force. It leaves pigment where they touch, the more the harder and the longer, and the less the fuller the
//! cell is. So a light hand marks only the peaks of the paper, a second pass and a firm hand fill the hollows, and nothing
//! has to say so. Model: contact of two height fields after the published work on wax crayons; the rule is our own.

use crate::surface::{CELL_MM, FINE, SIDE, Surface, Tooth, over};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Hard and dusty: it stays on the peaks.
    Chalk,
    /// Soft and thick: it fills the paper and covers what is there.
    Pastel,
    /// Soft and thin: it goes on in one breath and never gets thick.
    Charcoal,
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
    pub const ALL: [Kind; 3] = [Kind::Chalk, Kind::Pastel, Kind::Charcoal];

    const fn nature(self) -> Nature {
        match self {
            Kind::Chalk => {
                Nature { soft: 105.0, leaves: 0.8, full: 22_000.0, mixes: 0.6, grit: 150, rubs: 40, dust: 4 }
            }
            Kind::Pastel => {
                Nature { soft: 300.0, leaves: 1.4, full: 48_000.0, mixes: 0.25, grit: 90, rubs: 130, dust: 1 }
            }
            Kind::Charcoal => {
                Nature { soft: 210.0, leaves: 0.6, full: 15_000.0, mixes: 0.9, grit: 190, rubs: 90, dust: 3 }
            }
        }
    }
}

/// Where the stick is on the sheet, in mm, and how hard it is pressed, 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Touch {
    pub x: f64,
    pub y: f64,
    pub press: f64,
}

/// A stick: its kind, how wide its end is, in mm, and its colour, red, green and blue.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stick {
    pub kind: Kind,
    pub width: f64,
    pub colour: [u8; 3],
}

/// The widest end a stick has, mm.
pub const WIDEST: f64 = 40.0;
/// Over this no height goes: the paper's 256 steps and the thickest pigment, in quarters.
const HIGHEST: usize = 256 * FINE as usize + 256;

fn noise(x: i32, y: i32) -> u32 {
    let mut v = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
    v = (v ^ (v >> 15)).wrapping_mul(0x2C1B_3C6D);
    v = (v ^ (v >> 12)).wrapping_mul(0x297A_2D39);
    v ^ (v >> 15)
}

/// A stick on the paper, between two of its touches.
#[derive(Clone, Copy, Debug)]
pub struct Line {
    stick: Stick,
    /// In cells: how far the end reaches, and how far apart it is set down.
    radius: f32,
    gap: f32,
    last: [f32; 3],
    /// The way still to go until it is set down again.
    left: f32,
    /// Of the powder it gave last, the share that the full peaks did not take: it goes on into the hollows.
    spare: f32,
}

fn in_cells(t: &Touch) -> [f32; 3] {
    [(t.x / CELL_MM) as f32, (t.y / CELL_MM) as f32, t.press.clamp(0.0, 1.0) as f32]
}

impl Surface {
    /// A stick drawn over the paper along `way`; a way of one touch is a dab.
    pub fn draw(&mut self, stick: &Stick, way: &[Touch], tooth: Tooth) {
        let Some((first, rest)) = way.split_first() else { return };
        let mut line = self.set(stick, first, tooth);
        rest.iter().for_each(|t| self.go(&mut line, t, tooth));
    }

    /// The stick is set on the paper.
    pub fn set(&mut self, stick: &Stick, at: &Touch, tooth: Tooth) -> Line {
        let radius = (stick.width.clamp(CELL_MM, WIDEST) / CELL_MM / 2.0) as f32;
        // Close enough together that the end's own edge does not show, and no closer than a cell.
        let gap = (radius / 6.0).max(1.0);
        let last = in_cells(at);
        let mut line = Line { stick: *stick, radius, gap, last, left: gap, spare: 0.0 };
        self.settle(&mut line, last, tooth);
        line
    }

    /// The stick goes on, straight, to its next touch.
    pub fn go(&mut self, line: &mut Line, to: &Touch, tooth: Tooth) {
        let (a, b) = (line.last, in_cells(to));
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let long = (dx * dx + dy * dy).sqrt();
        let mut along = line.left;
        while along <= long {
            let t = along / long;
            let here = [a[0] + dx * t, a[1] + dy * t, a[2] + (b[2] - a[2]) * t];
            self.settle(line, here, tooth);
            along += line.gap;
        }
        (line.left, line.last) = (along - long, b);
    }

    /// One place of the stick, for the way it goes until the next.
    fn settle(&mut self, line: &mut Line, [cx, cy, press]: [f32; 3], tooth: Tooth) {
        let Line { stick, radius, gap: way, .. } = *line;
        let n = stick.kind.nature();
        let (mx, my) = (cx.floor() as i32, cy.floor() as i32);
        let far = radius.ceil() as i32 + 1;
        let (xs, ys) = ([mx - far, mx + far], [my - far, my + far]);
        let round = 1.0 / (radius * radius);
        // The end's shape: worn round at its rim, and uneven, the same all along the stroke.
        let end = |x: i32, y: i32| {
            let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
            let r = (dx * dx + dy * dy) * round;
            let grit = ((noise((x - mx) >> 1, (y - my) >> 1) & 0xff) as i32 * n.grit) >> 8;
            (r < 1.0).then(|| (r * r * RIM) as i32 + grit)
        };
        let side = SIDE as i32;
        let cells = |(i, j): (i32, i32)| {
            let of = |v: [i32; 2], o: i32| (v[0].max(o * side), v[1].min(o * side + side - 1));
            let ((x0, x1), (y0, y1)) = (of(xs, i), of(ys, j));
            (y0..=y1).flat_map(move |y| (x0..=x1).map(move |x| (x, y, ((y - j * side) * side + x - i * side) as usize)))
        };
        if press <= 0.0 {
            return;
        }
        let mut heights = vec![0u16; HIGHEST];
        let mut all = 0;
        for at in over(xs, ys) {
            let tile = self.tile(at, tooth);
            for (x, y, i) in cells(at) {
                if let Some(end) = end(x, y) {
                    heights[(tile.top(i) - end).max(0) as usize] += 1;
                    all += 1;
                }
            }
        }
        // Down until the heights over the level, added up, are the force.
        let force = (press * n.soft * all as f32) as u32;
        let (mut level, mut load, mut above) = (HIGHEST, 0u32, 0u32);
        while level > 0 && load < force {
            level -= 1;
            above += u32::from(heights[level]);
            load += above;
        }
        let level = level as i32;
        let rubs = n.rubs + (line.spare * HOLLOWS) as i32;
        let (mut given, mut refused) = (0.0f32, 0.0f32);
        let new = stick.colour.map(|c| i32::from(c) * i32::from(c));
        for at in over(xs, ys) {
            let tile = self.tile(at, tooth);
            for (x, y, i) in cells(at) {
                let Some(end) = end(x, y) else { continue };
                let deep = tile.top(i) - end - level;
                let much = f32::from(tile.much[i]);
                let free = 1.0 - much / n.full;
                let deep = match deep {
                    1.. => deep as f32,
                    _ if deep > -rubs => (deep + rubs) as f32 * RUBBED,
                    _ if deep > -CRUMBS && noise(x, y) & 0xff < n.dust => 12.0,
                    _ => continue,
                };
                given += deep;
                refused += deep * (1.0 - free);
                let gains = (n.leaves * deep * way * free.max(COVERING)).min(n.full);
                let share = gains / (gains + much * n.mixes.min(1.0));
                for (old, new) in tile.hue[i].iter_mut().zip(new) {
                    let was = i32::from(*old);
                    *old = (was + ((new - was) as f32 * share) as i32) as u16;
                }
                tile.much[i] = (much + gains).min(n.full.max(much)) as u16;
            }
        }
        line.spare = refused / given.max(1.0);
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
/// A full cell still takes a little of the new colour.
const COVERING: f32 = 0.08;
