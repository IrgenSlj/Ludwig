//! Hatches (D2h): a file's outlines with what fills them, a solid tone or its own pattern, at the size it has there.
//!
//! A file lists the outlines of one hatch side by side; which of them is a hole follows from which lies in which, as the
//! file says how islands count. Each area with its holes becomes a hatch of its own.

use super::blocks::Map;
use super::{DAMAGED, Entity, Outline, Why, curves, drawn_as_arcs, number, placed_at, polyline_in, sound, turned};
use crate::bounds::{Bounds, path_bounds};
use crate::hatch::{self, Pattern};
use crate::keyed::Keyed;
use crate::model::{Body, Fill, Hatch, Place, Section, Size, Span as Edge};
use crate::{Point2, Vec2, placed, scale};
use ludwig_material::pattern::Family;
use ludwig_math::area::loop_winding;
use ludwig_math::num as maths;
use ludwig_math::tol::Tol;
use ludwig_plane::path::{Path, Span};

const OPEN: Why = " whose outline does not close";
/// Ends of an outline's edges farther apart than this, in mm, leave it open; nearer ones are joined.
const GAP: f64 = 1.0;
/// Ends nearer than this are one point, well inside what an arc's end may lie off its circle.
const SAME: f64 = 1e-7;
/// Outlines in one hatch, and edges out of order in one outline.
const MOST: usize = 10_000;

/// The entity's groups in turn: its outlines are only told apart by their order.
struct Groups<'a>(&'a [(i32, &'a str)]);

impl Groups<'_> {
    /// The value of the next group `code`, past any others.
    fn next(&mut self, code: i32) -> Result<&str, Why> {
        let at = self.0.iter().position(|g| g.0 == code).ok_or(DAMAGED)?;
        let value = self.0[at].1;
        self.0 = &self.0[at + 1..];
        Ok(value)
    }

    fn real(&mut self, code: i32) -> Result<f64, Why> {
        number(self.next(code)?).ok_or(DAMAGED)
    }

    fn count(&mut self, code: i32) -> Result<usize, Why> {
        self.next(code)?.trim().parse().map_err(|_| DAMAGED)
    }

    fn point(&mut self, code: i32) -> Result<Point2, Why> {
        Ok(Point2::new(self.real(code)?, self.real(code + 10)?))
    }

    /// The value of the very next group, if it is `code`.
    fn also(&mut self, code: i32) -> Result<Option<f64>, Why> {
        if self.0.first().is_some_and(|g| g.0 == code) { self.real(code).map(Some) } else { Ok(None) }
    }
}

/// A closed outline: its corners, and how it runs from each to the next.
struct Ring {
    corners: Vec<Point2>,
    edges: Vec<Edge>,
    bounds: Bounds,
}

impl Ring {
    /// Whether it holds most corners of `other`; outlines may touch.
    fn holds(&self, other: &Ring) -> bool {
        let inside = |p: &&Point2| loop_winding(&self.corners, &self.edges, **p) != 0;
        self.bounds.overlaps(&other.bounds) && other.corners.iter().filter(inside).count() * 2 > other.corners.len()
    }
}

impl Entity<'_> {
    pub(super) fn hatch(&self, changed: &mut Keyed<String, usize>) -> Result<Vec<(Body, Place)>, Why> {
        let (r, map) = (self.r, self.plane()?);
        let mut file = Groups(r.0);
        let count = file.count(91)?;
        if count > MOST {
            return Err(" with too many outlines");
        }
        let mut near = false;
        let mut rings = Vec::new();
        for _ in 0..count {
            let parts =
                if file.count(92)? & 2 != 0 { vec![outline(&mut file, &map)?] } else { edges(&mut file, &map)? };
            near |= parts.iter().any(|p| p.near);
            rings.extend(self::rings(&parts)?);
        }
        let islands = file.count(75)?;
        let fill = if r.int(70) & 1 != 0 { None } else { Some(families(&mut file, &map)?) };

        let inside: Vec<Vec<usize>> = (0..rings.len())
            .map(|i| (0..rings.len()).filter(|&j| j != i && rings[j].holds(&rings[i])).collect())
            .collect();
        let mut out = Vec::new();
        for (i, ring) in rings.iter().enumerate() {
            let deep = inside[i].len();
            // Every second island is filled again, or only what lies outermost, with or without its holes.
            if deep % 2 == 1 || islands != 0 && deep > 0 {
                continue;
            }
            let holes =
                (0..rings.len()).filter(|&j| islands != 2 && inside[j].len() == deep + 1 && inside[j].contains(&i));
            let mut all: Vec<&Ring> = vec![ring];
            all.extend(holes.map(|j| &rings[j]));
            let straight = all.iter().all(|r| r.edges.iter().all(|e| *e == Edge::Line));
            out.push(drawable(Hatch {
                fill: match &fill {
                    None => Fill::Pattern(Pattern::Solid),
                    Some(families) => Fill::Section(Section {
                        material: r.text(2).unwrap_or_default().chars().take(64).collect(),
                        families: families.clone(),
                        unit: map.scale,
                    }),
                },
                boundary: ring.corners.clone(),
                holes: all[1..].iter().map(|r| r.corners.clone()).collect(),
                spans: if straight { Vec::new() } else { all.iter().map(|r| r.edges.clone()).collect() },
                scale: placed::PAPER * scale::USUAL,
            })?);
        }
        if out.is_empty() {
            return Err(DAMAGED);
        }
        if near {
            drawn_as_arcs(changed, r);
        }
        if r.int(450) == 1 {
            super::count(changed, r, " that runs from one colour to another, filled in one");
        }
        Ok(out)
    }

    /// Three or four corners filled, as an arrow's head is; the last two are given crosswise.
    pub(super) fn solid(&self) -> Result<(Body, Place), Why> {
        let map = self.plane()?;
        let corner = |code| placed_at(self.r.at(code).ok_or(DAMAGED)?, &map);
        let mut boundary = vec![corner(10)?, corner(11)?, corner(12)?];
        if self.r.at(13).is_some() {
            boundary.insert(2, corner(13)?);
        }
        boundary.dedup();
        drawable(Hatch {
            fill: Fill::Pattern(Pattern::Solid),
            boundary,
            holes: Vec::new(),
            spans: Vec::new(),
            scale: placed::PAPER * scale::USUAL,
        })
    }
}

