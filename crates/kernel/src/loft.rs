//! Straight from a flat region to another above it, corner to corner, or to a point: the body, and what each of its faces was
//! made from. Every side is flat: a side of the region runs beside its like above, or up to the point. An outline with another
//! number of corners above it has faces of three corners too (`math::between`).

use crate::body::Body;
use crate::draft::{Draft, DraftFace, Step, Surface, Vertex};
use crate::fault::Fault;
use crate::sweep::{Source, Sweep, sweep};
use ludwig_math::area::{Span, loop_area};
use ludwig_math::between::{self, facets};
use ludwig_math::curve::Plane;
use ludwig_math::tol::{MAX_TOL, Tol};
use ludwig_math::transform::Frame;
use ludwig_math::vec::{Dir2, Dir3, Point2, Point3, Vec3};
use std::fmt;

/// Where the sides go.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Top<'a> {
    /// To a corner for each corner of each ring, in the same order. A single ring may have another number of corners, and run
    /// either way, where neither of the two has an inward one.
    Rings(&'a [Vec<Point2>]),
    /// All to this point, over the region or beside it.
    Point(Point2),
}

/// Why nothing stands between the two. Rings, sides and corners are counted from 0, and told from 1.
#[derive(Clone, Debug, PartialEq)]
pub enum Unlofted {
    /// Not as many rings above, or not as many corners in this one of several.
    Unlike { ring: usize },
    /// Not as many corners above, and an inward or a straight one in one of the two.
    Inward,
    /// An arc, which would lean.
    Round { ring: usize, span: usize },
    /// The side above does not run beside its like, so that the face between them would be twisted: by this much, mm.
    Twisted { ring: usize, span: usize, off: f64 },
    /// A hole cannot end in the same point as the outline.
    Holed,
    /// The side is used up before the top is reached.
    Gone { ring: usize, span: usize },
    /// What it makes is no solid.
    Unsound(Vec<Fault>),
}

impl fmt::Display for Unlofted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let side = |ring: usize, span: usize| match ring {
            0 => format!("side {} of the outline", span + 1),
            _ => format!("side {} of hole {ring}", span + 1),
        };
        match self {
            Unlofted::Unlike { .. } => write!(f, "the two outlines have not as many corners as each other"),
            Unlofted::Inward => {
                write!(f, "the two outlines have not as many corners as each other, and one has an inward one")
            }
            Unlofted::Round { ring, span } => write!(f, "{} is an arc, which cannot lean yet", side(*ring, *span)),
            Unlofted::Twisted { ring, span, off } => {
                write!(
                    f,
                    "{} does not run beside its like above: the face between would be twisted by {off:.2} mm; where both outlines change, change them in one step",
                    side(*ring, *span)
                )
            }
            Unlofted::Holed => write!(f, "a hole cannot run up to the same point as the outline"),
            Unlofted::Gone { ring, span } => {
                write!(f, "{} is used up before the top: lean it less, or make it lower", side(*ring, *span))
            }
            Unlofted::Unsound(faults) => {
                let all: Vec<_> = faults.iter().map(Fault::to_string).collect();
                write!(f, "{}", all.join("; "))
            }
        }
    }
}

impl std::error::Error for Unlofted {}

pub(crate) type Ring = Vec<(Point2, Span)>;

/// Whether the solid lies on the left of a ring as it is given: the outline goes round counter-clockwise, a hole clockwise.
pub(crate) fn forward(ring: &Ring, first: bool) -> bool {
    let (points, spans): (Vec<Point2>, Vec<Span>) = ring.iter().copied().unzip();
    let loose = Tol::new(MAX_TOL).expect("the widest tolerance there is");
    (loop_area(&points, &spans, loose).unwrap_or(0.0) > 0.0) == first
}

