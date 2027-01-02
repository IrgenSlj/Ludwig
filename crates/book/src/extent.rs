//! How big a part is as it is drawn, and how high it stands: from its outline, its depth and the lines it is split by, without making its solid.

mod around;

pub use around::{around, straight};

use crate::frame::{AXIS_TOL, Frame};
use crate::hit::Bounds;
use crate::loft::Top;
use crate::model::{Body, Book, How, Item, ItemId, Part, PartId};
use crate::part::{By, axis};
use crate::pipe::Pipe;
use crate::places::{PlaceId, Pose};
use crate::roof::Roof;
use crate::{Point2, Point3, Vec2, Vec3};
use ludwig_math::curve::Line2;
use ludwig_math::tol::{RESOLUTION, Tol};
use ludwig_math::vec::Dir2;
use ludwig_plane::curve::Curve;
use ludwig_plane::hit::{Hit, line_hits};
use ludwig_plane::path::Path;

/// How far beside its edge a place may lie and still be on it, mm.
const NEAR: f64 = 0.01;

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

/// The solid that stands over `p` of a figure, or under it, with its place: the least of them in plan, of those that show. With
/// `high` it reaches that far over the figure too. Its plan is its outline where that lies flat, else a box along its own axes.
pub fn at(book: &Book, figure: &Frame, p: Point2, high: Option<f64>) -> Option<(PartId, PlaceId)> {
    let (_, u, v, up) = Pose::from(figure).axes()?;
    let p = figure.to_world(p)? + up * high.unwrap_or(0.0);
    let mut best: Option<(f64, PartId, PlaceId)> = None;
    for part in book.parts.iter().filter(|p| !p.meta.deleted) {
        for place in part.def.places.iter().filter(|place| !part.hidden(book, place)) {
            let Some(size) = covers(book, part, place.pose, p, (up, [u, v], high.is_some())) else { continue };
            if best.as_ref().is_none_or(|(least, ..)| size < *least) {
                best = Some((size, part.id(), place.id));
            }
        }
    }
    best.map(|(_, part, place)| (part, place))
}

/// How much of the plan a part covers at this place, where `p` lies in it.
fn covers(book: &Book, part: &Part, at: Pose, p: Point3, (up, plan, high): (Vec3, [Vec3; 2], bool)) -> Option<f64> {
    let (origin, u, v, z) = at.axes()?;
    let holds = |way: Vec3| {
        let [low, high] = along(book, part, at, way)?;
        let n = p.to_vec().dot(way);
        (low - NEAR <= n && n <= high + NEAR).then_some(high - low)
    };
    if high {
        holds(up)?;
    }
    if let How::Turn(turn) = &part.def.how {
        // Round an axis that stands, it is as wide as its outline goes from there.
        let [a, b] = axis(item(book, part, &turn.about.item)?, turn.about.span)?;
        let (from, way) = (origin + u * a.x + v * a.y, Dir2::new(b - a)?.vec());
        let off = p - from;
        let flat = off - up * off.dot(up);
        let [least, most] = reach(&ends(drawn(book, part)?.0, &[], way.perp()), &[], way.perp())
            .map(|n| n - a.to_vec().dot(way.perp()));
        let wide = least.abs().max(most.abs());
        let stands = (u * way.x + v * way.y).dot(up).abs() > 1.0 - AXIS_TOL;
        return (stands && flat.length() <= wide + NEAR).then_some(4.0 * wide * wide);
    }
    let size = holds(plan[0])? * holds(plan[1])?;
    if matches!(part.def.how, How::Depth(_)) && z.dot(up).abs() > 1.0 - AXIS_TOL {
        let (outline, off) = (drawn(book, part)?.0, p - origin);
        let here = Point2::new(off.dot(u), off.dot(v));
        let on = |c: &Curve| c.nearest(here).is_some_and(|(_, near)| near.distance(here) <= NEAR);
        return (outline.holds(here) || outline.curves().iter().any(on)).then_some(size);
    }
    // Turned in plan, it is narrower than its box along the figure's axes.
    let lies = |way: &Vec3| way.dot(up).abs() < AXIS_TOL;
    [u, v, z].into_iter().filter(lies).try_for_each(|way| holds(way).map(|_| ()))?;
    Some(size)
}

/// How long, how thick and how deep a part is as it is drawn: its outline along its longest straight side and across it,
/// then its depth. What a line splits off is left out. `None` where the drawing gives no such size: a part joined with others
/// or left with what they have in common, one that is turned about a line, or one whose outline is gone.
pub fn size(book: &Book, part: &Part) -> Option<[f64; 3]> {
    let (_, [a, b], depth) = sides(book, part)?;
    Some([a.max(b), a.min(b), depth])
}

