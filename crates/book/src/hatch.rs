//! Hatches: one or two families of lines, or a solid tone, inside a closed boundary with holes.
//!
//! A line pattern is one or two families of parallel lines. Each family has a direction, a pitch, an optional dash pattern
//! and a shift along the line from one line to the next. Pitches are paper millimetres at the zoom the hatch was
//! drawn at, so a hatch looks the same density on screen as when it was laid. Lines are anchored to the sheet
//! origin, not to the boundary, so neighbouring hatches of one pattern line up.
//!
//! The patterns are the sketch's own light hatch. A section fill carries its material's families as drafting laid
//! them, in pattern units with the sheet units per pattern unit fixed then, and its rings may bend into arcs (D8).
//! Both are clipped by the material crate's one exact clip ([`ludwig_material::hatch`]), even-odd, so results match
//! on every target; area and the inside test take the arcs exactly, drawing and picking take short chords.

use crate::json::names;
use crate::model::{Fill, Hatch, Section, Size, Span};
use crate::{Dir2, Point2, Vec2};
use ludwig_material::catalogue::{Density, Material};
use ludwig_material::hatch::{self as clip, Placement, Ring};
use ludwig_material::pattern::{self as lines, Family, Space, Units};
use ludwig_math::area::{arc_sweep, even_odd, loop_extent, loop_moments, loop_winding, polygon_area};
use ludwig_math::free::Free;
use ludwig_math::num::{cos, sin};
use ludwig_math::tol::Tol;
use ludwig_plane::path::{self, Path};

/// The screen unit a fill's `scale` is measured in.
pub use crate::view::CSS_PX_PER_MM as PX_PER_MM;
/// A fill whose hatch would need more lines than this per family is refused.
pub const MAX_LINES: f64 = 20_000.0;
/// A fill whose hatch would lay more marks than this in all is refused, and painted as its outline alone: the
/// pattern no longer reads at that size, and its marks would cost every frame that shows them.
pub const MAX_MARKS: f64 = 100_000.0;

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

/// `material` in the face these closed paths bound, the outer one first. `scale` is sheet units per screen pixel and `paper`
/// the printed mm to a sheet unit; the lines are as far apart there as suits a face of `area` sheet units squared.
pub fn section(material: Material, loops: &[Path], area: f64, scale: f64, paper: f64) -> Hatch {
    let pattern = material.pattern();
    let density = Density::for_area(area * paper * paper).factor(&pattern);
    // Drafting patterns are paper millimetres: at 1:1 on paper, the placement gives paper mm per pattern unit.
    let unit = Placement::of(&pattern, 1.0, density).mm_per_unit / paper;
    let mut rings = Vec::with_capacity(loops.len());
    let mut spans = Vec::with_capacity(loops.len());
    for path in loops {
        let (mut ring, mut bends, mut at) = (Vec::new(), Vec::new(), path.start());
        for s in path.spans() {
            ring.push(at);
            bends.push(match s {
                path::Span::Line { .. } => Span::Line,
                path::Span::Arc { center, ccw, .. } => Span::Arc { center, ccw },
                path::Span::Free { way, .. } => Span::Free { way },
            });
            at = s.to();
        }
        rings.push(ring);
        spans.push(bends);
    }
    // Straight rings keep no spans, as a light hatch's.
    if spans.iter().flatten().all(|s| *s == Span::Line) {
        spans.clear();
    }
    let boundary = if rings.is_empty() { Vec::new() } else { rings.remove(0) };
    let fill = Fill::Section(Section { material: pattern.name, families: pattern.families, unit });
    Hatch { fill, boundary, holes: rings, spans, scale }
}

/// The rings with the spans that bend their edges, as the clip takes them: the outer one first, then the holes.
pub fn loops(hatch: &Hatch) -> Vec<Ring<'_>> {
    let mut out = Vec::with_capacity(1 + hatch.holes.len());
    for (i, vertices) in [&hatch.boundary].into_iter().chain(&hatch.holes).enumerate() {
        out.push(Ring { vertices, spans: hatch.spans.get(i).map(Vec::as_slice) });
    }
    out
}

/// Sheet units per pattern unit: a light pattern's millimetres grow with the zoom it was laid at and with the size's
/// density; a section's span was set when it was laid.
pub fn unit(hatch: &Hatch, size: Size) -> f64 {
    match &hatch.fill {
        Fill::Pattern(_) => PX_PER_MM * hatch.scale * density(size),
        Fill::Section(s) => s.unit,
        Fill::Paper(_) | Fill::Screen(_) | Fill::Tape(_) => PX_PER_MM * hatch.scale,
    }
}

