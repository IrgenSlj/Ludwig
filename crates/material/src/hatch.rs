//! The exact clip of a pattern to a region: dashes and dots in model millimetres.
//!
//! A region is a list of closed rings (outer boundaries and holes, any winding) filled with the even-odd rule. Each
//! family's lines are anchored to the pattern origin placed at [`Placement::origin`], so neighbouring regions of one
//! pattern line up. Every dash ends on the boundary or on the dash pattern; nothing is approximated.

use crate::pattern::{Pattern, Space, Units};
use ludwig_math::area::{even_odd, polygon_area};
use ludwig_math::vec::{Dir2, Point2};

/// A family needing more lines than this across the region is refused as too dense.
pub const MAX_LINES: f64 = 100_000.0;

/// How a pattern is laid on the model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    /// Model millimetres per pattern unit.
    pub mm_per_unit: f64,
    /// Where the pattern origin lies, model mm.
    pub origin: Point2,
}

impl Placement {
    /// A pattern drawn at 1:`scale` (100 for 1:100) and `density` times its own spacing. A drafting pattern grows
    /// with the scale; a model pattern keeps its size, and density does not apply to it.
    pub fn new(units: Units, space: Space, scale: f64, density: f64) -> Placement {
        let k = match space {
            Space::Drafting => scale * density,
            Space::Model => 1.0,
        };
        Placement { mm_per_unit: units.mm() * k, origin: Point2::ORIGIN }
    }
    pub fn of(p: &Pattern, scale: f64, density: f64) -> Placement {
        Placement::new(p.units, p.space, scale, density)
    }
}

/// One mark, model mm, with the index of the family that drew it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mark {
    Dash { family: usize, a: Point2, b: Point2 },
    Dot { family: usize, at: Point2 },
}

/// Why a hatch was refused.
#[derive(Clone, Debug, PartialEq)]
pub enum HatchError {
    /// The placement, region or a family's angle holds a number that is not finite, or a scale that is not positive.
    Invalid,
    /// Family `family` would need `lines` lines (see [`MAX_LINES`]).
    TooDense { family: usize, lines: f64 },
}

impl std::fmt::Display for HatchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HatchError::Invalid => write!(f, "the region or placement is not finite"),
            HatchError::TooDense { family, lines } => write!(f, "family {family} needs {lines:.0} lines"),
        }
    }
}

impl std::error::Error for HatchError {}

/// Whether `p` lies inside the region (even-odd).
pub fn contains(rings: &[Vec<Point2>], p: Point2) -> bool {
    even_odd(rings.iter().map(Vec::as_slice), p)
}

/// The region's area: the first ring less the others, for an outer ring with holes inside it.
pub fn area(rings: &[Vec<Point2>]) -> f64 {
    let ring = |r: &Vec<Point2>| polygon_area(r).abs();
    let mut it = rings.iter();
    it.next().map(ring).unwrap_or(0.0) - it.map(ring).sum::<f64>()
}

/// Where `p` lies along `d`: its distance from the line through the origin across `d`.
fn along(p: Point2, d: Dir2) -> f64 {
    p.to_vec().dot(d.vec())
}

fn span(values: impl Iterator<Item = f64>) -> Option<(f64, f64)> {
    values.fold(None, |acc, v| match acc {
        None => Some((v, v)),
        Some((lo, hi)) => Some((lo.min(v), hi.max(v))),
    })
}

/// The marks of `pattern` inside the region, family by family, line by line, along each line. Empty for a solid
/// pattern (fill the region instead) or an empty region.
pub fn hatch(pattern: &Pattern, rings: &[Vec<Point2>], place: &Placement) -> Result<Vec<Mark>, HatchError> {
    let finite = rings.iter().flatten().all(|p| p.is_finite()) && place.origin.is_finite();
    if !(finite && place.mm_per_unit.is_finite() && place.mm_per_unit > 0.0) {
        return Err(HatchError::Invalid);
    }
    let mut out = Vec::new();
    for (k, f) in pattern.families.iter().enumerate() {
        let u = place.mm_per_unit;
        let Some(d) = f.dir() else { return Err(HatchError::Invalid) };
        let n = d.perp();
        // Line i is { o + i·(shift·d + pitch·n) + s·d }: across the lines at c = o·n + i·pitch, its dash pattern
        // starting at s = o·d + i·shift.
        let o = place.origin + f.origin * u;
        let (pitch, shift, period) = (f.pitch * u, f.shift * u, f.period() * u);
        let Some((lo, hi)) = span(rings.iter().flatten().map(|&p| along(p, n))) else { continue };
        let (a, b) = ((lo - along(o, n)) / pitch, (hi - along(o, n)) / pitch);
        let lines = (a - b).abs();
        if lines > MAX_LINES {
            return Err(HatchError::TooDense { family: k, lines });
        }
        let sliver = pitch.abs() * 1e-9;
        let mut cuts: Vec<f64> = Vec::new();
        for i in a.min(b).ceil() as i64..=a.max(b).floor() as i64 {
            let c = along(o, n) + i as f64 * pitch;
            cuts.clear();
            for r in rings {
                for (j, p) in r.iter().enumerate() {
                    let q = r[(j + 1) % r.len()];
                    let (np, nq) = (along(*p, n), along(q, n));
                    // Half-open across the line, so a vertex on it counts once.
                    if (np <= c) != (nq <= c) {
                        cuts.push(along(p.lerp(q, (c - np) / (nq - np)), d));
                    }
                }
            }
            cuts.sort_by(f64::total_cmp);
            let base = Point2::ORIGIN + n * c;
            let at = |s: f64| base + d * s;
            let phase = along(o, d) + i as f64 * shift;
            for pair in cuts.chunks_exact(2) {
                let (s0, s1) = (pair[0], pair[1]);
                if s1 - s0 <= sliver {
                    continue;
                }
                if f.dashes.is_empty() {
                    out.push(Mark::Dash { family: k, a: at(s0), b: at(s1) });
                    continue;
                }
                let mut s = ((s0 - phase) / period).floor() * period + phase;
                'line: loop {
                    for &x in &f.dashes {
                        if s >= s1 {
                            break 'line;
                        }
                        let len = x.abs() * u;
                        if x > 0.0 {
                            let (p, q) = (s.max(s0), (s + len).min(s1));
                            if q - p > sliver {
                                out.push(Mark::Dash { family: k, a: at(p), b: at(q) });
                            }
                        } else if x == 0.0 && s >= s0 {
                            out.push(Mark::Dot { family: k, at: at(s) });
                        }
                        s += len;
                    }
                }
            }
        }
    }
    Ok(out)
}