/// Leans each side of the region into the solid by `lean` for each mm of the height, or out of it when that is below zero.
/// Without a lean it is [`sweep()`].
pub fn taper(rings: &[Ring], lean: f64, frame: &Frame, height: f64, tol: Tol) -> Result<Sweep, Unlofted> {
    if lean == 0.0 {
        return sweep(rings, frame, height, tol).map_err(Unlofted::Unsound);
    }
    let by = lean * height;
    let mut tops = vec![];
    for (ring, corners) in rings.iter().enumerate() {
        let n = corners.len();
        let sign = if forward(corners, ring == 0) { by } else { -by };
        let way = |i: usize| Dir2::new(corners[(i + 1) % n].0 - corners[i].0);
        let moved = |i: usize| {
            // Without a way on it stays; the checks name the two corners that are one.
            let (Some(a), Some(b)) = (way((i + n - 1) % n), way(i)) else { return corners[i].0 };
            corners[i].0 + (a.perp().vec() + b.perp().vec()) * (sign / (1.0 + a.dot(b)))
        };
        let top: Vec<Point2> = (0..n).map(moved).collect();
        if let Some(span) =
            (0..n).find(|i| way(*i).is_some_and(|w| (top[(i + 1) % n] - top[*i]).dot(w.vec()) <= tol.mm()))
        {
            return Err(Unlofted::Gone { ring, span });
        }
        tops.push(top);
    }
    loft(rings, Top::Rings(&tops), frame, height, tol)
}

/// Goes straight from the region inside `rings` on the frame's plane to `top`, `height` above it. The rings are given as for
/// [`sweep()`], of lines alone, and may run either way.
pub fn loft(rings: &[Ring], top: Top, frame: &Frame, height: f64, tol: Tol) -> Result<Sweep, Unlofted> {
    match top {
        Top::Point(_) if rings.len() > 1 => return Err(Unlofted::Holed),
        Top::Rings(tops) => {
            if let ([ring], [top]) = (rings, tops)
                && ring.len() != top.len()
            {
                return unlike(ring, top, frame, height, tol);
            }
            let alike = |ring: usize| rings.get(ring).map(Vec::len) == tops.get(ring).map(Vec::len);
            if let Some(ring) = (0..rings.len().max(tops.len())).find(|r| !alike(*r)) {
                return Err(Unlofted::Unlike { ring });
            }
        }
        Top::Point(_) => {}
    }
    let (mut draft, mut sources) = (Draft::default(), vec![]);
    let (mut start, mut end) = (vec![], vec![]);
    let rise = frame.z() * height;
    for (ring, corners) in rings.iter().enumerate() {
        if let Some(span) = corners.iter().position(|(_, s)| !matches!(s, Span::Line)) {
            return Err(Unlofted::Round { ring, span });
        }
        let (n, o) = (corners.len(), draft.vertices.len());
        let vertex = |at: Point3| Vertex { at, tol };
        draft.vertices.extend(corners.iter().map(|(p, _)| vertex(frame.at_uv(*p))));
        match top {
            Top::Rings(tops) => draft.vertices.extend(tops[ring].iter().map(|p| vertex(frame.at_uv(*p) + rise))),
            Top::Point(p) => draft.vertices.push(vertex(frame.at_uv(p) + rise)),
        }
        let forward = forward(corners, ring == 0);
        for span in 0..n {
            let next = (span + 1) % n;
            let (a, b) = if forward { (span, next) } else { (next, span) };
            let round = match top {
                Top::Rings(_) => vec![o + a, o + b, o + n + b, o + n + a],
                Top::Point(_) => vec![o + a, o + b, o + n],
            };
            let at: Vec<Point3> = round.iter().map(|v| draft.vertices[*v].at).collect();
            let plane = side(&at, frame);
            let off = at.iter().map(|p| plane.signed_distance(*p).abs()).fold(0.0, f64::max);
            if off > tol.mm() {
                return Err(Unlofted::Twisted { ring, span, off });
            }
            let step = |from: usize| Step { from, arc: None };
            draft
                .faces
                .push(DraftFace { surface: Surface::Plane(plane), loops: vec![round.into_iter().map(step).collect()] });
            sources.push(Source::Side { ring, span });
        }
        let round = |from: usize, up: bool| -> Vec<Step> {
            let mut all: Vec<Step> = (from..from + n).map(|from| Step { from, arc: None }).collect();
            if !up {
                all.reverse();
            }
            all
        };
        start.push(round(o, !forward));
        end.push(round(o + n, forward));
    }
    let o = frame.at_uv(Point2::ORIGIN);
    draft.faces.push(DraftFace { surface: Surface::Plane(Plane::new(o, -frame.z())), loops: start });
    sources.push(Source::Start);
    if let Top::Rings(_) = top {
        draft.faces.push(DraftFace { surface: Surface::Plane(Plane::new(o + rise, frame.z())), loops: end });
        sources.push(Source::End);
    }
    Ok(Sweep { body: Body::new(draft).map_err(Unlofted::Unsound)?, sources })
}

