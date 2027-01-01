//! Oil and acrylic, laid with a tuft of hair.
//!
//! The tuft is a row of strands across its way. Each has its own share of paint and lays it in a furrow beside the next one's, until it has none
//! left: what it has is worked out from its number and the way the brush has gone. Where the strand is nearly dry it only reaches the paper's peaks. The brush takes
//! nothing up: the colours mix in the paper's own cells, and each takes some of the one behind it, so a colour is drawn along for a while.
//! Paint here has a thickness, in thousandths of a mm, and the light falls on it ([`crate::surface::Surface::picture`]).

use crate::spare::Spare;
use crate::stick::{End, Kind, Line, Row, noise};
use crate::surface::{CELL_MM, SIDE, Surface, Tooth, over};

/// What a kind of paint does.
struct Body {
    /// How thick a full strand lays it, in thousandths of a mm.
    thick: f32,
    /// How much of the colour on the paper a pass of the brush changes for its own, and how much of the one behind a cell takes.
    gives: f32,
    drags: f32,
}

const fn body(kind: Kind) -> Body {
    match kind {
        Kind::Acrylic => Body { thick: 85.0, gives: 4.0, drags: 0.0 },
        _ => Body { thick: 170.0, gives: 0.2, drags: 0.5 },
    }
}

/// A strand is so wide, mm, and has paint for so many widths of the brush, the poorest and the richest.
const STRAND: f32 = 0.34;
const LASTS: [f32; 2] = [25.0, 70.0];
/// With less than this share of its paint a strand no longer fills the hollows.
const DRY: f32 = 0.45;
/// How low a furrow is beside its ridge, and how much higher the paint stands that the brush pushes to its sides.
const FURROW: f32 = 0.3;
const SIDES: f32 = 0.9;
/// How long the brush's end is, of its width: the shortest strand and how much more the longest.
const LONG: [f32; 2] = [0.35, 0.55];
/// How wide a dab is, of the brush.
const DAB: f32 = 0.62;
/// How fast the paint under a brush takes its shape: all of it in so many of its radii.
const SHAPED: f32 = 0.4;
/// How much of what stands too high a pass takes down.
const COMBS: f32 = 0.3;
/// How much the hills of the paper show through, in thousandths of a mm a step of its height.
pub(crate) const SHOWS: f32 = 0.25;
/// The most that stands on a cell, and the pigment in each thousandth of a mm of it, in the surface's steps.
const MOST: f32 = 3_000.0;
pub(crate) const PIGMENT: f32 = 380.0;
pub(crate) const FULL: f32 = 50_000.0;
/// How much of the light of two paints adds up, where the rest is what neither swallows.
pub(crate) const SCATTERS: f32 = 0.35;
/// No colour is darker: by nothing one cannot divide.
pub(crate) const DARK: f32 = 40.0;

/// What a tuft has done so far on its way.
#[derive(Clone, Debug, Default)]
pub(crate) struct Tuft {
    /// Where the hand goes, and where the strands point, which follow it: a step long; none before it goes.
    pub(crate) goes: [f32; 2],
    pub(crate) points: [f32; 2],
    /// Its way so far, in cells.
    pub(crate) gone: f32,
}

/// A strand where it is: how full, how high it lays the paint, of 1, and how far it touches before and behind the brush's middle, in cells.
#[derive(Clone, Copy, Default)]
struct Strand {
    full: f32,
    high: f32,
    long: f32,
}

/// The cells under the brush, taken out of their tiles.
struct Under {
    thick: Vec<f32>,
    hue: [Vec<f32>; 3],
}

/// The light of two paints stirred together, this `share` of it the second's. What each swallows stays swallowed, so yellow and blue are green; and some
/// of what each throws back comes through, so white makes a dark paint lighter.
#[inline(always)]
pub(crate) fn stirred(a: f32, b: f32, share: f32) -> f32 {
    let swallowed = a * b / (a * share + b * (1.0 - share));
    swallowed + SCATTERS * (a + (b - a) * share - swallowed)
}

impl Tuft {
    /// It goes on so far, and turns the way the hand goes.
    pub(crate) fn follows(&mut self, far: f32) {
        if self.goes == [0.0; 2] {
            return;
        }
        let [x, y] = [0, 1].map(|k| self.points[k] * 0.7 + self.goes[k] * 0.3);
        let long = (x * x + y * y).sqrt();
        self.points = if long > 0.1 { [x / long, y / long] } else { self.goes };
        self.gone += far;
    }

    /// The strands across the brush, by halves of a cell from its left side.
    fn strands(&self, radius: f32, worth: f32, press: f32) -> Vec<Strand> {
        let wide = (STRAND / (CELL_MM as f32 * worth)).max(1.0);
        let part = |strand: i32, of: i32| (noise(strand, of) & 0xffff) as f32 / 65_536.0;
        let still = self.points == [0.0; 2];
        let halves = 4 * radius.ceil() as i32 + 8;
        let one = |k: i32| {
            let across = (k - halves / 2) as f32 * 0.5;
            let at = across / wide;
            let of = at.floor();
            let (of, t) = (of as i32, at - of);
            let mix = |salt: i32| part(of, salt) * (1.0 - t) + part(of + 1, salt) * t;
            let lasts = (LASTS[0] + (LASTS[1] - LASTS[0]) * mix(0x1a57)) * 2.0 * radius;
            let gone = (self.gone / lasts).min(1.0);
            let full = 1.0 - gone * gone;
            // The paint that a brush pushes aside stands along its edges.
            let side = ((across / radius).abs() - 0.8).clamp(0.0, 0.14) / 0.14;
            let furrow = if still { 0.6 } else { FURROW + (1.0 - FURROW) * mix(0x0f42) + SIDES * side * press };
            // No two strands are as long, and those at the sides touch now and then.
            let edge = across / radius;
            let round = (1.0 - edge * edge).max(0.0).sqrt();
            let sways = (noise(of, (self.gone / (3.0 * wide)) as i32) & 0xff) as f32 / 255.0;
            let long = if edge.abs() > 0.86 + 0.14 * sways { 0.0 } else { round * (LONG[0] + LONG[1] * mix(0x1093)) };
            Strand { full, high: furrow * full * (1.3 - 0.6 * press), long: long * radius }
        };
        (0..halves).map(one).collect()
    }
}

