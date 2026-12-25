//! The region under a point (`docs/PLANE.md` 11.4): the face of the arrangement of a sheet's curves that holds the
//! point, as closed paths with its moments, and the exact bytes that carry the question and its answer between two
//! wasm modules (11.4a).
//!
//! The page's drafting module does not link the arrangement. It writes a question with [`ask`]; the analysis module
//! answers it with [`serve`]; the drafting module reads the answer with [`answer`]. Every number crosses as its bits
//! and every loop is rebuilt from the same start and spans, so the page's region is the native one to the bit.

use crate::bytes::{Reader, arrangement, count, num, point, refusal, spans, way};
use crate::curve::{Arc, Circle, Curve, Free, Refusal as CurveRefusal, Seg};
use crate::graph::{Graph, Refusal, arrange};
use crate::hit::{Hit, hits};
use crate::path::{Path, Span};
use ludwig_math::area::Moments;
use ludwig_math::interval::Box2;
use ludwig_math::tol::Tol;
use ludwig_math::vec::{Point2, Vec2};

/// The bytes' version, and the mark of a region question: [`crate::offset`] and [`crate::shapes`] have 3 and 4. Both
/// modules come from one build; a page holding one from another build gets no answer.
const VERSION: u8 = 5;

/// How many open ends a miss names: as many gaps as [`bridges`] can close round one point.
const ENDS: usize = 32;

/// How much farther along a curve than the gap itself it may meet another and still be taken to run past it there.
const PAST: f64 = 4.0;

/// The face under a point.
#[derive(Debug, PartialEq)]
pub struct Region {
    /// The outline counter-clockwise, then each hole clockwise, every span as the arrangement cut it.
    pub loops: Vec<Path>,
    /// Area, centroid and perimeter, net of the holes.
    pub moments: Moments,
}

/// Why a point has no region.
#[derive(Debug, PartialEq)]
pub enum Miss {
    /// The curves have no arrangement.
    Arrange(Refusal),
    /// An edge ending at `at` fails the path's curve check after the graph joins its vertices.
    InvalidLoop { at: Point2, why: CurveRefusal },
    /// The point is in no face; the open ends nearest it, where a region leaks.
    Open(Vec<Point2>),
}

/// The face of `curves`' arrangement that holds `p`.
pub fn find(curves: &[Curve], p: Point2, tol: Tol) -> Result<Region, Miss> {
    let g = arrange(curves, tol).map_err(Miss::Arrange)?;
    locate(&g, g.face_at(p), p, tol)
}

/// The straight pieces that close the gaps of `curves` no wider than `gap`: from each of these open ends to the open end
/// nearest it, or else to the nearest curve. An end that only runs a little past a curve leaves no gap there.
pub fn bridges(curves: &[Curve], ends: &[Point2], gap: f64, tol: Tol) -> Vec<Seg> {
    let ends_of = |c: &Curve| c.ends().map(|(a, b)| [a, b]);
    let owner = |e: Point2| {
        curves.iter().position(|c| ends_of(c).is_some_and(|ab| ab.iter().any(|p| p.distance(e) <= 2.0 * tol.mm())))
    };
    let owned: Vec<(Point2, usize)> = ends.iter().filter_map(|&e| Some((e, owner(e)?))).collect();
    let past = |e: Point2, a: usize, b: usize| {
        let near = |p: Point2| p.distance(e) <= PAST * gap;
        a != b
            && hits(&curves[a], &curves[b], tol).iter().any(|h| match h {
                Hit::Cross { at, .. } | Hit::Touch { at, .. } => near(*at),
                Hit::Overlap { at, .. } => at.iter().any(|p| near(*p)),
            })
    };
    let mut out: Vec<Seg> = Vec::new();
    for &(e, own) in &owned {
        let closer = |to: Option<Point2>, p: Point2, k: usize| {
            let d = p.distance(e);
            let gap = d <= gap && d > tol.mm() && to.is_none_or(|q| d < q.distance(e)) && !past(e, own, k);
            if gap { Some(p) } else { to }
        };
        // The two ends of one short piece are no gap.
        let apart = |k: usize| k != own || curves[k].length() > PAST * gap;
        let end = owned.iter().filter(|(_, k)| apart(*k)).fold(None, |to, &(p, k)| closer(to, p, k));
        let to = end.or_else(|| {
            let by =
                |b: Box2| e.x >= b.min.x - gap && e.x <= b.max.x + gap && e.y >= b.min.y - gap && e.y <= b.max.y + gap;
            let near = curves.iter().enumerate().filter(|(k, c)| *k != own && by(c.bbox()));
            near.fold(None, |to, (k, c)| c.nearest(e).map_or(to, |(_, p)| closer(to, p, k)))
        });
        let new = |p: &Point2| !out.iter().any(|s| s.a() == *p && s.b() == e);
        out.extend(to.filter(new).and_then(|p| Seg::new(e, p, tol).ok()));
    }
    out
}

