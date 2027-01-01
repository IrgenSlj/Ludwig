//! A can of spray paint: a cone of drops, for as long as the hand holds it there.
//!
//! What comes to a cell is worked out from where the can is, in closed form: the less the farther away, the less the farther off the can's
//! axis, and the less the more the paper is turned from it. Held askew, its long uneven oval comes of that by itself. Whether a drop falls on a
//! cell is asked of a hash, so a thin cloud is speckled and a thick one even, and always the same. What a full cell does not take
//! runs down.

use crate::spare::Spare;
use crate::stick::{Line, Touch, noise};
use crate::surface::{CELL_MM, SIDE, Surface, Tooth, over};
use std::collections::BTreeMap;
use std::rc::Rc;

/// How long a puff lasts at most, ms: the can's way is a row of them, close enough together that none shows.
const PUFF: f32 = 30.0;
/// The first, as the nozzle opens: a tap leaves a little.
const OPENS: f32 = 15.0;
/// Longer than this between two touches the nozzle was shut, ms.
const SHUT: f32 = 10_000.0;
/// What comes in a ms to the middle of a cloud this wide, mm, from the cloud's middle to its rim.
const RATE: f32 = 56.0;
const WIDE: f32 = 8.0;
/// Nearer than this the cloud gets no denser, as a share of [`WIDE`].
const NEAREST: f32 = 0.3;
/// How wide the cone is: the cloud's radius for each step away from the can.
const CONE: f32 = 0.32;
/// The can's distance for a cloud as wide as [`WIDE`], in inches of the measured loss, and what gets there: less from farther.
const FAR: f32 = 7.0;
const THERE: [f32; 2] = [1.02, 0.034];
/// The most a can is held askew: the tangent of 45 degrees.
const ASKEW: f32 = 1.0;
/// All that a cell takes, and how much of the colour under it a drop takes up.
const FULL: f32 = 50_000.0;
const MIXES: f32 = 0.3;
/// A drop of the mist, a cell wide.
const MIST: f32 = 420.0;
/// The mist's cone, as a share of that of the spatter.
const WITHIN: f32 = 0.72;
/// Spatter: of the paint this share; a drop lies in a square of so many cells, and covers its own cells with this much.
const SPATTER: f32 = 0.05;
const APART: i32 = 7;
const BLOT: f32 = 7_000.0;
/// Runs: one in each strip so wide, mm, once this much has gathered there, in full cells at true size; so wide, and so many mm in a ms.
const STRIP: f32 = 3.0;
const GATHERS: f32 = 90.0;
const THICK: f32 = 0.7;
const FALLS: f32 = 0.018;
/// What a run leaves behind on a cell.
const TRAIL: f32 = 30_000.0;

/// What a can has done so far on its way.
#[derive(Clone, Debug, Default)]
pub(crate) struct Can {
    /// Of the next puff, how much is over: its way and its time; at 1 it is set down.
    full: f32,
    /// Its time so far, ms.
    time: f32,
    puffs: u32,
    at: Touch,
    /// By strip.
    runs: BTreeMap<i32, Drip>,
}

/// Paint that gathers, and then runs down.
#[derive(Clone, Debug, Default)]
struct Drip {
    /// What it has to leave, in the surface's steps.
    much: f32,
    /// Where its lower end is, once it runs; shut where it came to a tape.
    at: Option<[f32; 2]>,
    shut: bool,
}

/// A puff: the cone as it stands on the paper, in cells.
struct Cone {
    at: [f32; 2],
    /// From the cloud's middle back to the can, a step long and as long as it is.
    back: [f32; 3],
    from: f32,
    /// One over the cone's width squared, and what comes to the middle.
    round: f32,
    much: f32,
    low: [i32; 2],
    high: [i32; 2],
}

