//! A flat region turned about a line in its plane, all the way round or a part of it: the body, and what each of its faces was
//! made from.

use crate::body::Body;
use crate::draft::{Bend, Cylinder, Draft, DraftArc, DraftFace, Meridian, Step, Surface, Turned, Vertex};
use crate::fault::Fault;
use crate::sweep::{Source, Sweep};
use crate::turned::spoke;
use ludwig_math::area::{Span, arc_sweep, loop_area};
use ludwig_math::curve::{Circle2, Line2, Plane};
use ludwig_math::num::{atan2, normalize_angle};
use ludwig_math::tol::{MAX_TOL, Tol};
use ludwig_math::transform::Frame;
use ludwig_math::vec::{Dir2, Dir3, Point2};
use std::f64::consts::{PI, TAU};
use std::fmt;

/// Why a region cannot be turned about a line. A ring and a span are in the caller's own numbers.
#[derive(Clone, Debug, PartialEq)]
pub enum Unturned {
    /// The two points of the axis are one.
    Axis,
    /// Not an angle above nothing and below a whole turn, or, with a rise, no such angle, or a rise that is no number.
    Angle,
    /// The span reaches over the axis, where the solid would lie in itself.
    Crosses { ring: usize, span: usize },
    /// The arc touches the axis between its ends, so the solid would touch itself in a point.
    Touches { ring: usize, span: usize },
    /// With a rise the region keeps off the axis, and this span lies on it or begins there.
    Inmost { ring: usize, span: usize },
    /// With so little rise one turn runs into the next.
    Crowded,
    /// What it makes is no solid.
    Unsound(Vec<Fault>),
}

/// A span of a ring, counted from one.
struct Side(usize, usize);

impl fmt::Display for Side {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Side(ring, span) = self;
        match ring {
            0 => write!(f, "side {} of the outline", span + 1),
            hole => write!(f, "side {} of hole {hole}", span + 1),
        }
    }
}

impl fmt::Display for Unturned {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Unturned::Axis => write!(f, "the axis has no direction: its two points are one"),
            Unturned::Angle => write!(f, "the angle is not between nothing and a whole turn"),
            Unturned::Crosses { ring, span } => {
                write!(f, "{} reaches over the axis", Side(*ring, *span))
            }
            Unturned::Touches { ring, span } => {
                write!(f, "{} touches the axis between its ends", Side(*ring, *span))
            }
            Unturned::Inmost { ring, span } => {
                write!(f, "{} begins on the axis: with a rise the outline keeps off it", Side(*ring, *span))
            }
            Unturned::Crowded => {
                write!(f, "one turn runs into the next: more rise a turn, or a lower outline, clears it")
            }
            Unturned::Unsound(faults) => {
                let all: Vec<String> = faults.iter().map(ToString::to_string).collect();
                write!(f, "{}", all.join("; "))
            }
        }
    }
}

impl std::error::Error for Unturned {}

/// A corner's vertices at the start of the turn and half round, or at its end; on the axis they are one. And the arcs
/// between them: one, or two for a whole turn.
#[derive(Clone, Copy)]
struct Corner {
    at: [usize; 2],
    round: [usize; 2],
    pole: bool,
}

struct Turning {
    axis: Frame,
    /// The angle of the second vertex of each corner.
    end: f64,
    whole: bool,
    tol: Tol,
    draft: Draft,
    sources: Vec<Source>,
}

/// The axis as a frame whose z runs along it and whose x is where the region lies, and the rings in that half plane.
pub(crate) struct Laid {
    pub axis: Frame,
    pub rings: Vec<(Vec<Point2>, Vec<Span>)>,
}