fn locate(g: &Graph, face: Option<usize>, p: Point2, tol: Tol) -> Result<Region, Miss> {
    let Some(face) = face else {
        return Err(Miss::Open(g.open_ends(p).into_iter().take(ENDS).map(|v| g.vertices[v]).collect()));
    };
    let f = &g.faces[face];
    let loops =
        std::iter::once(&f.boundary).chain(&f.holes).map(|cycle| closed(g, cycle, tol)).collect::<Result<_, _>>()?;
    Ok(Region { loops, moments: g.measure(face) })
}

fn closed(g: &Graph, cycle: &[usize], tol: Tol) -> Result<Path, Miss> {
    let start = g.vertices[g.origin(cycle[0])];
    let spans: Vec<Span> = cycle.iter().map(|&h| Span::of(&g.curve(h))).collect();
    // Both ends can move during arrangement. Recheck the writable curve at the original tolerance.
    Path::new(start, &spans, tol)
        .map_err(|e| Miss::InvalidLoop { at: spans.get(e.span).map_or(start, Span::to), why: e.why })
}

/// The question for [`serve`]: the face of `curves` under `p`.
pub fn ask(curves: &[Curve], p: Point2, tol: Tol) -> Vec<u8> {
    let mut w = vec![VERSION];
    num(&mut w, tol.mm());
    point(&mut w, p);
    count(&mut w, curves.len());
    for c in curves {
        match c {
            Curve::Seg(s) => {
                w.push(0);
                point(&mut w, s.a());
                point(&mut w, s.b());
            }
            Curve::Arc(a) => {
                w.push(1);
                for q in [a.center(), a.start(), a.end()] {
                    point(&mut w, q);
                }
                w.push(u8::from(a.ccw()));
                num(&mut w, a.radius());
                num(&mut w, a.sweep());
            }
            Curve::Circle(c) => {
                w.push(2);
                point(&mut w, c.center());
                num(&mut w, c.radius());
            }
            Curve::Free(c) => {
                w.push(3);
                point(&mut w, c.start());
                way(&mut w, c.way());
                point(&mut w, c.end());
                num(&mut w, c.from());
                num(&mut w, c.sweep());
            }
        }
    }
    w
}

/// Answers a question from [`ask`]: the analysis module's whole work. A question it cannot read gets no bytes.
pub fn serve(question: &[u8]) -> Vec<u8> {
    let Some((tol, p, geometry)) = question_of(question) else { return Vec::new() };
    let Some(curves) = curves_of(geometry) else { return Vec::new() };
    reply(find(&curves, p, tol))
}

/// One arrangement for the latest question's exact geometry and tolerance. The cursor is read on every call.
#[derive(Default)]
pub struct Cache {
    current: Option<Cached>,
}

struct Cached {
    tol: Tol,
    geometry: Vec<u8>,
    arrangement: Result<(Graph, Vec<Box2>), Refusal>,
}