impl Cone {
    fn at(radius: f32, much: f32, at: [f32; 2], lean: [f32; 2]) -> Cone {
        let askew = (lean[0] * lean[0] + lean[1] * lean[1]).sqrt();
        let held = if askew > ASKEW { ASKEW / askew } else { 1.0 };
        let [x, y] = lean.map(|v| v * held);
        let long = (1.0 + x * x + y * y).sqrt();
        let (from, askew) = (radius / CONE, askew * held);
        // The cone's far edge lies farther out than its near one: the tangent of both angles together.
        let (cos, sin) = (1.0 / long, askew / long);
        let edge = |way: f32| from * (cos * (askew + way * CONE) / (1.0 - way * askew * CONE) - sin);
        let (far, near) = (edge(1.0), -edge(-1.0));
        // A box that holds the oval, whichever way it lies: its far end points away from the can.
        let reach = |v: f32| {
            let along = if askew > 0.0 { v / askew } else { 0.0 };
            let side = (1.0 - along * along).max(0.0).sqrt() * radius * (1.0 + 0.5 * askew);
            let ends = [-far * along, near * along];
            [ends[0].min(ends[1]) - side, ends[0].max(ends[1]) + side]
        };
        let (xs, ys) = (reach(x), reach(y));
        Cone {
            at,
            back: [x / long, y / long, cos],
            from,
            round: 1.0 / (CONE * CONE),
            much,
            low: [(at[0] + xs[0]).floor() as i32, (at[1] + ys[0]).floor() as i32],
            high: [(at[0] + xs[1]).ceil() as i32, (at[1] + ys[1]).ceil() as i32],
        }
    }

    /// What comes to the paper at a place, for each of the two cones: the mist's and the spatter's.
    #[inline(always)]
    fn comes(&self, x: f32, y: f32) -> [f32; 2] {
        let [u, v, w] = self.back;
        let (dx, dy) = (x - self.at[0] - u * self.from, y - self.at[1] - v * self.from);
        let high = w * self.from;
        let all = dx * dx + dy * dy + high * high;
        let along = high * w - dx * u - dy * v;
        // The tangent of the angle off the axis, squared, over that of the rim.
        let off = (all - along * along) / (along * along) * self.round;
        let much = self.much * high * self.from * self.from / (all * all.sqrt());
        let bell = |off: f32| {
            let in_it = if (along > 0.0) & (off < 1.0) { 1.0 - off } else { 0.0 };
            much * in_it * in_it
        };
        [bell(off * (1.0 / (WITHIN * WITHIN))), bell(off)]
    }
}

/// What a puff's drops are and where they cannot go.
struct Drops<'a> {
    /// Red, green and blue, squared.
    colour: [i32; 3],
    seed: i32,
    near: Vec<&'a Spare>,
    tooth: Tooth<'a>,
}

/// The paint of one colour that comes to one cell. What the cell does not take.
#[inline(always)]
fn falls(much: &mut u16, gains: f32) -> (f32, f32) {
    let was = f32::from(*much);
    let all = was + gains;
    *much = all.min(FULL.max(was)) as u16;
    let share = if gains > 0.0 { gains / (gains + was * MIXES) } else { 0.0 };
    (share, (all - FULL.max(was)).max(0.0))
}

impl Surface {
    /// The nozzle opens here.
    pub(crate) fn opens(&mut self, line: &mut Line, at: &Touch, tooth: Tooth) {
        line.can = Can { time: OPENS, at: *at, ..Can::default() };
        self.puff(line, *at, tooth);
    }

    /// The can goes on, straight, to its next touch, and takes its time.
    pub(crate) fn blows(&mut self, line: &mut Line, to: &Touch, tooth: Tooth) {
        let a = line.can.at;
        let time = ((to.t - a.t) as f32).clamp(0.0, SHUT);
        let way = [to.x - a.x, to.y - a.y].map(|v| (v / CELL_MM) as f32);
        let long = (way[0] * way[0] + way[1] * way[1]).sqrt();
        let puffs = long / line.gap + time / PUFF;
        let (mut gone, mut next) = (0.0, 1.0 - line.can.full);
        while next <= puffs {
            let t = f64::from(next / puffs);
            let mix = |a: f64, b: f64| a + (b - a) * t;
            line.can.time += time * (next - gone) / puffs;
            let lean = [0, 1].map(|k| mix(a.lean[k], to.lean[k]));
            let here = Touch { x: mix(a.x, to.x), y: mix(a.y, to.y), press: mix(a.press, to.press), t: 0.0, lean };
            self.puff(line, here, tooth);
            (gone, next) = (next, next + 1.0);
        }
        if puffs > 0.0 {
            line.can.time += time * (puffs - gone) / puffs;
        }
        line.can.full = puffs - next + 1.0;
        line.can.at = *to;
    }

