//! Fills: a solid wash or a hatch inside a closed boundary, with holes.
//!
//! A hatch is one or two families of parallel lines. Each family has a direction, a pitch, an optional dash pattern
//! and a shift along the line from one line to the next. Pitches are paper millimetres at the zoom the fill was
//! drawn at, so a hatch looks the same density on screen as when it was laid. Lines are anchored to the sheet
//! origin, not to the boundary, so neighbouring fills of one pattern line up.
//!
//! [`hatch`] clips the families to the boundary with the even-odd rule. It is the sketch's own light hatch; drawing
//! hatches with material tables, scales and pens are the material crate's job. Directions are fixed unit vectors
//! (0°, 45°, 90°, 135°), so no trigonometry runs and results match on every target.

use crate::V2;
use crate::json::names;
use crate::model::{Fill, Size};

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

    /// The pattern's line families; empty for a solid fill.
    pub fn families(self) -> Vec<Family> {
        let line = |dir, pitch| Family { dir, pitch_mm: pitch, dash_mm: Vec::new(), shift_mm: 0.0 };
        match self {
            Pattern::Solid => Vec::new(),
            Pattern::Lines45 => vec![line(D45, 2.0)],
            Pattern::Cross => vec![line(D45, 2.0), line(D135, 2.0)],
            Pattern::Lines0 => vec![line(D0, 2.0)],
            Pattern::Grid => vec![line(D0, 3.0), line(D90, 3.0)],
            Pattern::Dash45 => vec![Family { dash_mm: vec![2.0, -1.0], ..line(D45, 2.0) }],
            Pattern::Dots => vec![Family { dash_mm: vec![0.0, -1.5], shift_mm: 0.75, ..line(D0, 1.5) }],
        }
    }
}

const D0: V2 = V2::new(1.0, 0.0);
const D90: V2 = V2::new(0.0, 1.0);
const D45: V2 = V2::new(std::f64::consts::FRAC_1_SQRT_2, std::f64::consts::FRAC_1_SQRT_2);
const D135: V2 = V2::new(-std::f64::consts::FRAC_1_SQRT_2, std::f64::consts::FRAC_1_SQRT_2);

/// Parallel lines `pitch_mm` apart along `dir` (a unit vector, counter-clockwise from +x with y up).
#[derive(Clone, Debug, PartialEq)]
pub struct Family {
    pub dir: V2,
    pub pitch_mm: f64,
    /// Repeating dash pattern: positive draws, negative skips, zero is a dot. Empty draws solid lines.
    pub dash_mm: Vec<f64>,
    /// How far the dash pattern moves along the line from one line to the next.
    pub shift_mm: f64,
}

/// The size buttons pick the density: fine, normal or coarse.
pub fn density(size: Size) -> f64 {
    match size {
        Size::Fine => 0.6,
        Size::Medium => 1.0,
        Size::Bold => 1.5,
    }
}

/// One mark of a hatch, in sheet units before the item's placement.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mark {
    Dash(V2, V2),
    Dot(V2),
}

/// The boundary's rings: the outer one first, then the holes.
pub fn rings(fill: &Fill) -> impl Iterator<Item = &[V2]> {
    std::iter::once(fill.boundary.as_slice()).chain(fill.holes.iter().map(Vec::as_slice))
}

/// Sheet units per hatch millimetre for a fill drawn at `size`.
pub fn unit(fill: &Fill, size: Size) -> f64 {
    PX_PER_MM * fill.scale * density(size)
}

/// Whether `p` is inside the fill (even-odd over all rings).
pub fn contains(fill: &Fill, p: V2) -> bool {
    let mut inside = false;
    for ring in rings(fill) {
        for (i, a) in ring.iter().enumerate() {
            let b = ring[(i + 1) % ring.len()];
            if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
                inside = !inside;
            }
        }
    }
    inside
}

/// The fill's area (outer ring less holes; rings may wind either way).
pub fn area(fill: &Fill) -> f64 {
    let ring_area = |r: &[V2]| {
        let s: f64 = (0..r.len()).map(|i| r[i].cross(r[(i + 1) % r.len()])).sum();
        (s / 2.0).abs()
    };
    let mut rs = rings(fill);
    let outer = rs.next().map(ring_area).unwrap_or(0.0);
    outer - rs.map(ring_area).sum::<f64>()
}

/// How many lines a family needs across the fill's bounds; `None` for an empty boundary.
pub fn line_count(fill: &Fill, size: Size, family: &Family) -> Option<f64> {
    let n = family.dir.perp();
    let (lo, hi) = span(fill.boundary.iter().map(|p| p.dot(n)))?;
    Some((hi - lo) / (family.pitch_mm * unit(fill, size)))
}

