//! Hatches: one or two families of lines, or a solid tone, inside a closed boundary with holes.
//!
//! A line pattern is one or two families of parallel lines. Each family has a direction, a pitch, an optional dash pattern
//! and a shift along the line from one line to the next. Pitches are paper millimetres at the zoom the hatch was
//! drawn at, so a hatch looks the same density on screen as when it was laid. Lines are anchored to the sheet
//! origin, not to the boundary, so neighbouring hatches of one pattern line up.
//!
//! The patterns are the sketch's own light hatch; drawing hatches with material tables, scales and pens are the
//! material crate's job. Both are clipped by the material crate's one exact clip ([`ludwig_material::hatch`]),
//! even-odd, so results match on every target.

use crate::json::names;
use crate::model::{Hatch, Size};
use crate::{Dir2, Point2};
use ludwig_material::hatch::{self as clip, Placement, Ring};
use ludwig_material::pattern::{self as lines, Family, Space, Units};
use ludwig_math::area::{even_odd, polygon_area};

/// CSS pixels per millimetre: the screen unit a fill's `scale` is measured in.
pub const PX_PER_MM: f64 = 96.0 / 25.4;
/// A fill whose hatch would need more lines than this per family is refused.
pub const MAX_LINES: f64 = 20_000.0;

/// The basic catalogue.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Pattern {
    Solid,
    /// Diagonal lines at 45°, 2 mm.
    Lines45,
    /// Crossed diagonals at 45° and 135°, 2 mm.
    Cross,
    /// Horizontal lines, 2 mm.
    Lines0,
    /// Horizontal and vertical lines, 3 mm.
    Grid,
    /// Diagonal dashes 2 mm on, 1 mm off, 2 mm apart.
    Dash45,
    /// Dots on a 1.5 mm staggered grid.
    Dots,
}

names!(Pattern {
    Solid: "solid",
    Lines45: "lines45",
    Cross: "cross",
    Lines0: "lines0",
    Grid: "grid",
    Dash45: "dash45",
    Dots: "dots",
});

impl Pattern {
    pub const ALL: [Pattern; 7] = [
        Pattern::Solid,
        Pattern::Lines45,
        Pattern::Cross,
        Pattern::Lines0,
        Pattern::Grid,
        Pattern::Dash45,
        Pattern::Dots,
    ];

    /// The pattern's line families, in hatch millimetres; empty for a solid fill.
    pub fn families(self) -> Vec<Family> {
        let line = Family::line;
        match self {
            Pattern::Solid => Vec::new(),
            Pattern::Lines45 => vec![line(45.0, 2.0)],
            Pattern::Cross => vec![line(45.0, 2.0), line(135.0, 2.0)],
            Pattern::Lines0 => vec![line(0.0, 2.0)],
            Pattern::Grid => vec![line(0.0, 3.0), line(90.0, 3.0)],
            Pattern::Dash45 => vec![Family { dashes: vec![2.0, -1.0], ..line(45.0, 2.0) }],
            Pattern::Dots => vec![Family { dashes: vec![0.0, -1.5], shift: 0.75, ..line(0.0, 1.5) }],
        }
    }

    /// The pattern as the clip takes it: millimetres that grow with the zoom it was laid at.
    fn lines(self) -> lines::Pattern {
        let (name, description) = (String::new(), String::new());
        lines::Pattern { name, description, units: Units::Mm, space: Space::Drafting, families: self.families() }
    }
}

/// The size sets the density: a fine size hatches closer, a bold one wider, held between a quarter and four.
pub fn density(size: Size) -> f64 {
    size.through(0.6, 1.0, 1.5).clamp(0.25, 4.0)
}

/// One mark of a hatch, in sheet units before the item's placement.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mark {
    Dash(Point2, Point2),
    Dot(Point2),
}

/// The boundary's rings: the outer one first, then the holes.
pub fn rings(hatch: &Hatch) -> impl Iterator<Item = &[Point2]> {
    std::iter::once(hatch.boundary.as_slice()).chain(hatch.holes.iter().map(Vec::as_slice))
}

/// Sheet units per hatch millimetre for a fill drawn at `size`.
pub fn unit(hatch: &Hatch, size: Size) -> f64 {
    PX_PER_MM * hatch.scale * density(size)
}