    /// One puff, as long as the time since the last.
    fn puff(&mut self, line: &mut Line, at: Touch, tooth: Tooth) {
        let time = std::mem::take(&mut line.can.time);
        line.can.puffs += 1;
        let worth = line.stick.worth;
        let far = (line.radius * worth * CELL_MM as f32 / WIDE).max(NEAREST);
        let there = (THERE[0] - THERE[1] * FAR * far).max(0.2) / (THERE[0] - THERE[1] * FAR);
        let much = RATE * time * (0.5 + at.press.clamp(0.0, 1.0) as f32) * there / (far * far);
        let place = [at.x, at.y].map(|v| (v / CELL_MM) as f32);
        let cone = Cone::at(line.radius, much, place, at.lean.map(|v| v as f32));
        let edges = [cone.low, cone.high].map(|v| v.map(|v| v as f32));
        let spares = Rc::clone(&line.spares);
        let drops = Drops {
            colour: line.stick.colour.map(|c| i32::from(c) * i32::from(c)),
            seed: noise(line.can.puffs as i32, 0x5eed) as i32,
            near: spares.iter().filter(|s| s.meets(edges[0], edges[1])).collect(),
            tooth,
        };
        let strip = (STRIP / (CELL_MM as f32 * worth)).max(8.0);
        for tile in over([cone.low[0], cone.high[0]], [cone.low[1], cone.high[1]]) {
            let lost = self.mist(&cone, tile, &drops);
            for (k, lost) in lost.into_iter().enumerate().filter(|(_, lost)| *lost > 0.0) {
                let x = tile.0 * SIDE as i32 + k as i32;
                line.can.runs.entry((x as f32 / strip).floor() as i32).or_default().much += lost;
            }
        }
        self.spatter(&cone, &drops);
        self.run_down(line, place[1], strip, time, &Drops { near: spares.iter().collect(), ..drops });
    }

    /// What of a puff comes to the cells of one tile; of each column, how much was too much.
    #[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
    fn mist(&mut self, cone: &Cone, at: (i32, i32), drops: &Drops) -> [f32; SIDE] {
        let side = SIDE as i32;
        let (left, low) = (at.0 * side, at.1 * side);
        let tile = self.tile(at, drops.tooth);
        let mut lost = [0.0f32; SIDE];
        for y in cone.low[1].max(low)..=cone.high[1].min(low + side - 1) {
            let (mut gains, mut share) = ([0.0f32; SIDE], [0.0f32; SIDE]);
            for (k, gains) in gains.iter_mut().enumerate() {
                let x = left + k as i32;
                let [much, _] = cone.comes(x as f32 + 0.5, y as f32 + 0.5);
                // Less than a drop is a drop here and none there.
                let luck = (noise(x ^ drops.seed, y) & 0xffff) as f32 * (MIST / 65_536.0);
                let drop = if much > luck { MIST } else { 0.0 };
                *gains = if much > MIST { much } else { drop };
            }
            drops.near.iter().for_each(|s| s.fill(left, y, &mut gains, 0.0));
            let cells = (y - low) as usize * SIDE..(y - low + 1) as usize * SIDE;
            let much = tile.much[cells.clone()].iter_mut();
            for (((much, gains), share), lost) in much.zip(&gains).zip(&mut share).zip(&mut lost) {
                let (new, more) = falls(much, *gains);
                *share = new;
                *lost += more;
            }
            for (plane, new) in tile.hue.iter_mut().zip(drops.colour) {
                for (old, share) in plane[cells.clone()].iter_mut().zip(&share) {
                    let was = i32::from(*old);
                    *old = (was + ((new - was) as f32 * share) as i32) as u16;
                }
            }
        }
        lost
    }