pub(crate) fn laid(
    rings: &[Vec<(Point2, Span)>],
    frame: &Frame,
    axis: [Point2; 2],
    tol: Tol,
) -> Result<Laid, Unturned> {
    let along = Dir2::new(axis[1] - axis[0]).ok_or(Unturned::Axis)?;
    // Out of the axis on the side where the region lies: by its corners, and by the middle of each bow between two of them.
    let ends = |ring: &Vec<(Point2, Span)>| -> Vec<Point2> {
        let next = ring.iter().cycle().skip(1);
        let bows = ring.iter().zip(next).filter_map(|((a, how), (b, _))| bow(*a, *b, *how));
        ring.iter().map(|(p, _)| *p).chain(bows).collect()
    };
    let far = rings.iter().flat_map(ends).map(|p| (p - axis[0]).dot(-along.perp().vec()));
    let right = far.fold(0.0, |far: f64, d| if d.abs() > far.abs() { d } else { far }) >= 0.0;
    let out = if right { -along.perp() } else { along.perp() };
    let space = |d: Dir2| Dir3::new(frame.x() * d.x() + frame.y() * d.y()).ok_or(Unturned::Axis);
    let half = |p: Point2| Point2::new((p - axis[0]).dot(out.vec()), (p - axis[0]).dot(along.vec()));
    // On the axis within the tolerance is on it. Seen from its other side the region is its own mirror image.
    let snapped = |p: Point2| if p.x.abs() <= tol.mm() { Point2::new(0.0, p.y) } else { p };
    let span = |s: &Span| match *s {
        Span::Line => Span::Line,
        Span::Arc { center, ccw } => Span::Arc { center: snapped(half(center)), ccw: ccw == right },
        Span::Free { .. } => unreachable!("a profile has lines and arcs"),
    };
    let ring = |corners: &Vec<(Point2, Span)>| {
        (corners.iter().map(|(p, _)| snapped(half(*p))).collect(), corners.iter().map(|(_, s)| span(s)).collect())
    };
    Ok(Laid {
        axis: Frame::new(frame.at_uv(axis[0]), space(along)?, Some(space(out)?)),
        rings: rings.iter().map(ring).collect(),
    })
}

/// Refuses a ring that reaches over the axis, or touches it but in a corner.
pub(crate) fn clear(ring: usize, points: &[Point2], spans: &[Span], tol: Tol) -> Result<(), Unturned> {
    for (span, p) in points.iter().enumerate() {
        let q = points[(span + 1) % points.len()];
        let inmost = inmost(*p, q, spans[span]);
        if p.x.min(q.x).min(inmost.unwrap_or(f64::INFINITY)) < -tol.mm() {
            return Err(Unturned::Crosses { ring, span });
        }
        if inmost.is_some_and(|x| x <= tol.mm()) {
            return Err(Unturned::Touches { ring, span });
        }
    }
    Ok(())
}

/// Whether a ring runs with the solid on its left: the outline counter-clockwise, a hole clockwise.
pub(crate) fn forward(ring: usize, points: &[Point2], spans: &[Span]) -> bool {
    let loose = Tol::new(MAX_TOL).expect("the widest tolerance there is");
    (loop_area(points, spans, loose).unwrap_or(0.0) > 0.0) == (ring == 0)
}

/// Turns the region inside `rings` about the line from the first point of `axis` to the second, both in the frame's x and y as
/// the rings are, by `angle` in radians, right-handed about it, or all the way. The first ring is the outline and the others are
/// holes, as for [`sweep`](crate::sweep()). They may touch the axis but not cross it. A span on the axis makes no face, one
/// square to it a flat one, and a whole turn gives every other span two: `Side`, and `Back` on the far half.
pub fn turn(
    rings: &[Vec<(Point2, Span)>],
    frame: &Frame,
    axis: [Point2; 2],
    angle: Option<f64>,
    tol: Tol,
) -> Result<Sweep, Unturned> {
    let laid = laid(rings, frame, axis, tol)?;
    if angle.is_some_and(|a| a.is_nan() || a <= 0.0 || a >= TAU) {
        return Err(Unturned::Angle);
    }
    let mut t = Turning {
        axis: laid.axis,
        end: angle.unwrap_or(PI),
        whole: angle.is_none(),
        tol,
        draft: Draft::default(),
        sources: vec![],
    };
    let mut caps: [Vec<Vec<Step>>; 2] = [vec![], vec![]];
    for (ring, (points, spans)) in laid.rings.iter().enumerate() {
        clear(ring, points, spans, tol)?;
        t.ring(ring, points, spans, &mut caps);
    }
    if !t.whole {
        for (k, loops) in caps.into_iter().enumerate() {
            let aside = t.axis.z().vec().cross(spoke(&t.axis, if k == 0 { 0.0 } else { t.end }));
            let normal = Dir3::new(if k == 0 { -aside } else { aside }).ok_or(Unturned::Axis)?;
            t.draft.faces.push(DraftFace { surface: Surface::Plane(Plane::new(t.axis.origin, normal)), loops });
            t.sources.push(if k == 0 { Source::Start } else { Source::End });
        }
    }
    let body = Body::new(t.draft).map_err(Unturned::Unsound)?;
    Ok(Sweep { body, sources: t.sources })
}

