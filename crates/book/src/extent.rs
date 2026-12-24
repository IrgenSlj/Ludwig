//! How big a part is as it is drawn: from its outline, its depth and the lines it is split by, without making its solid.

use crate::model::{Body, Book, How, ItemId, Part};
use crate::part::By;
use crate::{Point2, Vec2};
use ludwig_math::curve::Line2;
use ludwig_math::tol::{RESOLUTION, Tol};
use ludwig_math::vec::Dir2;
use ludwig_plane::curve::Curve;
use ludwig_plane::hit::{Hit, line_hits};
use ludwig_plane::path::Path;

/// A line a part is split by: a point of it, its direction, and its normal to the side that is kept.
struct Side {
    at: Point2,
    along: Vec2,
    kept: Vec2,
}

impl Side {
    /// How far along a line from `from` this one is met; no number where the two are parallel.
    fn meets(&self, from: Point2, along: Vec2) -> f64 {
        (self.at - from).dot(self.kept) / along.dot(self.kept)
    }
}

/// How long, how thick and how deep a part is as it is drawn: its outline along its longest straight side and across it,
/// then its depth. What a line splits off is left out. `None` where the drawing gives no such size: a part joined with others
/// or left with what they have in common, one that is turned about a line, or one whose outline is gone.
pub fn size(book: &Book, part: &Part) -> Option<[f64; 3]> {
    let def = &part.def;
    let How::Depth(depth) = def.how else { return None };
    if def.with.iter().any(|w| w.by != By::Cut) {
        return None;
    }
    let figure = book.sheet(&def.of).filter(|s| !s.head.meta.deleted)?;
    let drawn = |id: &ItemId| match figure.item(id).filter(|i| !i.meta.deleted).map(|i| &i.body) {
        Some(Body::Path(p)) => Some(p),
        _ => None,
    };
    let outline = &drawn(&def.outline)?.path;
    let mut sides = Vec::new();
    for half in &def.halves {
        let [at, to] = drawn(&half.line)?.straight()?;
        let along = Dir2::new(to - at)?.vec();
        sides.push(Side { at, along, kept: if half.left { along.perp() } else { -along.perp() } });
    }
    let mut long = Vec2::ZERO;
    for curve in outline.curves() {
        // As good as equal goes to the first, so a rectangle's size does not hang on rounding.
        if let Curve::Seg(s) = curve
            && s.length() > long.length() + RESOLUTION
        {
            long = s.b() - s.a();
        }
    }
    let u = Dir2::new(long).map_or(Vec2::new(1.0, 0.0), Dir2::vec);
    let ends = ends(outline, &sides, u);
    let across = |d: Vec2| {
        let (mut least, mut most) = (f64::INFINITY, f64::NEG_INFINITY);
        for p in &ends {
            if sides.iter().all(|s| (*p - s.at).dot(s.kept) >= -RESOLUTION) {
                let x = p.to_vec().dot(d);
                (least, most) = (least.min(x), most.max(x));
            }
        }
        Some(most - least).filter(|w| *w > RESOLUTION)
    };
    let (a, b) = (across(u)?, across(u.perp())?);
    Some([a.max(b), a.min(b), depth])
}

/// Where an outline can be widest along `u` or across it once it is split: at a corner, where an arc turns back, where a
/// line meets it, or where two lines meet in it.
fn ends(outline: &Path, sides: &[Side], u: Vec2) -> Vec<Point2> {
    let mut ends = Vec::new();
    for curve in outline.curves() {
        if let Some((a, b)) = curve.ends() {
            ends.push(a);
            ends.push(b);
        }
        let (centre, r) = match curve {
            Curve::Seg(s) => {
                for side in sides {
                    let t = side.meets(s.a(), s.b() - s.a());
                    if (0.0..=1.0).contains(&t) {
                        ends.push(s.a() + (s.b() - s.a()) * t);
                    }
                }
                continue;
            }
            Curve::Arc(a) => (a.center(), a.radius()),
            Curve::Circle(c) => (c.center(), c.radius()),
            Curve::Free(f) => {
                ends.extend([u, u.perp()].iter().flat_map(|d| f.turns(*d)).map(|t| f.at(t)));
                for side in sides {
                    let line = Dir2::new(side.along).map(|dir| Line2 { origin: side.at, dir });
                    let hits = line.map(|line| line_hits(&line, curve, Tol::RESOLUTION));
                    ends.extend(hits.into_iter().flatten().map(|hit| match hit {
                        Hit::Cross { at, .. } | Hit::Touch { at, .. } => at,
                        Hit::Overlap { at, .. } => at[0],
                    }));
                }
                continue;
            }
        };
        let mut there = |p: Point2| {
            if curve.nearest(p).is_some_and(|(_, q)| q.distance(p) <= RESOLUTION) {
                ends.push(p);
            }
        };
        for d in [u, u.perp()] {
            there(centre + d * r);
            there(centre - d * r);
        }
        for side in sides {
            let off = (side.at - centre).dot(side.kept);
            if off.abs() <= r {
                let (foot, half) = (centre + side.kept * off, side.along * (r * r - off * off).sqrt());
                there(foot + half);
                there(foot - half);
            }
        }
    }
    for (i, a) in sides.iter().enumerate() {
        for b in &sides[..i] {
            let t = b.meets(a.at, a.along);
            if t.is_finite() && outline.holds(a.at + a.along * t) {
                ends.push(a.at + a.along * t);
            }
        }
    }
    ends
}
