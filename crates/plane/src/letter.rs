//! Lettering: Ludwig's own single-stroke glyphs after ISO 3098 type B (`docs/PLANE.md` D4, 13.1).
//!
//! A glyph is the centre line of its strokes, drawn with a pen one line width d wide on a grid of pitch d, a tenth of
//! the lettering height h. Coordinates are in d. The outline runs from x = 0 to the glyph's width `k`, and from the
//! base y = 0 to the capital height y = 10, so a centre line stays half a line width inside: a capital's runs from
//! 0.5 to 9.5. Outlines sit 2d apart, so a glyph advances k + 2d. Every stroke is segments and arcs through points on
//! an eighth of the grid, or on the 3-4-5 points of a circle of radius 2.5d, so each coordinate is exact in binary.
//!
//! [`set`] lays a line of text out on the sheet: the glyphs' paths scaled to a height, turned to a direction and
//! moved to an anchor, with the line's [`width`].

use crate::curve::Refusal;
use crate::path::{Path, Span};
use crate::place::Motion;
use ludwig_math::tol::Tol;
use ludwig_math::vec::{Dir2, Point2};

/// The line width d, the grid's pitch.
pub const LINE: f64 = 1.0;
/// The lettering height h, the outline of a capital.
pub const HEIGHT: f64 = 10.0;
/// The space between two glyphs' outlines.
pub const SPACING: f64 = 2.0;

/// One pen stroke: a path from `start`.
#[derive(Debug)]
pub struct Stroke {
    pub start: Point2,
    pub spans: &'static [Span],
}

/// A character's strokes and the width `k` of its outline.
#[derive(Debug)]
pub struct Glyph {
    pub ch: char,
    pub width: f64,
    pub strokes: &'static [Stroke],
}

impl Glyph {
    /// From one glyph's start to the next's.
    pub fn advance(&self) -> f64 {
        self.width + SPACING
    }

    /// The strokes as paths, in d.
    pub fn paths(&self) -> Vec<Path> {
        let tol = Tol::RESOLUTION;
        self.strokes.iter().map(|s| Path::new(s.start, s.spans, tol).expect("every stroke is tested")).collect()
    }
}

/// The glyph for `ch`, if the table has one.
pub fn glyph(ch: char) -> Option<&'static Glyph> {
    TABLE.iter().find(|g| g.ch == ch)
}

/// Every glyph, in the order of their characters.
pub fn table() -> &'static [Glyph] {
    TABLE
}

/// The point a line of text is set from, on its base line: the line's start, centre or end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
    Start,
    Centre,
    End,
}

/// Why a line of text cannot be set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unset {
    /// The lettering has no glyph for this character, the line's first such.
    Char(char),
    /// The height is not finite and above zero.
    Height,
    /// A stroke cannot stand where it would go: out of model space, or under the tolerance at this height.
    Stroke(Refusal),
}

/// A line of text set on the sheet: its strokes, glyph by glyph, and its width in mm.
#[derive(Clone, Debug, PartialEq)]
pub struct Set {
    pub paths: Vec<Path>,
    pub width: f64,
}

/// The width of `text` lettered `height` mm high: its glyphs' outlines and the spacing between them.
pub fn width(text: &str, height: f64) -> Result<f64, Unset> {
    Ok(grid_width(text)? * height / HEIGHT)
}

/// The width in grid units.
fn grid_width(text: &str) -> Result<f64, Unset> {
    let mut sum = 0.0;
    for ch in text.chars() {
        sum += glyph(ch).ok_or(Unset::Char(ch))?.advance();
    }
    Ok(if text.is_empty() { 0.0 } else { sum - SPACING })
}

