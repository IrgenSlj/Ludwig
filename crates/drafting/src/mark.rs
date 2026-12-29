//! The mark that shows a snap's kind at its point, drawn in thin lines a few px across, with the guides it
//! tracks along.

use ludwig_book::paint::{Geom, Part};
use ludwig_plane::snap::{On, Snap};
use ludwig_sketchbook::Point2;
use ludwig_sketchbook::tool::{GUIDE, strokes};

/// Half a mark's width, in screen px.
pub const MARK_PX: f64 = 5.0;
const LINE_PX: f64 = 1.0;

/// The mark of a snap: one shape per kind, and a line from each guide's point to the target.
pub fn mark<K>(s: &Snap<K>, units_per_px: f64) -> Part {
    let r = MARK_PX * units_per_px;
    let p = |[x, y]: [f64; 2]| Point2::new(s.at.x + x * r, s.at.y + y * r);
    let mut segs: Vec<[Point2; 2]> = strokes(s.kind()).into_iter().map(|line| line.map(p)).collect();
    let guides = match &s.on {
        On::Guides { a, b } => vec![a, b],
        On::GuideCurve { guide, .. } | On::Along { guide, .. } => vec![guide],
        _ => Vec::new(),
    };
    segs.extend(guides.into_iter().map(|g| [g.through, s.at]));
    Part { geom: Geom::Lines { segs, width: LINE_PX * units_per_px }, colour: GUIDE }
}