/// The fill's line families in pattern units; none for a solid fill and for paper.
pub fn families(hatch: &Hatch) -> Vec<Family> {
    match &hatch.fill {
        Fill::Pattern(p) => p.families(),
        Fill::Section(s) => s.families.clone(),
        Fill::Paper(_) | Fill::Screen(_) | Fill::Tape(_) => Vec::new(),
    }
}

/// Whether `p` is inside the fill (even-odd over all rings).
pub fn contains(hatch: &Hatch, p: Point2) -> bool {
    let mut odd = false;
    for r in loops(hatch) {
        odd ^= match r.spans {
            None => even_odd([r.vertices], p),
            Some(s) => loop_winding(r.vertices, s, p) != 0,
        };
    }
    odd
}

/// The fill's area, its arcs exact: the outer ring less the holes, which may wind either way. Not a number when the
/// spans do not fit the rings.
pub fn area(hatch: &Hatch) -> f64 {
    let mut total = 0.0;
    for (i, r) in loops(hatch).iter().enumerate() {
        let a = match r.spans {
            None => polygon_area(r.vertices).abs(),
            Some(s) => loop_moments(r.vertices, s, Tol::RESOLUTION).map_or(f64::NAN, |m| m.area.abs()),
        };
        total += if i == 0 { a } else { -a };
    }
    total
}

/// Why a hatch cannot be kept at `size`, or `None`. A section's families come from a file or a call, so each is
/// checked, and none may need more dash periods along its lines than [`MAX_LINES`]; no hatch may lay more than
/// [`MAX_MARKS`].
pub fn fault(hatch: &Hatch, size: Size) -> Option<&'static str> {
    let bent = !hatch.spans.is_empty();
    if bent && hatch.spans.len() != 1 + hatch.holes.len() {
        return Some("a hatch needs one span for each edge of each ring");
    }
    // Two points close a ring only with arcs between them.
    let least = if bent { 2 } else { 3 };
    for r in loops(hatch) {
        if r.vertices.len() < least || !r.vertices.iter().all(|p| p.is_finite()) {
            return Some("every hatch ring needs three finite points, or two with arcs");
        }
        if r.spans.is_some_and(|s| s.len() != r.vertices.len()) {
            return Some("a hatch needs one span for each edge of each ring");
        }
    }
    if area(hatch).partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater) {
        return Some("a hatch must enclose an area, each arc's ends on its circle");
    }
    if let Fill::Paper(cut) = &hatch.fill {
        return crate::collage::fault(hatch, cut);
    }
    if let Fill::Tape(_) = &hatch.fill {
        return crate::tape::fault(hatch);
    }
    if let Fill::Screen(pulled) = &hatch.fill {
        return crate::screen::fault(pulled);
    }
    let families = families(hatch);
    if let Fill::Section(s) = &hatch.fill {
        let long =
            |f: &Family| !f.dashes.is_empty() && line_count(hatch, size, &periods(f)).is_none_or(|c| c > MAX_LINES);
        if !(s.unit.is_finite() && s.unit > 0.0) || families.iter().any(|f| f.check().is_err() || long(f)) {
            return Some("a section needs a positive unit and finite families with a length");
        }
    }
    let fine = |f: &Family| line_count(hatch, size, f).is_none_or(|c| c > MAX_LINES);
    if families.iter().any(fine) || mark_count(hatch, size, &families).is_none_or(|n| n > MAX_MARKS) {
        return Some("the hatch is too fine for its size");
    }
    None
}

/// How many lines a family needs across the fill's bounds; `None` for an empty boundary.
pub fn line_count(hatch: &Hatch, size: Size, family: &Family) -> Option<f64> {
    let d = family.dir()?;
    let (lo, hi) = match hatch.spans.first() {
        Some(s) => loop_extent(&hatch.boundary, s, d)?,
        None => span(hatch.boundary.iter().map(|p| along(*p, d.perp())))?,
    };
    Some((hi - lo) / (family.pitch * unit(hatch, size)).abs())
}

/// The dash periods along a family's lines, as the lines of a family across them.
fn periods(f: &Family) -> Family {
    Family { angle_deg: f.angle_deg + 90.0, pitch: f.period(), ..f.clone() }
}