impl Turning {
    fn ring(&mut self, ring: usize, points: &[Point2], spans: &[Span], caps: &mut [Vec<Vec<Step>>; 2]) {
        let n = points.len();
        let forward = forward(ring, points, spans);
        // The middle of a whole disc is no corner of it.
        let ends = |span: usize| {
            let (a, b) = (points[span], points[(span + 1) % n]);
            matches!(spans[span], Span::Arc { .. }) || !self.level(a, b) && a.x.max(b.x) > 0.0
        };
        let kept: Vec<bool> = (0..n).map(|i| !self.whole || ends(i) || ends((i + n - 1) % n)).collect();
        let corners: Vec<Corner> = points.iter().zip(kept).map(|(p, kept)| self.corner(*p, kept)).collect();
        // The arc of a span at the start and at the end of the turn, or half round.
        let mut sides: Vec<[Option<usize>; 2]> = vec![];
        for (span, how) in spans.iter().enumerate() {
            let next = (span + 1) % n;
            let ends = [corners[span], corners[next]];
            sides.push([0, 1].map(|k| match how {
                Span::Line | Span::Free { .. } => None,
                Span::Arc { center, ccw } => {
                    let angle = [0.0, self.end][k];
                    let up = spoke(&self.axis, angle).cross(self.axis.z().vec());
                    let axis = Dir3::new(if *ccw { up } else { -up }).unwrap_or(self.axis.x());
                    let center = self.at(*center, angle);
                    Some(self.arc(DraftArc { center, axis, ends: ends.map(|c| c.at[k]), bend: Bend::Circle }))
                }
            }));
        }
        for span in 0..n {
            let next = (span + 1) % n;
            let (a, b) = if forward { (span, next) } else { (next, span) };
            self.side(
                (ring, span),
                [points[a], points[b]],
                [corners[a], corners[b]],
                (spans[span], forward),
                sides[span],
            );
        }
        for (k, loops) in caps.iter_mut().enumerate() {
            let step = |v: usize, span: usize| Step { from: corners[v].at[k], arc: sides[span][k] };
            loops.push(if (k == 0) == forward {
                (0..n).map(|i| step(i, i)).collect()
            } else {
                (0..n).rev().map(|i| step(i, (i + n - 1) % n)).collect()
            });
        }
    }

    fn at(&self, p: Point2, angle: f64) -> ludwig_math::vec::Point3 {
        // Half round is the other way to the last bit.
        let out = if angle == PI { -self.axis.x().vec() } else { spoke(&self.axis, angle) };
        self.axis.origin + out * p.x + self.axis.z() * p.y
    }

    fn arc(&mut self, arc: DraftArc) -> usize {
        self.draft.arcs.push(arc);
        self.draft.arcs.len() - 1
    }

    fn level(&self, a: Point2, b: Point2) -> bool {
        (b.y - a.y).abs() <= self.tol.mm()
    }

    /// A corner off the axis is always a vertex, one on it when it is `kept`.
    fn corner(&mut self, p: Point2, kept: bool) -> Corner {
        let first = self.draft.vertices.len();
        if p.x == 0.0 && !kept {
            return Corner { at: [first; 2], round: [0; 2], pole: true };
        }
        self.draft.vertices.push(Vertex { at: self.at(p, 0.0), tol: self.tol });
        if p.x == 0.0 {
            return Corner { at: [first; 2], round: [0; 2], pole: true };
        }
        self.draft.vertices.push(Vertex { at: self.at(p, self.end), tol: self.tol });
        let (at, center, axis) = ([first, first + 1], self.at(Point2::new(0.0, p.y), 0.0), self.axis.z());
        let there = self.arc(DraftArc { center, axis, ends: at, bend: Bend::Circle });
        let back = if self.whole {
            self.arc(DraftArc { center, axis, ends: [at[1], at[0]], bend: Bend::Circle })
        } else {
            there
        };
        Corner { at, round: [there, back], pole: false }
    }

