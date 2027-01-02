//! How far a solid reaches at most, where its outline and its depth alone don't tell it to the mm.

use super::{drawn_path, item, path, told, wide};
use crate::loft::Top;
use crate::model::{Book, How, Part};
use crate::part::axis;
use crate::places::Pose;
use crate::{Vec2, Vec3};
use ludwig_math::angle;
use ludwig_math::vec::Dir2;
use ludwig_plane::curve::Curve;
use ludwig_plane::path::Path;

/// How far off a direction another may be that is the same, by its sine.
const LEVEL: f64 = 1e-10;

/// From where to where a solid at this place reaches a way through the model, 1 mm long, from the model's zero: as far as
/// [`super::along`] says, and where that does not tell, no less than it is, what a line splits off with the rest.
pub fn around(book: &Book, part: &Part, at: Pose, way: Vec3) -> Option<[f64; 2]> {
    let whole = || told(book, part, at, way, (drawn_path(book, part)?, &[]));
    super::along(book, part, at, way).or_else(whole).or_else(|| at_most(book, part, at, way))
}

fn at_most(book: &Book, part: &Part, at: Pose, way: Vec3) -> Option<[f64; 2]> {
    let (origin, x, y, z) = at.axes()?;
    let (flat, up) = (Vec2::new(way.dot(x), way.dot(y)), way.dot(z));
    let (outline, far) = (drawn_path(book, part)?, |path: &Path| wide(path, flat));
    let thick = |[low, high]: [f64; 2], by: f64| [low + by.min(0.0), high + by.max(0.0)];
    let [low, high] = match &part.def.how {
        How::Loft(loft) => {
            let ([low, high], rise) = (far(outline), loft.height * up);
            let [top, over] = match &loft.top {
                Top::Path { path: id, .. } => far(&path(book, part, id)?.path),
                Top::Point(p) => [p.to_vec().dot(flat); 2],
                Top::Lean(by) => {
                    let lean = angle::direction(*by)?;
                    // Outwards it gets wider.
                    let out = (loft.height * lean.y() / lean.x()).min(0.0).abs() * flat.length();
                    [low - out, high + out]
                }
            };
            [low.min(top + rise), high.max(over + rise)]
        }
        How::Along(along) => {
            let path = &path(book, part, &along.path)?.path;
            let ([left, right], [foot, top]) = (wide(outline, along.up.perp()), wide(outline, along.up));
            // Its region stands square to the path: beside a straight one as far as it is wide, beside any other at most so far.
            let beside = straight(path).map_or(1.0, |to| flat.cross(to).abs());
            let out = ((right - left) / 2.0 + along.at.x.abs()) * beside;
            let [low, high] = thick(thick(far(path), along.climb * up), (top - foot) * up);
            [low - along.at.y * up - out, high - along.at.y * up + out]
        }
        How::Turn(turn) => {
            let [a, b] = axis(item(book, part, &turn.about.item)?, turn.about.span)?;
            let along = Dir2::new(b - a)?.vec();
            let on = |way: Vec2, n: f64| n - a.to_vec().dot(way);
            let out = wide(outline, along.perp()).map(|n| on(along.perp(), n).abs());
            let ends = thick(wide(outline, along).map(|n| on(along, n)), turn.rise);
            // As far as the way goes along the axis, and as far as it goes square to that.
            let (as_far, square) = (flat.dot(along), Vec2::new(flat.cross(along), up).length());
            let [low, high] = ends.map(|n| a.to_vec().dot(flat) + n * as_far);
            [low.min(high) - out[0].max(out[1]) * square, low.max(high) + out[0].max(out[1]) * square]
        }
        How::Depth(_) | How::Pipe(_) | How::Roof(_) | How::Ground(_) => return None,
    };
    let on = origin.to_vec().dot(way);
    Some([on + low, on + high]).filter(|all| all.iter().all(|n| n.is_finite()))
}

/// The way a path runs, 1 mm long, where it is straight from end to end.
pub fn straight(path: &Path) -> Option<Vec2> {
    let way = Dir2::new(path.end() - path.start())?.vec();
    let runs = |c: &Curve| matches!(c, Curve::Seg(s) if (s.b() - s.a()).cross(way).abs() <= LEVEL * s.length());
    path.curves().iter().all(runs).then_some(way)
}
