//! The mark that shows a snap's kind at its point, drawn in thin lines a few px across, with the guides it
//! tracks along.

use ludwig_plane::snap::{Kind, On, Snap};
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::paint::{Geom, Part};
use ludwig_sketchbook::tool::GUIDE;

/// Half a mark's width, in screen px.
pub const MARK_PX: f64 = 5.0;
const LINE_PX: f64 = 1.0;
/// An octagon for round marks: no sine at run time.
const H: f64 = core::f64::consts::FRAC_1_SQRT_2;
const ROUND: [(f64, f64); 8] = [(1.0, 0.0), (H, H), (0.0, 1.0), (-H, H), (-1.0, 0.0), (-H, -H), (0.0, -1.0), (H, -H)];

/// The mark of a snap: one shape per kind, and a line from each guide's point to the target.
pub fn mark<K>(s: &Snap<K>, units_per_px: f64) -> Part {
    let r = MARK_PX * units_per_px;
    let p = |(x, y): (f64, f64)| Point2::new(s.at.x + x * r, s.at.y + y * r);
    let ring = |pts: &[(f64, f64)]| -> Vec<[Point2; 2]> {
        (0..pts.len()).map(|i| [p(pts[i]), p(pts[(i + 1) % pts.len()])]).collect()
    };
    let cross = |k: f64| vec![[p((-k, -k)), p((k, k))], [p((-k, k)), p((k, -k))]];
    let mut segs = match s.kind() {
        Kind::End => ring(&[(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]),
        Kind::Intersection => cross(1.0),
        Kind::Middle => ring(&[(-1.0, -0.8), (1.0, -0.8), (0.0, 1.0)]),
        Kind::Centre => ring(&ROUND),
        Kind::Quadrant => ring(&[(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)]),
        Kind::Perpendicular => vec![[p((-1.0, -1.0)), p((1.0, -1.0))], [p((0.0, -1.0)), p((0.0, 1.0))]],
        Kind::Tangent => {
            let mut v = ring(&ROUND);
            v.push([p((-1.0, 1.0)), p((1.0, 1.0))]);
            v
        }
        Kind::Nearest => ring(&[(-1.0, 1.0), (1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)]),
        Kind::Track | Kind::Along => cross(0.6),
        Kind::Grid => vec![[p((-1.0, 0.0)), p((1.0, 0.0))], [p((0.0, -1.0)), p((0.0, 1.0))]],
    };
    let guides = match &s.on {
        On::Guides { a, b } => vec![a, b],
        On::GuideCurve { guide, .. } | On::Along { guide, .. } => vec![guide],
        _ => Vec::new(),
    };
    segs.extend(guides.into_iter().map(|g| [g.through, s.at]));
    Part { geom: Geom::Lines { segs, width: LINE_PX * units_per_px }, colour: GUIDE }
}
