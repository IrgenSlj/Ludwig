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

mod table;

use crate::curve::Refusal;
use crate::path::Path;
use crate::place::Motion;
use ludwig_math::tol::Tol;
use ludwig_math::vec::{Dir2, Point2};
use table::{AFTER_TONOS, ALIKE, Glyph, MARKED, MARKS, TABLE};

/// The line width d, the grid's pitch.
pub const LINE: f64 = 1.0;
/// The lettering height h, the outline of a capital.
pub const HEIGHT: f64 = 10.0;
/// The space between two glyphs' outlines.
pub const SPACING: f64 = 2.0;

/// A character as it is set: a glyph with the marks over, under or before it. It is made from the table's strokes, so
/// an accented letter is its letter's own.
#[derive(Clone, Copy, Debug)]
pub struct Letter {
    pub ch: char,
    /// The width `k` of the outline of all its parts.
    pub width: f64,
    /// Its glyphs, each with where its origin lies.
    parts: [Option<(&'static Glyph, Point2)>; 2],
}

impl Letter {
    /// From one letter's start to the next's.
    pub fn advance(&self) -> f64 {
        self.width + SPACING
    }

    /// The strokes as paths, in d.
    pub fn paths(&self) -> Vec<Path> {
        let of = |(glyph, at): (&'static Glyph, Point2)| {
            let there = Motion::similar(1.0, 0.0, at.to_vec()).expect("a part lies in its letter");
            glyph.strokes.iter().map(move |s| {
                let path = Path::new(s.start(), &s.spans(), Tol::RESOLUTION).expect("every stroke is tested");
                there.path(&path, Tol::RESOLUTION).expect("every stroke is tested")
            })
        };
        self.parts.into_iter().flatten().flat_map(of).collect()
    }
}

/// How the lettering draws `ch`, if it can.
pub fn glyph(ch: char) -> Option<Letter> {
    let own = |ch| TABLE.iter().find(|g| g.ch == ch);
    let alone = |g: &'static Glyph| Letter { ch, width: g.width, parts: [Some((g, Point2::ORIGIN)), None] };
    if let Some(g) = own(ch) {
        return Some(alone(g));
    }
    if let Some(like) = paired(ALIKE.0, ALIKE.1, ch) {
        return own(like).map(alone);
    }
    if let Some(after) = paired(AFTER_TONOS.0, AFTER_TONOS.1, ch) {
        // The capital's outline a line width from the accent's: nearer than two letters.
        let (tonos, base) = (own('\u{384}')?, own(after)?);
        let at = Point2::new(tonos.width + LINE, 0.0);
        return Some(Letter { ch, width: at.x + base.width, parts: [Some((tonos, Point2::ORIGIN)), Some((base, at))] });
    }
    MARKED.iter().find_map(|(letters, bases, mark, high)| {
        let base = own(paired(letters, bases, ch)?)?;
        let mark = MARKS.iter().find(|m| m.ch == *mark)?;
        // Centred on each other; the wider one gives the width.
        let width = base.width.max(mark.width);
        let base_at = Point2::new((width - base.width) / 2.0, 0.0);
        Some(Letter { ch, width, parts: [Some((base, base_at)), Some((mark, Point2::new(width / 2.0, *high)))] })
    })
}

/// The character of `to` in the place that `ch` has in `from`.
fn paired(from: &str, to: &str, ch: char) -> Option<char> {
    from.chars().zip(to.chars()).find(|(f, _)| *f == ch).map(|(_, t)| t)
}

/// Every letter it can draw, those with strokes of their own first.
pub fn table() -> impl Iterator<Item = Letter> {
    let marked = MARKED.iter().flat_map(|m| m.0.chars());
    let others = AFTER_TONOS.0.chars().chain(marked).chain(ALIKE.0.chars());
    TABLE.iter().map(|g| g.ch).chain(others).filter_map(glyph)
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