pub(super) fn drawable(hatch: Hatch) -> Result<(Body, Place), Why> {
    match hatch::fault(&hatch, Size::MEDIUM) {
        Some(_) => Err(" too small or too fine to draw"),
        None => Ok((Body::Hatch(hatch), Place::IDENTITY)),
    }
}

/// An outline given as a polyline.
fn outline(file: &mut Groups, map: &Map) -> Result<Outline, Why> {
    let bulges = file.count(72)? != 0;
    let count = file.count(93)?;
    let mut vertices = Vec::new();
    for _ in 0..count {
        let p = file.point(10)?;
        vertices.push((p, if bulges { file.also(42)?.unwrap_or(0.0) } else { 0.0 }));
    }
    polyline_in(vertices, true, map)
}

/// An outline given as edges, each a path of its own.
fn edges(file: &mut Groups, map: &Map) -> Result<Vec<Outline>, Why> {
    let mut out = Vec::new();
    for _ in 0..file.count(93)? {
        let edge = match file.count(72)? {
            1 => {
                let (a, b) = (placed_at(file.point(10)?, map)?, placed_at(file.point(11)?, map)?);
                if a.distance(b) <= SAME {
                    continue;
                }
                Outline { path: sound(Path::new(a, &[Span::Line { to: b }], Tol::RESOLUTION))?, near: false }
            }
            2 => arc(file, map)?,
            3 => oval(file, map)?,
            4 => Outline::free(spline(file, map)?)?,
            _ => return Err(DAMAGED),
        };
        out.push(edge);
    }
    Ok(out)
}