/// Which way a part that is at least twice as long as it is wide and thick runs, as a unit vector along its figure's two
/// axes and its depth.
pub(crate) fn long(book: &Book, part: &Part) -> Option<[f64; 3]> {
    let (u, [a, b], depth) = sides(book, part)?;
    let v = u.perp();
    let runs = [(a, [u.x, u.y, 0.0]), (b, [v.x, v.y, 0.0]), (depth.abs(), [0.0, 0.0, 1.0])];
    let (most, along) = runs.into_iter().fold((0.0, [0.0; 3]), |best, run| if run.0 > best.0 { run } else { best });
    runs.iter().all(|(width, way)| *way == along || most >= 2.0 * width).then_some(along)
}

/// The way the longest straight side of a part's outline runs, how wide the outline is along it and across it, and its depth.
fn sides(book: &Book, part: &Part) -> Option<(Vec2, [f64; 2], f64)> {
    let How::Depth(depth) = part.def.how else { return None };
    if part.def.with.iter().any(|w| w.by != By::Cut) {
        return None;
    }
    let (outline, sides) = drawn(book, part)?;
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
        let [least, most] = reach(&ends, &sides, d);
        Some(most - least).filter(|w| *w > RESOLUTION)
    };
    Some((u, [across(u)?, across(u.perp())?], depth))
}

/// How low and how high a part reaches at this place, in mm over the model's zero: by its own outline, whatever
/// it is made with. `None` where its outline is gone, or where it is turned about a line that is not upright.
pub fn heights(book: &Book, part: &Part, at: impl Into<Pose>) -> Option<[f64; 2]> {
    along(book, part, at, Vec3::new(0.0, 0.0, 1.0))
}

/// The box of a part at this place as a figure sees it, on the figure.
pub fn on(book: &Book, part: &Part, at: Pose, figure: &Frame) -> Option<Bounds> {
    let (zero, u, v, _) = Pose::from(figure).axes()?;
    let reach = |way: Vec3| along(book, part, at, way).map(|ends| ends.map(|n| n - zero.to_vec().dot(way)));
    let ([left, right], [low, high]) = (reach(u)?, reach(v)?);
    Some(Bounds { min: Point2::new(left, low), max: Point2::new(right, high) })
}

/// The same along any unit vector of the model, from the model's zero.
pub fn along(book: &Book, part: &Part, at: impl Into<Pose>, way: Vec3) -> Option<[f64; 2]> {
    let (outline, sides) = drawn(book, part)?;
    told(book, part, at.into(), way, (outline, &sides))
}

/// As its outline and the lines that split it tell.
fn told(book: &Book, part: &Part, at: Pose, way: Vec3, (outline, sides): (&Path, &[Side])) -> Option<[f64; 2]> {
    let (origin, u, v, z) = at.axes()?;
    // How much a step on the drawing goes that way.
    let up = Vec2::new(u.dot(way), v.dot(way));
    let through = match &part.def.how {
        How::Depth(depth) => z.dot(way) * depth,
        How::Turn(turn) => {
            let axis = axis(item(book, part, &turn.about.item)?, turn.about.span)?;
            let along = Dir2::new(axis[1] - axis[0])?.vec();
            if (along.dot(up).abs() - 1.0).abs() > AXIS_TOL {
                return None;
            }
            along.dot(up) * turn.rise
        }
        How::Along(path) => {
            // It stands on the figure's plane, so only the way square to that is told by its outline.
            let up = z.dot(way);
            if up.abs() < 1.0 - AXIS_TOL {
                return None;
            }
            let [_, _, low, high] = upright(outline, path.up)?;
            let [low, high] = [-path.at.y + path.climb.min(0.0), high - low - path.at.y + path.climb.max(0.0)];
            let [a, b] = [low, high].map(|h| origin.to_vec().dot(way) + up * h);
            return Some([a.min(b), a.max(b)]);
        }
        How::Loft(loft) => {
            // Its foot and its top; between them it goes straight.
            let through = z.dot(way) * loft.height;
            let top = match &loft.top {
                _ if !sides.is_empty() => return None,
                Top::Point(p) => vec![*p],
                Top::Path { path: id, .. } => ends(&path(book, part, id)?.path, &[], up),
                Top::Lean(by) if *by > 0.0 && through == 0.0 || Dir2::new(up).is_none() => ends(outline, &[], up),
                Top::Lean(_) => return None,
            };
            let ([a, b], [c, d]) = (reach(&ends(outline, &[], up), &[], up), reach(&top, &[], up));
            let [low, high] = [a.min(c + through), b.max(d + through)].map(|h| origin.to_vec().dot(way) + h);
            return (low.is_finite() && high.is_finite()).then_some([low, high]);
        }
        How::Roof(roof) => {
            let [low, high] =
                over(book, part, roof)?.corners.iter().fold([f64::INFINITY, f64::NEG_INFINITY], |[a, b], c| {
                    let n = c.0.to_vec().dot(up) + c.1 * z.dot(way);
                    [a.min(n), b.max(n)]
                });
            let on = origin.to_vec().dot(way);
            return (sides.is_empty() && low <= high).then_some([on + low, on + high]);
        }
        How::Ground(ground) => {
            // Where its surface has a corner, and at the bottom under that.
            let laid = ground.over(outline).ok()?;
            let [low, high] = laid.top.corners.iter().fold([f64::INFINITY, f64::NEG_INFINITY], |all, (p, top)| {
                let n = [*top, laid.bottom].map(|h| p.to_vec().dot(up) + h * z.dot(way));
                [all[0].min(n[0]).min(n[1]), all[1].max(n[0]).max(n[1])]
            });
            let on = origin.to_vec().dot(way);
            return sides.is_empty().then_some([on + low, on + high]);
        }
        How::Pipe(pipe) => {
            if !sides.is_empty() {
                return None;
            }
            let laid = Pipe::laid(outline)?.point(Point2::ORIGIN).to_vec();
            let region = |d: Vec2| match Dir2::new(d) {
                Some(to) => reach(&ends(outline, &[], to.vec()), &[], d).map(|n| n + laid.dot(d)),
                None => [0.0, 0.0],
            };
            let [low, high] =
                pipe.reach(Vec3::new(u.dot(way), v.dot(way), z.dot(way)), outline.circle().is_some(), region)?;
            return Some([low, high].map(|n| origin.to_vec().dot(way) + n));
        }
    };
    let [low, high] = match Dir2::new(up) {
        // It lies flat.
        None => [0.0, 0.0],
        Some(d) => reach(&ends(outline, sides, d.vec()), sides, up),
    };
    let [low, high] = [low + through.min(0.0), high + through.max(0.0)].map(|h| origin.to_vec().dot(way) + h);
    (low.is_finite() && high.is_finite()).then_some([low, high])
}