/// `text` lettered `height` mm high (a capital's outline, base to top), along `along`, with its up a quarter turn
/// counter-clockwise from it, standing on `at` as `anchor` says.
pub fn set(text: &str, height: f64, at: Point2, along: Dir2, anchor: Anchor) -> Result<Set, Unset> {
    if !(height.is_finite() && height > 0.0) {
        return Err(Unset::Height);
    }
    let grid = grid_width(text)?;
    let d = height / HEIGHT;
    let mut pen = -match anchor {
        Anchor::Start => 0.0,
        Anchor::Centre => grid / 2.0,
        Anchor::End => grid,
    };
    let mut paths = Vec::new();
    for g in text.chars().filter_map(glyph) {
        // The glyph's grid onto the sheet: scaled by d, turned to `along`, its origin `pen` grid units on from `at`.
        let by = (at + along * (pen * d)).to_vec();
        let onto = Motion::similar(d * along.x(), d * along.y(), by).map_err(Unset::Stroke)?;
        for path in g.paths() {
            paths.push(onto.path(&path, Tol::RESOLUTION).map_err(|r| Unset::Stroke(r.why))?);
        }
        pen += g.advance();
    }
    Ok(Set { paths, width: grid * d })
}

const fn to(x: f64, y: f64) -> Span {
    Span::Line { to: Point2::new(x, y) }
}

/// An arc about (cx, cy), counter-clockwise.
const fn ccw(cx: f64, cy: f64, x: f64, y: f64) -> Span {
    Span::Arc { center: Point2::new(cx, cy), to: Point2::new(x, y), ccw: true }
}

/// An arc about (cx, cy), clockwise.
const fn cw(cx: f64, cy: f64, x: f64, y: f64) -> Span {
    Span::Arc { center: Point2::new(cx, cy), to: Point2::new(x, y), ccw: false }
}

macro_rules! glyph {
    ($ch:literal, $k:literal $(; ($x:literal, $y:literal) $($span:expr),+)*) => {
        Glyph { ch: $ch, width: $k, strokes: &[$(Stroke { start: Point2::new($x, $y), spans: &[$($span),+] }),*] }
    };
}