/// Whether `p` is inside the fill (even-odd over all rings).
pub fn contains(hatch: &Hatch, p: Point2) -> bool {
    even_odd(rings(hatch), p)
}

/// The fill's area (outer ring less holes; rings may wind either way).
pub fn area(hatch: &Hatch) -> f64 {
    let ring_area = |r: &[Point2]| polygon_area(r).abs();
    let mut rs = rings(hatch);
    let outer = rs.next().map(ring_area).unwrap_or(0.0);
    outer - rs.map(ring_area).sum::<f64>()
}

/// How many lines a family needs across the fill's bounds; `None` for an empty boundary.
pub fn line_count(hatch: &Hatch, size: Size, family: &Family) -> Option<f64> {
    let n = family.dir()?.perp();
    let (lo, hi) = span(hatch.boundary.iter().map(|p| along(*p, n)))?;
    Some((hi - lo) / (family.pitch * unit(hatch, size)).abs())
}

/// How far `p` lies along `d` from the sheet origin.
fn along(p: Point2, d: Dir2) -> f64 {
    p.to_vec().dot(d.vec())
}

fn span(values: impl Iterator<Item = f64>) -> Option<(f64, f64)> {
    values.fold(None, |acc, v| match acc {
        None => Some((v, v)),
        Some((lo, hi)) => Some((lo.min(v), hi.max(v))),
    })
}

/// The hatch marks inside the fill, family by family, line by line, along each line. Empty for a solid fill or one
/// too fine for its size (see [`MAX_LINES`]); lines are anchored to the sheet origin.
pub fn marks(hatch: &Hatch, size: Size) -> Vec<Mark> {
    let place = Placement { mm_per_unit: unit(hatch, size), origin: Point2::ORIGIN };
    let mut pattern = hatch.pattern.lines();
    pattern.families.retain(|f| line_count(hatch, size, f).is_some_and(|c| c <= MAX_LINES));
    let rings: Vec<Ring> = rings(hatch).map(Ring::lines).collect();
    let marks = clip::hatch_rings(&pattern, &rings, &place).unwrap_or_default();
    marks
        .into_iter()
        .map(|m| match m {
            clip::Mark::Dash { a, b, .. } => Mark::Dash(a, b),
            clip::Mark::Dot { at, .. } => Mark::Dot(at),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Hatch;

    fn square(w: f64) -> Vec<Point2> {
        vec![Point2::new(0.0, 0.0), Point2::new(w, 0.0), Point2::new(w, w), Point2::new(0.0, w)]
    }

    #[test]
    fn horizontal_lines_in_a_square() {
        // scale chosen so a hatch millimetre is one sheet unit.
        let hatch =
            Hatch { pattern: Pattern::Lines0, boundary: square(9.5), holes: Vec::new(), scale: 1.0 / PX_PER_MM };
        let marks = marks(&hatch, Size::MEDIUM);
        // Lines at y = 0, 2, 4, 6, 8.
        assert_eq!(marks.len(), 5);
        for m in marks {
            let Mark::Dash(a, b) = m else { panic!("solid lines only") };
            assert_eq!((a.x, b.x), (0.0, 9.5));
        }
    }

    #[test]
    fn the_size_sets_the_density_as_the_three_sizes_did_and_on_past_them() {
        assert_eq!([Size::FINE, Size::MEDIUM, Size::BOLD].map(density), [0.6, 1.0, 1.5]);
        let ladder = Size::LADDER.map(density);
        assert!(ladder.windows(2).all(|w| w[0] <= w[1]), "never coarser for a finer size");
        assert_eq!((ladder[0], ladder[28]), (0.25, 4.0), "held at the ends");
    }

    #[test]
    fn a_hole_splits_lines() {
        let hole = vec![Point2::new(3.0, 3.0), Point2::new(7.0, 3.0), Point2::new(7.0, 7.0), Point2::new(3.0, 7.0)];
        let hatch =
            Hatch { pattern: Pattern::Lines0, boundary: square(9.5), holes: vec![hole], scale: 1.0 / PX_PER_MM };
        // y = 4 and 6 cross the hole and split in two.
        assert_eq!(marks(&hatch, Size::MEDIUM).len(), 7);
        assert_eq!(area(&hatch), 9.5 * 9.5 - 16.0);
        assert!(!contains(&hatch, Point2::new(5.0, 5.0)) && contains(&hatch, Point2::new(1.0, 5.0)));
    }
}