/// About how many marks `families` lay in the fill: a solid family one per line; a dashed one the marks of a period
/// for each period the fill's area holds, and one more period's for each line's ends. `None` for an empty boundary.
fn mark_count(hatch: &Hatch, size: Size, families: &[Family]) -> Option<f64> {
    let u = unit(hatch, size);
    families.iter().try_fold(0.0, |n, f| {
        let lines = line_count(hatch, size, f)?;
        if f.dashes.is_empty() {
            return Some(n + lines);
        }
        let per_period = f.dashes.iter().filter(|d| **d >= 0.0).count() as f64;
        let cells = area(hatch).abs() / (f.pitch * f.period() * u * u).abs();
        Some(n + (cells + lines) * per_period)
    })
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

/// The hatch marks inside the fill, family by family, line by line, along each line, each dash ending on the
/// boundary's lines and arcs. Empty for a solid fill; a family too fine for its size is left out (see
/// [`MAX_LINES`]), and all of them past [`MAX_MARKS`]. Lines are anchored to the sheet origin, so neighbouring
/// hatches of one pattern line up.
pub fn marks(hatch: &Hatch, size: Size) -> Vec<Mark> {
    let place = Placement { mm_per_unit: unit(hatch, size), origin: Point2::ORIGIN };
    let mut families = families(hatch);
    families.retain(|f| line_count(hatch, size, f).is_some_and(|c| c <= MAX_LINES));
    if mark_count(hatch, size, &families).is_none_or(|n| n > MAX_MARKS) {
        return Vec::new();
    }
    let (name, description) = (String::new(), String::new());
    let pattern = lines::Pattern { name, description, units: Units::Mm, space: Space::Drafting, families };
    let marks = clip::hatch_rings(&pattern, &loops(hatch), &place).unwrap_or_default();
    marks
        .into_iter()
        .map(|m| match m {
            clip::Mark::Dash { a, b, .. } => Mark::Dash(a, b),
            clip::Mark::Dot { at, .. } => Mark::Dot(at),
        })
        .collect()
}

/// The rings as they are drawn and picked: each curve in chords no farther than `tol` from it, at most one per degree.
pub fn drawn(hatch: &Hatch, tol: f64) -> Vec<Vec<Point2>> {
    chords(hatch, tol).into_iter().map(|r| r.into_iter().map(|(p, _)| p).collect()).collect()
}

/// The rings of [`drawn`], each point with the edge of its ring that begins there or that it lies on.
pub(crate) fn chords(hatch: &Hatch, tol: f64) -> Vec<Vec<(Point2, u32)>> {
    loops(hatch)
        .into_iter()
        .map(|r| {
            let Some(spans) = r.spans else { return r.vertices.iter().copied().zip(0..).collect() };
            let mut out = Vec::new();
            for (i, (&a, s)) in r.vertices.iter().zip(spans).enumerate() {
                let edge = i as u32;
                out.push((a, edge));
                let b = r.vertices[(i + 1) % r.vertices.len()];
                if let Span::Free { way } = *s {
                    out.extend(Free::through(a, way, b).chords(tol).into_iter().map(|p| (p, edge)));
                }
                let Span::Arc { center, ccw } = *s else { continue };
                let (sweep, radius) = (arc_sweep(a, b, center, ccw), (a - center).length());
                // A chord of angle t lies r·t²/8 from its arc at most.
                let step = (8.0 * tol / radius).sqrt().clamp(1.0f64.to_radians(), 0.5);
                let n = (sweep.abs() / step).ceil().min(360.0) as usize;
                let v = a - center;
                out.extend((1..n).map(|k| {
                    let t = sweep * k as f64 / n as f64;
                    (center + Vec2::new(v.x * cos(t) - v.y * sin(t), v.x * sin(t) + v.y * cos(t)), edge)
                }));
            }
            out
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Hatch;

    fn lines0() -> Fill {
        Fill::Pattern(Pattern::Lines0)
    }

    fn square(w: f64) -> Vec<Point2> {
        vec![Point2::new(0.0, 0.0), Point2::new(w, 0.0), Point2::new(w, w), Point2::new(0.0, w)]
    }

    #[test]
    fn horizontal_lines_in_a_square() {
        // scale chosen so a hatch millimetre is one sheet unit.
        let hatch = Hatch {
            fill: lines0(),
            boundary: square(9.5),
            holes: Vec::new(),
            spans: Vec::new(),
            scale: 1.0 / PX_PER_MM,
        };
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
        let hatch = Hatch {
            fill: lines0(),
            boundary: square(9.5),
            holes: vec![hole],
            spans: Vec::new(),
            scale: 1.0 / PX_PER_MM,
        };
        // y = 4 and 6 cross the hole and split in two.
        assert_eq!(marks(&hatch, Size::MEDIUM).len(), 7);
        assert_eq!(area(&hatch), 9.5 * 9.5 - 16.0);
        assert!(!contains(&hatch, Point2::new(5.0, 5.0)) && contains(&hatch, Point2::new(1.0, 5.0)));
    }
}