/// Small letters, the marks of plain writing and ² and ³ are here for labels. Letters with accents are not yet.
///
/// Digits are 6 wide, their bowls arcs of radius 2.5 about x = 3; the upper bowls of 3, 8 and R are 2, as the
/// standard's B. A dot is a circle of radius 0.5, so its outline is a disc 2 across.
static TABLE: &[Glyph] = &[
    glyph!(' ', 2.0),
    glyph!('!', 2.0; (1.0, 9.5) to(1.0, 4.0); (0.5, 1.0) ccw(1.0, 1.0, 1.5, 1.0), ccw(1.0, 1.0, 0.5, 1.0)),
    glyph!('"', 3.0; (0.5, 9.5) to(0.5, 6.5); (2.5, 9.5) to(2.5, 6.5)),
    glyph!('#', 7.0; (2.0, 1.5) to(2.0, 8.5); (5.0, 1.5) to(5.0, 8.5); (0.5, 3.5) to(6.5, 3.5); (0.5, 6.5) to(6.5, 6.5)),
    glyph!('%', 8.0; (1.0, 0.5) to(7.0, 9.5); (0.5, 8.25) ccw(1.75, 8.25, 3.0, 8.25), ccw(1.75, 8.25, 0.5, 8.25); (5.0, 1.75) ccw(6.25, 1.75, 7.5, 1.75), ccw(6.25, 1.75, 5.0, 1.75)),
    glyph!('&', 7.0; (6.5, 0.5) to(1.0, 7.5), cw(3.0, 7.5, 5.0, 7.5), to(1.0, 4.5), ccw(3.0, 3.0, 5.5, 3.0), to(6.0, 4.5)),
    glyph!('\'', 1.0; (0.5, 9.5) to(0.5, 6.5)),
    glyph!('(', 3.0; (2.5, 9.5) ccw(6.5625, 5.0, 2.5, 0.5)),
    glyph!(')', 3.0; (0.5, 9.5) cw(-3.5625, 5.0, 0.5, 0.5)),
    glyph!('+', 6.0; (0.5, 5.0) to(5.5, 5.0); (3.0, 2.5) to(3.0, 7.5)),
    glyph!(',', 2.0; (0.5, 1.0) ccw(1.0, 1.0, 1.5, 1.0), ccw(1.0, 1.0, 0.5, 1.0); (1.5, 1.0) to(0.5, -1.5)),
    glyph!('-', 5.0; (0.5, 5.0) to(4.5, 5.0)),
    glyph!('.', 2.0; (0.5, 1.0) ccw(1.0, 1.0, 1.5, 1.0), ccw(1.0, 1.0, 0.5, 1.0)),
    glyph!('/', 5.0; (0.5, 0.5) to(4.5, 9.5)),
    glyph!('0', 6.0; (0.5, 7.0) cw(3.0, 7.0, 5.5, 7.0), to(5.5, 3.0), cw(3.0, 3.0, 0.5, 3.0), to(0.5, 7.0)),
    glyph!('1', 4.0; (0.5, 6.5) to(3.5, 9.5), to(3.5, 0.5)),
    glyph!('2', 6.0; (0.5, 7.0) cw(3.0, 7.0, 5.0, 5.5), to(0.5, 0.5), to(5.5, 0.5)),
    glyph!('3', 5.5; (0.5, 7.5) cw(2.5, 7.5, 2.5, 5.5), cw(2.5, 3.0, 0.5, 1.5)),
    glyph!('4', 6.0; (5.5, 3.0) to(0.5, 3.0), to(4.5, 9.5), to(4.5, 0.5)),
    glyph!('5', 5.5; (5.0, 9.5) to(0.5, 9.5), to(0.5, 4.5), cw(2.5, 3.0, 0.5, 1.5)),
    glyph!('6', 6.0;
        (5.0, 8.5) ccw(3.0, 7.0, 0.5, 7.0), to(0.5, 3.0), ccw(3.0, 3.0, 5.5, 3.0), ccw(3.0, 3.0, 0.5, 3.0)),
    glyph!('7', 6.0; (0.5, 9.5) to(5.5, 9.5), to(2.0, 0.5)),
    glyph!('8', 6.0;
        (3.0, 5.5) ccw(3.0, 7.5, 3.0, 9.5), ccw(3.0, 7.5, 3.0, 5.5);
        (3.0, 5.5) cw(3.0, 3.0, 3.0, 0.5), cw(3.0, 3.0, 3.0, 5.5)),
    glyph!('9', 6.0;
        (1.0, 1.5) ccw(3.0, 3.0, 5.5, 3.0), to(5.5, 7.0), ccw(3.0, 7.0, 0.5, 7.0), ccw(3.0, 7.0, 5.5, 7.0)),
    glyph!(':', 2.0; (0.5, 1.0) ccw(1.0, 1.0, 1.5, 1.0), ccw(1.0, 1.0, 0.5, 1.0); (0.5, 5.5) ccw(1.0, 5.5, 1.5, 5.5), ccw(1.0, 5.5, 0.5, 5.5)),
    glyph!(';', 2.0; (0.5, 1.0) ccw(1.0, 1.0, 1.5, 1.0), ccw(1.0, 1.0, 0.5, 1.0); (1.5, 1.0) to(0.5, -1.5); (0.5, 5.5) ccw(1.0, 5.5, 1.5, 5.5), ccw(1.0, 5.5, 0.5, 5.5)),
    glyph!('=', 6.0; (0.5, 3.5) to(5.5, 3.5); (0.5, 6.5) to(5.5, 6.5)),
    glyph!('?', 5.0; (0.5, 7.5) cw(2.5, 7.5, 2.5, 5.5), to(2.5, 4.0); (2.0, 1.0) ccw(2.5, 1.0, 3.0, 1.0), ccw(2.5, 1.0, 2.0, 1.0)),
    // The capitals. B and W are the standard's own (13.1); the rest share its strokes: bowls of 2d and 2.5d about
    // the half grid, stems on the outline's inner edge, bars at mid-height.
    glyph!('A', 6.0; (0.5, 0.5) to(3.0, 9.5), to(5.5, 0.5); (1.125, 2.75) to(4.875, 2.75)),
    glyph!('B', 6.0;
        (0.5, 0.5) to(0.5, 9.5), to(3.0, 9.5), cw(3.0, 7.5, 3.0, 5.5), cw(3.0, 3.0, 3.0, 0.5), to(0.5, 0.5);
        (0.5, 5.5) to(3.0, 5.5)),
    glyph!('C', 5.5; (5.0, 8.5) ccw(3.0, 7.0, 0.5, 7.0), to(0.5, 3.0), ccw(3.0, 3.0, 5.0, 1.5)),
    glyph!('D', 6.0;
        (0.5, 0.5) to(0.5, 9.5), to(3.0, 9.5), cw(3.0, 7.0, 5.5, 7.0), to(5.5, 3.0), cw(3.0, 3.0, 3.0, 0.5),
        to(0.5, 0.5)),
    glyph!('E', 5.0; (4.5, 9.5) to(0.5, 9.5), to(0.5, 0.5), to(4.5, 0.5); (0.5, 5.0) to(4.0, 5.0)),
    glyph!('F', 5.0; (4.5, 9.5) to(0.5, 9.5), to(0.5, 0.5); (0.5, 5.0) to(4.0, 5.0)),
    glyph!('G', 6.0;
        (5.0, 8.5) ccw(3.0, 7.0, 0.5, 7.0), to(0.5, 3.0), ccw(3.0, 3.0, 5.5, 3.0), to(5.5, 5.0), to(3.5, 5.0)),
    glyph!('H', 6.0; (0.5, 0.5) to(0.5, 9.5); (5.5, 0.5) to(5.5, 9.5); (0.5, 5.0) to(5.5, 5.0)),
    glyph!('I', 1.0; (0.5, 0.5) to(0.5, 9.5)),
    glyph!('J', 5.0; (4.5, 9.5) to(4.5, 2.5), cw(2.5, 2.5, 0.5, 2.5)),
    glyph!('K', 6.0; (0.5, 0.5) to(0.5, 9.5); (5.5, 9.5) to(0.5, 4.5); (2.5, 6.5) to(5.5, 0.5)),
    glyph!('L', 5.0; (0.5, 9.5) to(0.5, 0.5), to(4.5, 0.5)),
    glyph!('M', 7.0; (0.5, 0.5) to(0.5, 9.5), to(3.5, 3.5), to(6.5, 9.5), to(6.5, 0.5)),
    glyph!('N', 6.0; (0.5, 0.5) to(0.5, 9.5), to(5.5, 0.5), to(5.5, 9.5)),
    glyph!('O', 7.0; (0.5, 6.5) cw(3.5, 6.5, 6.5, 6.5), to(6.5, 3.5), cw(3.5, 3.5, 0.5, 3.5), to(0.5, 6.5)),
    glyph!('P', 5.5; (0.5, 0.5) to(0.5, 9.5), to(3.0, 9.5), cw(3.0, 7.5, 3.0, 5.5), to(0.5, 5.5)),
    glyph!('Q', 7.0;
        (0.5, 6.5) cw(3.5, 6.5, 6.5, 6.5), to(6.5, 3.5), cw(3.5, 3.5, 0.5, 3.5), to(0.5, 6.5);
        (4.5, 2.5) to(6.5, 0.5)),
    glyph!('R', 6.0;
        (0.5, 0.5) to(0.5, 9.5), to(3.0, 9.5), cw(3.0, 7.5, 3.0, 5.5), to(0.5, 5.5);
        (3.0, 5.5) to(5.5, 0.5)),
    glyph!('S', 5.5; (4.5, 7.5) ccw(2.5, 7.5, 2.5, 5.5), cw(2.5, 3.0, 0.5, 1.5)),
    glyph!('T', 6.0; (0.5, 9.5) to(5.5, 9.5); (3.0, 9.5) to(3.0, 0.5)),
    glyph!('U', 6.0; (0.5, 9.5) to(0.5, 3.0), ccw(3.0, 3.0, 5.5, 3.0), to(5.5, 9.5)),
    glyph!('V', 6.0; (0.5, 9.5) to(3.0, 0.5), to(5.5, 9.5)),
    glyph!('W', 9.0; (0.5, 9.5) to(2.5, 0.5), to(4.5, 6.5), to(6.5, 0.5), to(8.5, 9.5)),
    glyph!('X', 6.0; (0.5, 0.5) to(5.5, 9.5); (0.5, 9.5) to(5.5, 0.5)),
    glyph!('Y', 6.0; (0.5, 9.5) to(3.0, 5.0), to(5.5, 9.5); (3.0, 5.0) to(3.0, 0.5)),
    glyph!('Z', 6.0; (0.5, 9.5) to(5.5, 9.5), to(0.5, 0.5), to(5.5, 0.5)),
    // The small letters, 7 high with tails 3 below the base: bowls of 2.5d with a short straight side, an l with a
    // foot, so it is no I.
    glyph!('a', 6.0; (5.5, 6.5) to(5.5, 0.5); (5.5, 4.0) ccw(3.0, 4.0, 0.5, 4.0), to(0.5, 3.0), ccw(3.0, 3.0, 5.5, 3.0)),
    glyph!('b', 6.0; (0.5, 9.5) to(0.5, 0.5); (0.5, 4.0) cw(3.0, 4.0, 5.5, 4.0), to(5.5, 3.0), cw(3.0, 3.0, 0.5, 3.0)),
    glyph!('c', 5.5; (5.0, 5.5) ccw(3.0, 4.0, 0.5, 4.0), to(0.5, 3.0), ccw(3.0, 3.0, 5.0, 1.5)),
    glyph!('d', 6.0; (5.5, 9.5) to(5.5, 0.5); (5.5, 4.0) ccw(3.0, 4.0, 0.5, 4.0), to(0.5, 3.0), ccw(3.0, 3.0, 5.5, 3.0)),
    glyph!('e', 6.0; (0.5, 4.0) to(5.5, 4.0), ccw(3.0, 4.0, 0.5, 4.0), to(0.5, 3.0), ccw(3.0, 3.0, 5.0, 1.5)),
    glyph!('f', 4.0; (3.5, 9.5) ccw(3.5, 7.5, 1.5, 7.5), to(1.5, 0.5); (0.5, 6.5) to(3.5, 6.5)),
    glyph!('g', 6.0; (5.5, 6.5) to(5.5, -1.0), cw(4.0, -1.0, 4.0, -2.5), to(1.0, -2.5); (5.5, 4.0) ccw(3.0, 4.0, 0.5, 4.0), to(0.5, 3.0), ccw(3.0, 3.0, 5.5, 3.0)),
    glyph!('h', 6.0; (0.5, 9.5) to(0.5, 0.5); (0.5, 4.0) cw(3.0, 4.0, 5.5, 4.0), to(5.5, 0.5)),
    glyph!('i', 2.0; (1.0, 6.5) to(1.0, 0.5); (0.5, 9.0) ccw(1.0, 9.0, 1.5, 9.0), ccw(1.0, 9.0, 0.5, 9.0)),
    glyph!('j', 3.5; (2.5, 6.5) to(2.5, -1.0), cw(1.0, -1.0, 1.0, -2.5), to(0.5, -2.5); (2.0, 9.0) ccw(2.5, 9.0, 3.0, 9.0), ccw(2.5, 9.0, 2.0, 9.0)),
    glyph!('k', 5.5; (0.5, 9.5) to(0.5, 0.5); (4.5, 6.5) to(0.5, 2.5); (2.5, 4.5) to(5.0, 0.5)),
    glyph!('l', 2.5; (0.5, 9.5) to(0.5, 2.0), ccw(2.0, 2.0, 2.0, 0.5)),
    glyph!('m', 9.0; (0.5, 6.5) to(0.5, 0.5); (0.5, 4.5) cw(2.5, 4.5, 4.5, 4.5), to(4.5, 0.5); (4.5, 4.5) cw(6.5, 4.5, 8.5, 4.5), to(8.5, 0.5)),
    glyph!('n', 6.0; (0.5, 6.5) to(0.5, 0.5); (0.5, 4.0) cw(3.0, 4.0, 5.5, 4.0), to(5.5, 0.5)),
    glyph!('o', 6.0; (0.5, 4.0) cw(3.0, 4.0, 5.5, 4.0), to(5.5, 3.0), cw(3.0, 3.0, 0.5, 3.0), to(0.5, 4.0)),
    glyph!('p', 6.0; (0.5, 6.5) to(0.5, -2.5); (0.5, 4.0) cw(3.0, 4.0, 5.5, 4.0), to(5.5, 3.0), cw(3.0, 3.0, 0.5, 3.0)),
    glyph!('q', 6.0; (5.5, 6.5) to(5.5, -2.5); (5.5, 4.0) ccw(3.0, 4.0, 0.5, 4.0), to(0.5, 3.0), ccw(3.0, 3.0, 5.5, 3.0)),
    glyph!('r', 4.0; (0.5, 6.5) to(0.5, 0.5); (0.5, 4.5) cw(2.5, 4.5, 2.5, 6.5), to(3.5, 6.5)),
    glyph!('s', 5.0; (4.5, 6.5) to(2.0, 6.5), ccw(2.0, 5.0, 2.0, 3.5), to(3.0, 3.5), cw(3.0, 2.0, 3.0, 0.5), to(0.5, 0.5)),
    glyph!('t', 4.0; (1.5, 9.5) to(1.5, 2.0), ccw(3.0, 2.0, 3.0, 0.5), to(3.5, 0.5); (0.5, 6.5) to(3.5, 6.5)),
    glyph!('u', 6.0; (0.5, 6.5) to(0.5, 3.0), ccw(3.0, 3.0, 5.5, 3.0); (5.5, 6.5) to(5.5, 0.5)),
    glyph!('v', 6.0; (0.5, 6.5) to(3.0, 0.5), to(5.5, 6.5)),
    glyph!('w', 9.0; (0.5, 6.5) to(2.5, 0.5), to(4.5, 4.5), to(6.5, 0.5), to(8.5, 6.5)),
    glyph!('x', 6.0; (0.5, 0.5) to(5.5, 6.5); (0.5, 6.5) to(5.5, 0.5)),
    glyph!('y', 6.0; (0.5, 6.5) to(0.5, 3.0), ccw(3.0, 3.0, 5.5, 3.0); (5.5, 6.5) to(5.5, -1.0), cw(4.0, -1.0, 4.0, -2.5), to(1.0, -2.5)),
    glyph!('z', 5.5; (0.5, 6.5) to(5.0, 6.5), to(0.5, 0.5), to(5.0, 0.5)),
    glyph!('°', 4.0; (0.5, 8.0) ccw(2.0, 8.0, 3.5, 8.0), ccw(2.0, 8.0, 0.5, 8.0)),
    glyph!('±', 6.0; (0.5, 6.5) to(5.5, 6.5); (3.0, 4.0) to(3.0, 9.0); (0.5, 1.5) to(5.5, 1.5)),
    glyph!('²', 4.0; (0.5, 8.0) cw(2.0, 8.0, 3.5, 8.0), to(0.5, 5.0), to(3.5, 5.0)),
    glyph!('³', 3.75; (0.5, 9.5) to(2.0, 9.5), cw(2.0, 8.25, 2.0, 7.0), cw(2.0, 5.75, 2.0, 4.5), to(0.5, 4.5)),
    glyph!('×', 5.0; (0.5, 3.0) to(4.5, 7.0); (0.5, 7.0) to(4.5, 3.0)),
    glyph!('Ø', 7.0;
        (0.5, 5.0) ccw(3.5, 5.0, 6.5, 5.0), ccw(3.5, 5.0, 0.5, 5.0);
        (1.0, 0.5) to(6.0, 9.5)),
    // The thin space that groups thousands: no strokes, so a group gap is 4 where a glyph gap is 2.
    glyph!('\u{2009}', 0.0),
    glyph!('′', 2.0; (1.5, 9.5) to(0.5, 6.5)),
    glyph!('″', 5.0; (1.5, 9.5) to(0.5, 6.5); (4.5, 9.5) to(3.5, 6.5)),
];