/// The angles an edge runs between, in degrees, and 1 or -1: a clockwise edge has them measured clockwise.
fn turn(file: &mut Groups) -> Result<(f64, f64, f64), Why> {
    let (from, to) = (file.real(50)?, file.real(51)?);
    Ok((from, to, if file.count(73)? == 0 { -1.0 } else { 1.0 }))
}

fn arc(file: &mut Groups, map: &Map) -> Result<Outline, Why> {
    let (center, radius) = (file.point(10)?, file.real(40)?);
    let (from, to, way) = turn(file)?;
    let whole = (to - from) % 360.0 == 0.0;
    let (at, middle) = (placed_at(center, map)?, map.far(Vec2::new(radius, 0.0)));
    if !map.even {
        let up = map.far(Vec2::new(0.0, radius * way));
        return Outline::free(curves::turned_part(at, middle, up, from.to_radians(), to.to_radians())?);
    }
    let end = |degrees: f64| {
        let d = turned(degrees);
        at + map.far(Vec2::new(d.x, d.y * way) * radius)
    };
    let ccw = (way > 0.0) != map.mirrors();
    let (start, last) = (end(from), if whole { end(from) } else { end(to) });
    let half = whole.then(|| Span::Arc { center: at, to: at + (at - start), ccw });
    let spans: Vec<Span> = half.into_iter().chain([Span::Arc { center: at, to: last, ccw }]).collect();
    Ok(Outline { path: sound(Path::new(start, &spans, Tol::RESOLUTION))?, near: false })
}

fn oval(file: &mut Groups, map: &Map) -> Result<Outline, Why> {
    let (center, long) = (placed_at(file.point(10)?, map)?, file.point(11)?.to_vec());
    let ratio = Some(file.real(40)?).filter(|k| *k > 0.0).ok_or(DAMAGED)?;
    let (from, to, way) = turn(file)?;
    // Seen from the centre at an angle, the curve is at another parameter, but for the ends of its axes.
    let parameter = |degrees: f64| {
        let d = turned(degrees);
        maths::atan2(d.y / ratio, d.x)
    };
    let short = Vec2::new(-long.y, long.x) * (ratio * way);
    Outline::free(curves::turned_part(center, map.far(long), map.far(short), parameter(from), parameter(to))?)
}

fn spline(file: &mut Groups, map: &Map) -> Result<curves::Drawn, Why> {
    let degree = file.count(94)?;
    let (knots, points) = (file.count(95)?, file.count(96)?);
    let mut curve = curves::Spline { degree, ..Default::default() };
    for _ in 0..knots {
        curve.knots.push(file.real(40)?);
    }
    for _ in 0..points {
        curve.points.push(file.point(10)?);
        curve.weights.extend(file.also(42)?);
    }
    curve.drawn(map)
}

/// The outlines that edges make. Most files give the edges of one in turn; some give those of several, in any order and
/// either way round, so each goes on with the edge whose end is nearest, until its own start is nearer.
fn rings(parts: &[Outline]) -> Result<Vec<Ring>, Why> {
    let mut left: Vec<Option<&Path>> = parts.iter().map(|p| Some(&p.path)).collect();
    // Squared: the same order, and no root for each of the pairs.
    let off = |at: Point2, path: &Path| {
        let [a, b] = [path.start(), path.end()].map(|end| (end - at).length_squared());
        a.min(b)
    };
    let mut out = Vec::new();
    for first in 0..left.len() {
        let Some(path) = left[first].take() else { continue };
        let start = path.start();
        let mut ring = Run { at: start, corners: Vec::new(), edges: Vec::new(), bounds: Vec::new() };
        ring.follow(path, false);
        let mut last = first;
        loop {
            let at = ring.at;
            let home = (start - at).length_squared();
            let far = |i: usize| left.get(i).copied().flatten().map_or(f64::INFINITY, |path| off(at, path));
            // The one after it, or the nearest of all.
            let next = if home <= SAME * SAME || far(last + 1) <= SAME * SAME {
                last + 1
            } else if left.len() <= MOST {
                (first + 1..left.len()).min_by(|&a, &b| far(a).total_cmp(&far(b))).unwrap_or(last + 1)
            } else {
                return Err(OPEN);
            };
            if home <= SAME * SAME || home <= far(next) {
                break;
            }
            let Some(path) = left[next].take() else { return Err(OPEN) };
            let back = at.distance(path.end()) < at.distance(path.start());
            ring.join(if back { path.end() } else { path.start() })?;
            ring.follow(path, back);
            last = next;
        }
        ring.join(start)?;
        let bounds = Bounds::of(ring.bounds).ok_or(DAMAGED)?;
        out.push(Ring { corners: ring.corners, edges: ring.edges, bounds });
    }
    Ok(out)
}