/// Between two outlines that have not as many corners as each other. A face from a side of the upper one is named as ring 1's.
fn unlike(ring: &Ring, top: &[Point2], frame: &Frame, height: f64, tol: Tol) -> Result<Sweep, Unlofted> {
    if let Some(span) = ring.iter().position(|(_, s)| !matches!(s, Span::Line)) {
        return Err(Unlofted::Round { ring: 0, span });
    }
    let foot: Vec<Point2> = ring.iter().map(|(p, _)| *p).collect();
    let (n, rise) = (foot.len(), frame.z() * height);
    let facets = facets(&foot, top, tol).ok_or(Unlofted::Inward)?;
    let (mut draft, mut sources) = (Draft::default(), vec![]);
    let low = foot.iter().map(|p| frame.at_uv(*p));
    draft.vertices.extend(low.chain(top.iter().map(|p| frame.at_uv(*p) + rise)).map(|at| Vertex { at, tol }));
    let step = |from: usize| Step { from, arc: None };
    let (mut start, mut end) = (vec![], vec![]);
    for f in &facets {
        let ([a, b], [c, d]) = (f.foot, f.top.map(|k| n + k));
        let mut round = vec![a, b, d, c];
        round.dedup();
        let at: Vec<Point3> = round.iter().map(|v| draft.vertices[*v].at).collect();
        let surface = Surface::Plane(side(&at, frame));
        draft.faces.push(DraftFace { surface, loops: vec![round.into_iter().map(step).collect()] });
        let (foot, over) = (between::side(f.foot, n), between::side(f.top, top.len()));
        sources.push(match foot {
            Some(span) => Source::Side { ring: 0, span },
            None => Source::Side { ring: 1, span: over.unwrap_or(0) },
        });
        start.extend(foot.map(|_| step(b)));
        end.extend(over.map(|_| step(c)));
    }
    start.reverse();
    let o = frame.at_uv(Point2::ORIGIN);
    draft.faces.push(DraftFace { surface: Surface::Plane(Plane::new(o, -frame.z())), loops: vec![start] });
    draft.faces.push(DraftFace { surface: Surface::Plane(Plane::new(o + rise, frame.z())), loops: vec![end] });
    sources.extend([Source::Start, Source::End]);
    Ok(Sweep { body: Body::new(draft).map_err(Unlofted::Unsound)?, sources })
}

/// The plane of a side, through its first corner: along both of its level edges, and up between them.
fn side(at: &[Point3], frame: &Frame) -> Plane {
    let low = at[1] - at[0];
    // The upper edge runs the other way. The longer the two are together the better they tell the way.
    let level = if let [_, _, b, a] = at { low + (*b - *a) } else { low };
    let above = at[2..].iter().fold(Vec3::ZERO, |sum, p| sum + (*p - at[0])) * (1.0 / (at.len() - 2) as f64);
    // A side of no length has no plane; any serves until the checks name its two corners.
    let normal = Dir3::new(level.cross(above)).unwrap_or(frame.x());
    Plane::new(at[0], normal)
}