    /// The larger drops of a puff, which are round and fly farther out.
    fn spatter(&mut self, cone: &Cone, drops: &Drops) {
        let seed = drops.seed;
        let squares = |k: usize| cone.low[k].div_euclid(APART)..=cone.high[k].div_euclid(APART);
        for (i, j) in squares(1).flat_map(|j| squares(0).map(move |i| (i, j))) {
            let [x, y] = [i, j].map(|v| (v * APART) as f32);
            let [_, much] = cone.comes(x + APART as f32 / 2.0, y + APART as f32 / 2.0);
            let (luck, place) = (noise(i ^ seed, j), noise(j ^ seed, i));
            let part = |v: u32, at: u32| (v >> at & 0xff) as f32 / 255.0;
            // Small ones are the most.
            let small = part(place, 0);
            let r = 0.6 + 1.9 * small * small * small;
            let chance = much * SPATTER * (APART * APART) as f32 / (std::f32::consts::PI * r * r * BLOT);
            if (luck & 0xffff) as f32 >= chance * 65_536.0 {
                continue;
            }
            let free = APART as f32 - 2.0 * r;
            let at = [x + r + free * part(place, 8), y + r + free * part(place, 16)];
            self.blot(at, r, BLOT, drops);
        }
    }

    /// Fills the cells of a round place up to `much` more; all that went there, and whether any of it was free.
    fn blot(&mut self, at: [f32; 2], r: f32, much: f32, drops: &Drops) -> (f32, bool) {
        let side = SIDE as i32;
        let [xs, ys] = at.map(|v| [(v - r).floor() as i32, (v + r).ceil() as i32]);
        let (mut all, mut any) = (0.0, false);
        for y in ys[0]..=ys[1] {
            for x in xs[0]..=xs[1] {
                let (dx, dy) = (x as f32 + 0.5 - at[0], y as f32 + 0.5 - at[1]);
                let mut free = [1.0f32];
                drops.near.iter().for_each(|s| s.fill(x, y, &mut free, 0.0));
                if dx * dx + dy * dy > r * r || free[0] == 0.0 {
                    continue;
                }
                any = true;
                let tile = self.tile((x.div_euclid(side), y.div_euclid(side)), drops.tooth);
                let i = (y.rem_euclid(side) * side + x.rem_euclid(side)) as usize;
                let was = f32::from(tile.much[i]);
                let (share, _) = falls(&mut tile.much[i], much);
                all += f32::from(tile.much[i]) - was;
                for (plane, new) in tile.hue.iter_mut().zip(drops.colour) {
                    let old = i32::from(plane[i]);
                    plane[i] = (old + ((new - old) as f32 * share) as i32) as u16;
                }
            }
        }
        (all, any)
    }

    /// Lets what gathered run down for as long as the puff was: a run leaves a trail, and ends where nothing is left of it.
    fn run_down(&mut self, line: &mut Line, from: f32, strip: f32, time: f32, drops: &Drops) {
        let worth = line.stick.worth;
        let cells = 1.0 / (CELL_MM as f32 * worth);
        let (r, most) = ((THICK / 2.0 * cells).max(1.0), (FALLS * time * cells).max(1.0) as i32);
        for (&of, drip) in &mut line.can.runs {
            let luck = noise(of, 0x0d41);
            let part = |at: u32| (luck >> at & 0xff) as f32 / 255.0;
            // As much as so many cells at true size hold.
            let gathers = GATHERS * FULL * (0.4 + 1.6 * part(0)) / (worth * worth);
            if drip.shut || drip.at.is_none() && drip.much < gathers {
                continue;
            }
            let at = drip.at.get_or_insert([(of as f32 + 0.15 + 0.7 * part(8)) * strip, from]);
            for _ in 0..most {
                if drip.much <= 0.0 {
                    break;
                }
                let (left, any) = self.trail(*at, r, drops);
                drip.much -= left;
                drip.shut = !any;
                if drip.shut {
                    break;
                }
                at[1] -= 1.0;
                at[0] += ((noise(at[1] as i32 >> 3, of) & 0xff) as f32 / 255.0 - 0.5) * 0.12;
            }
        }
    }

    /// A step of a run: its cells hold as much as a run leaves, or more.
    fn trail(&mut self, at: [f32; 2], r: f32, drops: &Drops) -> (f32, bool) {
        let (x, y) = (at[0].floor() as i32, at[1].floor() as i32);
        let much = (TRAIL - f32::from(self.much(x, y))).max(0.0);
        self.blot(at, r, much, drops)
    }
}