impl Surface {
    /// The brush where it stands, for the way it goes until the next place.
    #[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
    pub(crate) fn brushes(&mut self, line: &mut Line, [cx, cy, press]: [f32; 3], tooth: Tooth) {
        let b = body(line.stick.kind);
        let (radius, tuft) = (line.radius, &mut line.tuft);
        tuft.follows(line.gap);
        let ([px, py], strands) = (tuft.points, line.tuft.strands(radius, line.stick.worth, press));
        let end = End::at(line, cx, cy);
        let near = line.near(&end);
        let was = self.under(&end, tooth);
        let back = [px, py].map(|v| (v * line.gap).round() as i32);
        let back = (back[1] * end.wide + back[0]) as usize;
        let drags = if back == 0 { 0.0 } else { b.drags };
        let new = line.stick.colour.map(|c| (f32::from(c) * f32::from(c)).max(DARK));
        // Set down and not drawn on yet, it leaves a dab.
        let (still, dab) = ((px, py) == (0.0, 0.0), DAB * DAB * radius * radius);
        let pass = if still { 1.0 } else { (line.gap / (SHAPED * radius)).min(1.0) };
        let middle = (strands.len() / 2) as f32;
        for at in over(end.xs, end.ys) {
            let tile = self.tile(at, tooth);
            for Row { y, x, cells, under } in end.rows(at) {
                let up = y as f32 + 0.5 - cy;
                let long = cells.len();
                let mut free = [1.0f32; SIDE];
                near.iter().for_each(|s: &&Spare| s.fill(x, y, &mut free[..long], 0.0));
                let (mut lies, mut gives, mut takes) = ([0.0f32; SIDE], [0.0f32; SIDE], [0.0f32; SIDE]);
                for k in 0..long {
                    let over = (x + k as i32) as f32 + 0.5 - cx;
                    let strand = strands[((over * -py + up * px) * 2.0 + middle) as usize];
                    let (thick, paper) = (was.thick[under.start + k], f32::from(tile.paper[cells.start + k]));
                    // A dry strand comes down to the peaks alone.
                    let down = paper + thick > 255.0 * (1.0 - strand.full / DRY);
                    let along = over * px + up * py;
                    let touches = if still { over * over + up * up < dab } else { along.abs() < strand.long };
                    let here = if touches & down & (strand.full > 0.0) { pass * free[k] } else { 0.0 };
                    let wanted = (b.thick * strand.high + (128.0 - paper) * SHOWS).max(4.0);
                    let more = wanted - thick;
                    let more = if more > 0.0 { more } else { more * COMBS * strand.full } * here;
                    let gains = more.max(0.0);
                    lies[k] = (thick + more).min(MOST);
                    gives[k] = (gains / (gains + thick + 0.01)).max((b.gives * strand.high * here).min(1.0));
                    // Only from a cell that has paint, and of one that has as well.
                    let behind = (under.start + k).wrapping_sub(back);
                    let wet = was.thick.get(behind).is_some_and(|v| *v > 0.0) & (thick > 0.0);
                    takes[k] = if wet { drags * here / pass * strand.high.min(1.0) } else { 0.0 };
                }
                let planes = tile.hue.iter_mut().zip(&was.hue).zip(new);
                for ((plane, was), new) in planes {
                    for (k, old) in plane[cells.clone()].iter_mut().enumerate() {
                        let here = was[under.start + k];
                        let behind = was.get((under.start + k).wrapping_sub(back)).copied().unwrap_or(here);
                        let drawn = if takes[k] > 0.0 { stirred(here, behind, takes[k]) } else { here };
                        *old = (stirred(drawn, new, gives[k]) + 0.5) as u16;
                    }
                }
                let thick = tile.thick.get_or_insert_with(|| vec![0; SIDE * SIDE].into());
                for (((thick, much), lies), gives) in
                    thick[cells.clone()].iter_mut().zip(&mut tile.much[cells]).zip(lies).zip(gives)
                {
                    *thick = lies as u16;
                    let covers = if gives > 0.0 { (lies * PIGMENT).min(FULL) as u16 } else { 0 };
                    *much = covers.max(*much);
                }
            }
        }
    }

    /// What lies under the end.
    fn under(&mut self, end: &End, tooth: Tooth) -> Under {
        let all = (end.wide * end.wide) as usize;
        let mut out = Under { thick: vec![0.0; all], hue: [(); 3].map(|()| vec![DARK; all]) };
        for at in over(end.xs, end.ys) {
            let tile = self.tile(at, tooth);
            for Row { cells, under, .. } in end.rows(at) {
                if let Some(thick) = &tile.thick {
                    let to = out.thick[under.clone()].iter_mut();
                    to.zip(&thick[cells.clone()]).for_each(|(to, v)| *to = f32::from(*v));
                }
                for (to, plane) in out.hue.iter_mut().zip(&tile.hue) {
                    let to = to[under.clone()].iter_mut();
                    to.zip(&plane[cells.clone()]).for_each(|(to, v)| *to = f32::from(*v).max(DARK));
                }
            }
        }
        out
    }
}
