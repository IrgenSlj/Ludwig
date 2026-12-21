//! The region under a point (`docs/PLANE.md` 11.4): the face of the arrangement of a sheet's curves that holds the
//! point, as closed paths with its moments, and the exact bytes that carry the question and its answer between two
//! wasm modules (11.4a).
//!
//! The page's drafting module does not link the arrangement. It writes a question with [`ask`]; the analysis module
//! answers it with [`serve`]; the drafting module reads the answer with [`answer`]. Every number crosses as its bits
//! and every loop is rebuilt from the same start and spans, so the page's region is the native one to the bit.

use crate::curve::{Arc, Circle, Curve, Refusal as CurveRefusal, Seg};
use crate::graph::{Graph, Refusal, arrange};
use crate::path::{Path, Span};
use ludwig_math::area::Moments;
use ludwig_math::interval::Box2;
use ludwig_math::tol::Tol;
use ludwig_math::vec::{Point2, Vec2};

/// The bytes' version. Both modules come from one build; a page holding one from another build gets no answer.
const VERSION: u8 = 2;

/// How many open ends a miss names.
const ENDS: usize = 2;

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
    let spans: Vec<Span> = cycle
        .iter()
        .map(|&h| match g.curve(h) {
            Curve::Arc(a) => Span::Arc { center: a.center(), to: a.end(), ccw: a.ccw() },
            c => Span::Line { to: c.ends().expect("an edge has ends").1 },
        })
        .collect();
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
            for path in &r.loops {
                point(&mut w, path.start());
                count(&mut w, path.curves().len());
                for span in path.spans() {
                    match span {
                        Span::Line { to } => {
                            w.push(0);
                            point(&mut w, to);
                        }
                        Span::Arc { center, to, ccw } => {
                            w.push(1);
                            point(&mut w, center);
                            point(&mut w, to);
                            w.push(u8::from(ccw));
                        }
                    }
                }
            }
        }
        Err(Miss::Arrange(refusal)) => {
            w.push(1);
            let (tag, at) = match refusal {
                Refusal::Crowded { at, .. } => (0, at),
                Refusal::MissedTouch { at } => (1, at),
                Refusal::SameCarrier { at } => (2, at),
                Refusal::Faces { at } => (3, at),
            };
            w.push(tag);
            point(&mut w, at);
            if let Refusal::Crowded { near, .. } = refusal {
                near.iter().for_each(|&q| point(&mut w, q));
            }
        }
        Err(Miss::Open(ends)) => {
            w.push(2);
            count(&mut w, ends.len());
            ends.iter().for_each(|&q| point(&mut w, q));
        }
        Err(Miss::InvalidLoop { at, why }) => {
            w.push(3);
            point(&mut w, at);
            w.push(match why {
                CurveRefusal::OutOfSpace => 0,
                CurveRefusal::Degenerate => 1,
                CurveRefusal::OffCircle => 2,
            });
        }
    }
    w
}

/// Reads [`serve`]'s answer to a question asked with `tol`; `None` when the bytes are not from this build.
pub fn answer(bytes: &[u8], tol: Tol) -> Option<Result<Region, Miss>> {
    let mut r = Reader(bytes);
    (r.byte()? == VERSION).then_some(())?;
    let out = match r.byte()? {
        0 => {
            let (origin, area) = (r.point()?, r.num()?);
            let moments = Moments { origin, area, moment: Vec2::new(r.num()?, r.num()?), length: r.num()? };
            let loops = r.list(|r| {
                let start = r.point()?;
                let spans = r.list(|r| match r.byte()? {
                    0 => Some(Span::Line { to: r.point()? }),
                    1 => Some(Span::Arc { center: r.point()?, to: r.point()?, ccw: r.flag()? }),
                    _ => None,
                })?;
                Path::new(start, &spans, tol).ok()
            })?;
            Ok(Region { loops, moments })
        }
        1 => Err(Miss::Arrange(match r.byte()? {
            0 => Refusal::Crowded { at: r.point()?, near: [r.point()?, r.point()?] },
            1 => Refusal::MissedTouch { at: r.point()? },
            2 => Refusal::SameCarrier { at: r.point()? },
            3 => Refusal::Faces { at: r.point()? },
            _ => return None,
        })),
        2 => Err(Miss::Open(r.list(Reader::point)?)),
        3 => Err(Miss::InvalidLoop {
            at: r.point()?,
            why: match r.byte()? {
                0 => CurveRefusal::OutOfSpace,
                1 => CurveRefusal::Degenerate,
                2 => CurveRefusal::OffCircle,
                _ => return None,
            },
        }),
        _ => return None,
    };
    r.0.is_empty().then_some(out)
}

fn question_of(bytes: &[u8]) -> Option<(Tol, Point2, &[u8])> {
    let mut r = Reader(bytes);
    (r.byte()? == VERSION).then_some(())?;
    let tol = Tol::new(r.num()?)?;
    let p = r.point()?;
    Some((tol, p, r.0))
}

fn curves_of(bytes: &[u8]) -> Option<Vec<Curve>> {
    let mut r = Reader(bytes);
    // The curves were checked where they were made; they cross as they are stored.
    let curves = r.list(|r| match r.byte()? {
        0 => Some(Curve::Seg(Seg::stored(r.point()?, r.point()?))),
        1 => Some(Curve::Arc(Arc::stored(r.point()?, r.point()?, r.point()?, r.flag()?, r.num()?, r.num()?))),
        2 => Some(Curve::Circle(Circle::stored(r.point()?, r.num()?))),
        _ => None,
    })?;
    r.0.is_empty().then_some(curves)
}

fn num(w: &mut Vec<u8>, x: f64) {
    w.extend_from_slice(&x.to_le_bytes());
}

fn point(w: &mut Vec<u8>, p: Point2) {
    num(w, p.x);
    num(w, p.y);
}

fn count(w: &mut Vec<u8>, n: usize) {
    w.extend_from_slice(&u32::try_from(n).expect("fewer than 2^32 items").to_le_bytes());
}

/// The unread rest of an answer or a question.
struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (head, rest) = self.0.split_first_chunk::<N>()?;
        self.0 = rest;
        Some(*head)
    }

    fn byte(&mut self) -> Option<u8> {
        self.take::<1>().map(|[b]| b)
    }

    fn flag(&mut self) -> Option<bool> {
        match self.byte()? {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        }
    }

    fn num(&mut self) -> Option<f64> {
        self.take::<8>().map(f64::from_le_bytes)
    }

    fn point(&mut self) -> Option<Point2> {
        Some(Point2::new(self.num()?, self.num()?))
    }

    /// A count, then that many items.
    fn list<T>(&mut self, mut item: impl FnMut(&mut Self) -> Option<T>) -> Option<Vec<T>> {
        let n = u32::from_le_bytes(self.take::<4>()?);
        let mut items = Vec::new();
        for _ in 0..n {
            items.push(item(self)?);
        }
        Some(items)
    }
}