/// An outline on its way round.
struct Run {
    at: Point2,
    corners: Vec<Point2>,
    edges: Vec<Edge>,
    /// Points it stays between, with what an arc bows out beyond its corners.
    bounds: Vec<Point2>,
}

impl Run {
    fn go(&mut self, to: Point2, edge: Edge) {
        self.corners.push(std::mem::replace(&mut self.at, to));
        self.edges.push(edge);
    }

    /// On to an end that should be here: by a line if it is a little off, and not at all if it is far.
    fn join(&mut self, to: Point2) -> Result<(), Why> {
        match self.at.distance(to) {
            d if d <= SAME => {}
            d if d <= GAP => self.go(to, Edge::Line),
            _ => return Err(OPEN),
        }
        Ok(())
    }

    /// Along a path, or `back` along it.
    fn follow(&mut self, path: &Path, back: bool) {
        self.bounds.extend(path_bounds(path, Place::IDENTITY).into_iter().flat_map(|b| [b.min, b.max]));
        let mut from = path.start();
        let mut steps: Vec<(Point2, Edge)> = path
            .spans()
            .map(|span| {
                let to = if back { std::mem::replace(&mut from, span.to()) } else { span.to() };
                match span {
                    Span::Line { .. } => (to, Edge::Line),
                    Span::Arc { center, ccw, .. } => (to, Edge::Arc { center, ccw: ccw != back }),
                    Span::Free { way, .. } => (to, Edge::Free { way: if back { way.reversed() } else { way } }),
                }
            })
            .collect();
        if back {
            steps.reverse();
        }
        steps.into_iter().for_each(|(to, edge)| self.go(to, edge));
    }
}

/// The lines of a pattern, each family with its angle, where it starts and the step to its next line, as `map` lays them.
fn families(file: &mut Groups, map: &Map) -> Result<Vec<Family>, Why> {
    let mut out = Vec::new();
    for _ in 0..file.count(78)? {
        let angle = file.real(53)?;
        let base = Point2::new(file.real(43)?, file.real(44)?);
        let step = Vec2::new(file.real(45)?, file.real(46)?);
        let mut dashes = Vec::new();
        for _ in 0..file.count(79)? {
            dashes.push(file.real(49)?);
        }
        let (own, step) = (turned(angle), map.dir(step));
        let laid = map.dir(own);
        // How much longer a dash gets in a copy that is stretched.
        let longer = laid.length();
        let along = laid * (1.0 / longer);
        out.push(Family {
            angle_deg: if laid == own { angle } else { maths::atan2(along.y, along.x).to_degrees() },
            origin: placed_at(base, map)?.to_vec() * (1.0 / map.scale),
            shift: along.x * step.x + along.y * step.y,
            pitch: along.x * step.y - along.y * step.x,
            dashes: dashes.into_iter().map(|d| d * longer).collect(),
        });
    }
    if out.is_empty() { Err(DAMAGED) } else { Ok(out) }
}