fn span(values: impl Iterator<Item = f64>) -> Option<(f64, f64)> {
    values.fold(None, |acc, v| match acc {
        None => Some((v, v)),
        Some((lo, hi)) => Some((lo.min(v), hi.max(v))),
    })
}

/// The hatch marks inside the fill, family by family, line by line, along each line. Empty for a solid fill or one
/// too fine for its size (see [`MAX_LINES`]).
pub fn hatch(fill: &Fill, size: Size) -> Vec<Mark> {
    let u = unit(fill, size);
    let mut out = Vec::new();
    for f in fill.pattern.families() {
        match line_count(fill, size, &f) {
            Some(c) if c <= MAX_LINES => family_marks(fill, &f, u, &mut out),
            _ => {}
        }
    }
    out
}

fn family_marks(fill: &Fill, f: &Family, u: f64, out: &mut Vec<Mark>) {
    let (d, n) = (f.dir, f.dir.perp());
    let pitch = f.pitch_mm * u;
    let Some((lo, hi)) = span(fill.boundary.iter().map(|p| p.dot(n))) else { return };
    let period: f64 = f.dash_mm.iter().map(|x| x.abs()).sum::<f64>() * u;
    // Marks shorter than this are rounding slivers where a dash meets the boundary.
    let sliver = pitch * 1e-9;
    let mut cuts: Vec<f64> = Vec::new();
    for i in (lo / pitch).ceil() as i64..=(hi / pitch).floor() as i64 {
        let c = i as f64 * pitch;
        // Where the line n·p = c crosses each edge, as a distance along d. Half-open in n so a vertex on the line
        // counts once.
        cuts.clear();
        for ring in rings(fill) {
            for (j, a) in ring.iter().enumerate() {
                let b = ring[(j + 1) % ring.len()];
                let (na, nb) = (a.dot(n), b.dot(n));
                if (na <= c) != (nb <= c) {
                    let t = (c - na) / (nb - na);
                    cuts.push(a.lerp(b, t).dot(d));
                }
            }
        }
        cuts.sort_by(f64::total_cmp);
        let origin = n.scale(c);
        let at = |s: f64| origin.plus(d.scale(s));
        for pair in cuts.chunks_exact(2) {
            let (s0, s1) = (pair[0], pair[1]);
            if s1 - s0 <= sliver {
                continue;
            }
            if f.dash_mm.is_empty() || period <= 0.0 {
                out.push(Mark::Dash(at(s0), at(s1)));
                continue;
            }
            // The dash pattern is anchored at the sheet origin, moved by the shift on each line.
            let phase = i as f64 * f.shift_mm * u;
            let mut s = ((s0 - phase) / period).floor() * period + phase;
            'line: while s < s1 {
                for &x in &f.dash_mm {
                    let len = x.abs() * u;
                    if s >= s1 {
                        break 'line;
                    }
                    if x > 0.0 {
                        let (a, b) = (s.max(s0), (s + len).min(s1));
                        if b - a > sliver {
                            out.push(Mark::Dash(at(a), at(b)));
                        }
                    } else if x == 0.0 && s >= s0 {
                        out.push(Mark::Dot(at(s)));
                    }
                    s += len;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Fill;

    fn square(w: f64) -> Vec<V2> {
        vec![V2::new(0.0, 0.0), V2::new(w, 0.0), V2::new(w, w), V2::new(0.0, w)]
    }

    #[test]
    fn horizontal_lines_in_a_square() {
        // scale chosen so a hatch millimetre is one sheet unit.
        let fill = Fill { pattern: Pattern::Lines0, boundary: square(9.5), holes: Vec::new(), scale: 1.0 / PX_PER_MM };
        let marks = hatch(&fill, Size::Medium);
        // Lines at y = 0, 2, 4, 6, 8.
        assert_eq!(marks.len(), 5);
        for m in marks {
            let Mark::Dash(a, b) = m else { panic!("solid lines only") };
            assert_eq!((a.x, b.x), (0.0, 9.5));
        }
    }

    #[test]
    fn a_hole_splits_lines() {
        let hole = vec![V2::new(3.0, 3.0), V2::new(7.0, 3.0), V2::new(7.0, 7.0), V2::new(3.0, 7.0)];
        let fill = Fill { pattern: Pattern::Lines0, boundary: square(9.5), holes: vec![hole], scale: 1.0 / PX_PER_MM };
        // y = 4 and 6 cross the hole and split in two.
        assert_eq!(hatch(&fill, Size::Medium).len(), 7);
        assert_eq!(area(&fill), 9.5 * 9.5 - 16.0);
        assert!(!contains(&fill, V2::new(5.0, 5.0)) && contains(&fill, V2::new(1.0, 5.0)));
    }
}