/// From where to where an outline lies across the way `up` on the drawing, to the right of it, and then along it.
pub fn upright(outline: &Path, up: Vec2) -> Option<[f64; 4]> {
    let ends = ends(outline, &[], up);
    let ([left, right], [low, high]) = (reach(&ends, &[], -up.perp()), reach(&ends, &[], up));
    (right > left && high > low).then_some([left, right, low, high])
}

/// From where to where a path lies along a way of its drawing, 1 mm long, its curves too.
pub fn wide(path: &Path, way: Vec2) -> [f64; 2] {
    reach(&ends(path, &[], way), &[], way)
}

/// The faces of a roof as its lines are drawn now.
fn over(book: &Book, part: &Part, roof: &Roof) -> Option<ludwig_plane::roof::Roof> {
    let rings = part.def.paths().map(|id| path(book, part, id).map(|p| (id, &p.names, &p.path)));
    Some(roof.over(&rings.collect::<Option<Vec<_>>>()?).ok()?.roof)
}

/// How high a roof goes over its outline.
pub fn risen(book: &Book, part: &Part) -> Option<f64> {
    let How::Roof(roof) = &part.def.how else { return None };
    Some(over(book, part, roof)?.corners.iter().fold(0.0, |most, c| f64::max(most, c.1)))
}

/// A path of the figure a part is drawn on, while both are there.
fn path<'a>(book: &'a Book, part: &Part, id: &ItemId) -> Option<&'a crate::model::Path> {
    match &item(book, part, id)?.body {
        Body::Path(p) => Some(p),
        _ => None,
    }
}

/// An item of that figure, while both are there.
fn item<'a>(book: &'a Book, part: &Part, id: &ItemId) -> Option<&'a Item> {
    let figure = book.sheet(&part.def.of).filter(|s| !s.head.meta.deleted)?;
    figure.item(id).filter(|i| !i.meta.deleted)
}

/// A part's outline.
fn drawn_path<'a>(book: &'a Book, part: &Part) -> Option<&'a Path> {
    Some(&path(book, part, &part.def.outline)?.path)
}

/// A part's outline and the lines it is split by.
fn drawn<'a>(book: &'a Book, part: &Part) -> Option<(&'a Path, Vec<Side>)> {
    let outline = drawn_path(book, part)?;
    let mut sides = Vec::new();
    for half in &part.def.halves {
        let [at, to] = path(book, part, &half.line)?.straight()?;
        let along = Dir2::new(to - at)?.vec();
        sides.push(Side { at, along, kept: if half.left { along.perp() } else { -along.perp() } });
    }
    Some((outline, sides))
}

/// From where to where those of the `ends` that are kept lie along `d`.
fn reach(ends: &[Point2], sides: &[Side], d: Vec2) -> [f64; 2] {
    let [mut least, mut most] = [f64::INFINITY, f64::NEG_INFINITY];
    for p in ends {
        if sides.iter().all(|s| (*p - s.at).dot(s.kept) >= -RESOLUTION) {
            let x = p.to_vec().dot(d);
            [least, most] = [least.min(x), most.max(x)];
        }
    }
    [least, most]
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
