//! A typewriter's letters (PLAN A4): our own lettering, a cell to each character, with the feet a type bar has, struck
//! through a ribbon.
//!
//! What is uneven on a machine is kept apart as it is there. A key's type sits a little askew, the same way each time it is
//! struck. A strike is hard or soft, and lands heavier on one side, by where it stands in the text. The ribbon wears in
//! stretches. All of it follows from the text and the cell, so a page looks the same on every screen and each time.
//!
//! The strokes are gathered by how strong they are, so a page of text is a few marks and not one for each stroke.

use crate::grain::{ease, hash3, lerp};
use crate::model::Place;
use crate::note::{BASELINE, CAPITAL, NOTE_LINE, Note};
use crate::paint::{Geom, Part, Rgba};
use crate::pen::Size;
use crate::{Point2, Vec2};
use ludwig_plane::curve::Curve;
use ludwig_plane::letter;

/// A cell's width in capital heights: ten characters to the inch, their capitals 2.6 mm high.
pub const PITCH: f64 = 2.54 / HIGH;
/// The height of a capital on paper, mm.
pub const HIGH: f64 = 2.6;

/// The em of a machine's letters on paper, which has one size whatever the zoom: twelve characters to the inch for a fine pen,
/// ten for a medium one and six for a wide one.
pub fn em(size: Size) -> f64 {
    let to_the_inch = match size.factor() {
        f if f < 0.8 => 12.0,
        f if f < 1.6 => 10.0,
        _ => 6.0,
    };
    25.4 / to_the_inch / PITCH / CAPITAL
}

/// Whether there is a type for every character.
pub fn has(text: &str) -> bool {
    text.split('\n').flat_map(str::chars).all(|c| letter::glyph(c).is_some())
}

/// How many strengths of a strike are told apart, and the weakest.
const LEVELS: usize = 5;
const SOFT: f64 = 0.6;

/// The passes of a strike: its width in lines of the lettering, how much of the ribbon's ink it leaves, and how far it is
/// moved to the heavy side. The ink that soaks into the paper beside the type, the type, and where it struck hardest.
const PASSES: [(f64, f64, f64); 3] = [(1.95, 0.16, 0.0), (1.25, 0.7, 0.0), (0.85, 0.55, 0.24)];

/// The strokes of a typed note; `None` where the lettering lacks one of its characters.
pub(crate) fn paint(n: &Note, Rgba(ink): Rgba, place: &Place) -> Option<Vec<Part>> {
    let grid = CAPITAL * n.em / letter::HEIGHT;
    let mut passes: [[Vec<[Point2; 2]>; LEVELS]; 3] = Default::default();
    let mut struck = 0;
    for (row, line) in n.text.split('\n').enumerate() {
        for (column, ch) in line.chars().enumerate() {
            let glyph = letter::glyph(ch)?;
            if ch == ' ' {
                struck += 1;
                continue;
            }
            let [key, turned, _] = hash3(ch as u32, 11, 5).map(unit);
            let [force, side, lean] = hash3(struck, ch as u32, 7).map(unit);
            // The ribbon moves on with every strike, and is dry in stretches.
            let at = f64::from(struck) / 9.0;
            let worn = |i: f64| (unit(hash3(i as u32, 3, 1)[0]) + 1.0) / 2.0;
            let wet = lerp(worn(at.floor()), worn(at.floor() + 1.0), ease(at.fract()));
            let strong = (0.35 * (force + 1.0) / 2.0 + 0.65 * wet).clamp(0.0, 1.0);
            let level = ((strong * LEVELS as f64) as usize).min(LEVELS - 1);
            struck += 1;
            // Its cell's middle on the base line, moved as its key is askew.
            let across = (column as f64 + 0.5) * PITCH * letter::HEIGHT + 0.3 * turned;
            let down = -(row as f64 * NOTE_LINE + BASELINE) * letter::HEIGHT / CAPITAL + 0.45 * key;
            let tilt = 0.022 * turned;
            let heavy = Vec2::new(side, lean);
            // A wide letter is cut narrow on its type bar, to stay in its cell.
            let narrow = (ROOM / glyph.width).min(1.0);
            let strokes = strokes(ch, &glyph);
            for (pass, (_, _, moved)) in passes.iter_mut().zip(PASSES) {
                let onto = |p: Point2| {
                    let (x, y) = ((p.x - glyph.width / 2.0) * narrow, p.y);
                    let q = Vec2::new(across + x - tilt * y, down + y + tilt * x) + heavy * moved;
                    place.apply(n.text_at() + q * grid)
                };
                pass[level].extend(strokes.iter().map(|s| s.map(onto)));
            }
        }
    }
    let full = f64::from(ink & 0xff);
    let mut out = Vec::new();
    for (pass, (width, share, _)) in passes.into_iter().zip(PASSES) {
        for (level, segs) in pass.into_iter().enumerate().filter(|(_, segs)| !segs.is_empty()) {
            let strong = SOFT + (1.0 - SOFT) * (level as f64 + 0.5) / LEVELS as f64;
            let alpha = (full * share * strong).round() as u32;
            let geom = Geom::Lines { segs, width: width * grid * place.scale() };
            out.push(Part { geom, colour: Rgba(ink & !0xff | alpha) });
        }
    }
    Some(out)
}