impl Cache {
    pub fn serve(&mut self, question: &[u8]) -> Vec<u8> {
        let Some((tol, p, geometry)) = question_of(question) else { return Vec::new() };
        let cached = match &mut self.current {
            Some(cached) if cached.tol == tol && cached.geometry == geometry => cached,
            slot => {
                let Some(curves) = curves_of(geometry) else { return Vec::new() };
                *slot = None;
                let arrangement = arrange(&curves, tol).map(|graph| {
                    let bounds = graph.face_bounds().collect();
                    (graph, bounds)
                });
                slot.insert(Cached { tol, geometry: geometry.to_vec(), arrangement })
            }
        };
        reply(match &cached.arrangement {
            Ok((g, bounds)) => locate(g, g.face_at_where(p, |i| bounds[i].contains(p, tol)), p, tol),
            Err(refusal) => Err(Miss::Arrange(*refusal)),
        })
    }
}

fn reply(found: Result<Region, Miss>) -> Vec<u8> {
    let mut w = vec![VERSION];
    match found {
        Ok(r) => {
            w.push(0);
            let m = r.moments;
            for x in [m.origin.x, m.origin.y, m.area, m.moment.x, m.moment.y, m.length] {
                num(&mut w, x);
            }
            count(&mut w, r.loops.len());
            r.loops.iter().for_each(|path| spans(&mut w, path));
        }
        Err(Miss::Arrange(refusal)) => {
            w.push(1);
            arrangement(&mut w, refusal);
        }
        Err(Miss::Open(ends)) => {
            w.push(2);
            count(&mut w, ends.len());
            ends.iter().for_each(|&q| point(&mut w, q));
        }
        Err(Miss::InvalidLoop { at, why }) => {
            w.push(3);
            point(&mut w, at);
            refusal(&mut w, why);
        }
    }
    w
}

/// Reads [`serve`]'s answer to a question asked with `tol`; `None` when the bytes are not from this build.
pub fn answer(bytes: &[u8], tol: Tol) -> Option<Result<Region, Miss>> {
    let mut r = Reader::new(bytes);
    (r.byte()? == VERSION).then_some(())?;
    let out = match r.byte()? {
        0 => {
            let (origin, area) = (r.point()?, r.num()?);
            let moments = Moments { origin, area, moment: Vec2::new(r.num()?, r.num()?), length: r.num()? };
            let loops = r.list(|r| r.spans(tol))?;
            Ok(Region { loops, moments })
        }
        1 => Err(Miss::Arrange(r.arrangement()?)),
        2 => Err(Miss::Open(r.list(Reader::point)?)),
        3 => Err(Miss::InvalidLoop { at: r.point()?, why: r.refusal()? }),
        _ => return None,
    };
    r.done(out)
}

fn question_of(bytes: &[u8]) -> Option<(Tol, Point2, &[u8])> {
    let mut r = Reader::new(bytes);
    (r.byte()? == VERSION).then_some(())?;
    let tol = Tol::new(r.num()?)?;
    let p = r.point()?;
    Some((tol, p, r.rest()))
}

fn curves_of(bytes: &[u8]) -> Option<Vec<Curve>> {
    let mut r = Reader::new(bytes);
    // The curves were checked where they were made; they cross as they are stored.
    let curves = r.list(|r| match r.byte()? {
        0 => Some(Curve::Seg(Seg::stored(r.point()?, r.point()?))),
        1 => Some(Curve::Arc(Arc::stored(r.point()?, r.point()?, r.point()?, r.flag()?, r.num()?, r.num()?))),
        2 => Some(Curve::Circle(Circle::stored(r.point()?, r.num()?))),
        3 => Some(Curve::Free(Free::stored(r.point()?, r.way()?, r.point()?, r.num()?, r.num()?))),
        _ => None,
    })?;
    r.done(curves)
}