    /// The faces of one span from `a` to `b`, the solid on its left.
    fn side(
        &mut self,
        (ring, span): (usize, usize),
        [a, b]: [Point2; 2],
        [p, q]: [Corner; 2],
        (how, forward): (Span, bool),
        sides: [Option<usize>; 2],
    ) {
        let level = matches!(how, Span::Line) && self.level(a, b);
        if matches!(how, Span::Line) && p.pole && q.pole {
            return;
        }
        let surface = if level {
            let normal = if b.x > a.x { -self.axis.z() } else { self.axis.z() };
            Surface::Plane(Plane::new(self.at(Point2::new(0.0, a.y), 0.0), normal))
        } else {
            surface(self.axis, [a, b], (how, forward), self.tol)
        };
        // Round at one corner from its vertex `k`, and back.
        let round = |c: Corner, k: usize, on: bool| {
            let from = c.at[if on { k } else { 1 - k }];
            (!c.pole).then_some(Step { from, arc: Some(c.round[k]) })
        };
        if level && self.whole {
            let whole = |c: Corner, on: bool| -> Vec<Step> {
                (if on { [0, 1] } else { [1, 0] }).into_iter().filter_map(|k| round(c, k, on)).collect()
            };
            // The wider circle is the outline. The face looks down when the span leads outwards, and is then on its left.
            let (first, last) = (whole(p, true), whole(q, false));
            let loops = if b.x > a.x { [last, first] } else { [first, last] };
            let loops = loops.into_iter().filter(|l| !l.is_empty()).collect();
            self.draft.faces.push(DraftFace { surface, loops });
            self.sources.push(Source::Side { ring, span });
            return;
        }
        for k in 0..if self.whole { 2 } else { 1 } {
            // On round the first corner, along the span at the far side, back round the last, and back along the near side.
            let l = [
                round(p, k, true),
                Some(Step { from: p.at[1 - k], arc: sides[1 - k] }),
                round(q, k, false),
                Some(Step { from: q.at[k], arc: sides[k] }),
            ];
            self.draft.faces.push(DraftFace { surface, loops: vec![l.into_iter().flatten().collect()] });
            self.sources.push(if k == 0 { Source::Side { ring, span } } else { Source::Back { ring, span } });
        }
    }
}

/// What a span from `a` to `b` sweeps round the axis, the solid on its left; `forward` says whether it was drawn that
/// way.
pub(crate) fn surface(axis: Frame, [a, b]: [Point2; 2], (how, forward): (Span, bool), tol: Tol) -> Surface {
    match how {
        Span::Line if (b.x - a.x).abs() <= tol.mm() => {
            Surface::Cylinder(Cylinder { axis, radius: a.x, hollow: b.y < a.y })
        }
        _ => Surface::Turned(Turned { axis, meridian: meridian([a, b], (how, forward)) }),
    }
}

/// The same span as a curve in the half plane out of the axis.
pub(crate) fn meridian([a, b]: [Point2; 2], (how, forward): (Span, bool)) -> Meridian {
    match how {
        // A span of no length has no direction; any serves until the checks name its two vertices.
        Span::Line => Meridian::Line(Line2::through(a, b).unwrap_or(Line2 { origin: a, dir: Dir2::Y })),
        Span::Free { .. } => unreachable!("a profile has lines and arcs"),
        Span::Arc { center, ccw } => {
            let circle = Circle2 { center, radius: center.distance(a) };
            Meridian::Arc { circle, ccw: ccw == forward }
        }
    }
}

/// The middle of an arc: one that runs counter-clockwise lies on the right of the way from its start to its end.
fn bow(a: Point2, b: Point2, how: Span) -> Option<Point2> {
    let Span::Arc { center, ccw } = how else { return None };
    let right = -Dir2::new(b - a)?.perp();
    Some(center + if ccw { right } else { -right }.vec() * center.distance(a))
}

/// How near the axis an arc comes between its ends, or how far beyond; `None` when one of its ends is nearest.
fn inmost(a: Point2, b: Point2, how: Span) -> Option<f64> {
    let Span::Arc { center, ccw } = how else { return None };
    let from = if ccw { a } else { b };
    let turned = normalize_angle(PI - atan2(from.y - center.y, from.x - center.x));
    (turned > 0.0 && turned < arc_sweep(a, b, center, ccw).abs()).then(|| center.x - center.distance(a))
}