/// A hash as a number in -1..=1.
fn unit(h: u32) -> f64 {
    f64::from(h) / f64::from(u32::MAX) * 2.0 - 1.0
}

/// A character's strokes as short straight ones on the lettering's grid, with its feet. The painters end a line flat, so
/// each reaches on: a straight one by half a line, as type is square at its ends, and a piece of a round by what closes
/// the gap to the next at their outer corner.
fn strokes(ch: char, glyph: &letter::Letter) -> Vec<[Point2; 2]> {
    if ch == 'l' {
        // The lettering's own ends in a hook; on a type bar it is a post on a wide foot.
        let (x, half) = (glyph.width / 2.0, WIDE + SQUARE);
        let [top, base] = [9.5, 0.5].map(|y| Point2::new(x, y));
        return vec![reach(top, base, SQUARE), side(top, half, 0.0), side(base, half, half)];
    }
    let mut out = Vec::new();
    let half = if glyph.width < 3.0 { WIDE } else { FOOT } + SQUARE;
    for path in glyph.paths() {
        for curve in path.curves() {
            let Curve::Arc(arc) = curve else {
                out.push(reach(curve.at(0.0), curve.at(1.0), SQUARE));
                continue;
            };
            let steps = (arc.sweep().abs() / 0.5).ceil().max(1.0);
            let more = 0.4 * arc.sweep().abs() / steps;
            let mut from = curve.at(0.0);
            for i in 1..=steps as u32 {
                let to = curve.at(f64::from(i) / steps);
                out.push(reach(from, to, more));
                from = to;
            }
        }
        if path.closed() || !(ch.is_alphabetic() || ch == '1') {
            continue;
        }
        let ends = [path.curves().first(), path.curves().last()];
        for (at, curve) in ends.into_iter().flatten().enumerate() {
            let Curve::Seg(_) = curve else { continue };
            let (end, before) = if at == 0 { (curve.at(0.0), curve.at(1.0)) } else { (curve.at(1.0), curve.at(0.0)) };
            let steep = (end.y - before.y).abs() > 1.5 * (end.x - before.x).abs();
            if !steep || !LINES.contains(&end.y) {
                continue;
            }
            let top = end.y > before.y;
            if !top || ch.is_uppercase() {
                out.push(side(end, half, half));
            } else if !matches!(ch, 'a' | 't') {
                // A small letter's top has a foot on its left alone; the right arm of a v has both.
                out.push(side(end, half, if before.x < end.x { half } else { 0.0 }));
            }
        }
    }
    out
}

/// A straight piece from `a` to `b`, longer by `by` at both ends.
fn reach(a: Point2, b: Point2, by: f64) -> [Point2; 2] {
    let long = b - a;
    let more = long * (by / long.length());
    [a - more, b + more]
}

/// A foot at a stroke's end, to its left and right.
fn side(p: Point2, left: f64, right: f64) -> [Point2; 2] {
    [Point2::new(p.x - left, p.y), Point2::new(p.x + right.max(SQUARE), p.y)]
}

/// The heights a type's strokes end on, on the lettering's grid: base, small letter, capital and descender.
const LINES: [f64; 4] = [0.5, 6.5, 9.5, -2.5];
/// Half a line, half a foot's width without it, and that of a thin letter; and the widest a letter's outline is in its cell.
const SQUARE: f64 = 0.5;
const FOOT: f64 = 0.8;
const WIDE: f64 = 1.9;
const ROOM: f64 = 7.4;
