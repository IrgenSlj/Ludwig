//! A flat region turned about a line in its plane while it rises: a ramp, the rail of a round stair, a spring.

use crate::body::Body;
use crate::draft::{Bend, Cylinder, Draft, DraftArc, DraftFace, Rising, Step, Surface, Vertex};
use crate::fault::Fault;
use crate::sweep::{Source, Sweep};
use crate::turn::{Laid, Unturned, clear, forward, laid, surface, turn};
use crate::turned::spoke;
use ludwig_math::area::Span;
use ludwig_math::curve::Plane;
use ludwig_math::tol::Tol;
use ludwig_math::transform::Frame;
use ludwig_math::vec::{Dir2, Dir3, Point2, Point3};
use std::f64::consts::{PI, TAU};

/// Turns the region inside `rings` as [`turn`](crate::turn()) does, by `angle` in radians, and lifts it along the axis
/// on the way by `climb` a radian, or lowers it. It may go round many times, as long as one turn clears the next, and
/// keeps off the axis. Each span gives a face for every half turn or part of one: [`Source::Along`].
pub fn wind(
    rings: &[Vec<(Point2, Span)>],
    frame: &Frame,
    axis: [Point2; 2],
    angle: f64,
    climb: f64,
    tol: Tol,
) -> Result<Sweep, Unturned> {
    if !(angle.is_finite() && angle > 0.0 && climb.is_finite()) {
        return Err(Unturned::Angle);
    }
    if climb == 0.0 {
        return turn(rings, frame, axis, Some(angle).filter(|a| *a != TAU), tol);
    }
    let Laid { axis, rings, .. } = laid(rings, frame, axis, tol)?;
    for (ring, (points, spans)) in rings.iter().enumerate() {
        clear(ring, points, spans, tol)?;
        let on = |i: &usize| points[i % points.len()].x == 0.0;
        let mut inmost = (0..points.len()).filter(on);
        if let Some(first) = inmost.next() {
            // A side that lies on it says more than a corner does.
            let span = std::iter::once(first).chain(inmost).find(|i| on(&(i + 1))).unwrap_or(first);
            return Err(Unturned::Inmost { ring, span });
        }
    }
    // A face goes half round at the most, so that none meets itself.
    let pieces = (angle / PI - 1e-9).ceil().max(1.0) as usize;
    let part = angle / pieces as f64;
    let made = |pieces: usize| {
        let mut w = Winding { axis, climb, part, pieces, tol, draft: Draft::default(), sources: vec![] };
        let mut caps: [Vec<Vec<Step>>; 2] = [vec![], vec![]];
        for (ring, (points, spans)) in rings.iter().enumerate() {
            w.ring(ring, points, spans, &mut caps);
        }
        w.finish(caps)
    };
    made(pieces).map_err(|faults| {
        // What is sound for one piece alone is spoilt by the turns above and below it.
        let met = |f: &Fault| matches!(f, Fault::Meet { .. } | Fault::Unjudged { .. });
        if pieces > 1 && faults.iter().all(met) && made(1).is_ok() {
            Unturned::Crowded
        } else {
            Unturned::Unsound(faults)
        }
    })
}

struct Winding {
    axis: Frame,
    climb: f64,
    /// The angle of one piece, and how many there are.
    part: f64,
    pieces: usize,
    tol: Tol,
    draft: Draft,
    sources: Vec<Source>,
}

impl Winding {
    /// A point of the region once it has gone this many pieces, or half ones.
    fn at(&self, p: Point2, pieces: f64) -> Point3 {
        let angle = pieces * self.part;
        self.axis.origin + spoke(&self.axis, angle) * p.x + self.axis.z() * (p.y + self.climb * angle)
    }

    fn arc(&mut self, arc: DraftArc) -> usize {
        self.draft.arcs.push(arc);
        self.draft.arcs.len() - 1
    }

    fn ring(&mut self, ring: usize, points: &[Point2], spans: &[Span], caps: &mut [Vec<Vec<Step>>; 2]) {
        let (n, stops, first) = (points.len(), self.pieces + 1, self.draft.vertices.len());
        // Of each corner a vertex at every stop, and a helix from each to the next.
        let vertex = |corner: usize, stop: usize| first + corner * stops + stop;
        let mut helices = vec![];
        for (i, p) in points.iter().enumerate() {
            for stop in 0..stops {
                self.draft.vertices.push(Vertex { at: self.at(*p, stop as f64), tol: self.tol });
            }
            let bend = Bend::Helix { climb: self.climb };
            let (center, axis) = (self.axis.origin + self.axis.z() * p.y, self.axis.z());
            let all: Vec<usize> = (0..self.pieces)
                .map(|k| {
                    let center = center + axis * (self.climb * k as f64 * self.part);
                    self.arc(DraftArc { center, axis, ends: [vertex(i, k), vertex(i, k + 1)], bend: bend.clone() })
                })
                .collect();
            helices.push(all);
        }
        // Of each span the edge it is at every stop.
        let mut sides: Vec<Vec<Option<usize>>> = vec![];
        for (span, how) in spans.iter().enumerate() {
            let edge = |stop: usize| {
                let Span::Arc { center, ccw } = how else { return None };
                let up = spoke(&self.axis, stop as f64 * self.part).cross(self.axis.z().vec());
                let axis = Dir3::new(if *ccw { up } else { -up })?;
                let ends = [vertex(span, stop), vertex((span + 1) % n, stop)];
                Some(self.arc(DraftArc { center: self.at(*center, stop as f64), axis, ends, bend: Bend::Circle }))
            };
            sides.push((0..stops).map(edge).collect());
        }
        let forward = forward(ring, points, spans);
        for span in 0..n {
            let next = (span + 1) % n;
            let (a, b) = if forward { (span, next) } else { (next, span) };
            let flat = surface(self.axis, [points[a], points[b]], (spans[span], forward), self.tol);
            for piece in 0..self.pieces {
                // On along the first corner's helix, over the span at the far stop, back along the last one's, and over
                // the near stop.
                let l = [
                    (vertex(a, piece), Some(helices[a][piece])),
                    (vertex(a, piece + 1), sides[span][piece + 1]),
                    (vertex(b, piece + 1), Some(helices[b][piece])),
                    (vertex(b, piece), sides[span][piece]),
                ];
                let loops = vec![l.map(|(from, arc)| Step { from, arc }).to_vec()];
                self.draft.faces.push(DraftFace { surface: self.risen(flat, piece), loops });
                self.sources.push(Source::Along { ring, span, piece });
            }
        }
        for (k, loops) in caps.iter_mut().enumerate() {
            let stop = k * self.pieces;
            let step = |corner: usize, span: usize| Step { from: vertex(corner, stop), arc: sides[span][stop] };
            loops.push(if (k == 0) == forward {
                (0..n).map(|i| step(i, i)).collect()
            } else {
                (0..n).rev().map(|i| step(i, (i + n - 1) % n)).collect()
            });
        }
    }

    /// The surface one piece of a span lies on, by the one it would sweep without a rise: an upright one stays a
    /// cylinder, and any other has its middle where the piece has.
    fn risen(&self, flat: Surface, piece: usize) -> Surface {
        let Some(mut of) = flat.round().filter(|_| !matches!(flat, Surface::Cylinder(Cylinder { .. }))) else {
            return flat;
        };
        let middle = piece as f64 + 0.5;
        let foot = self.axis.origin + self.axis.z() * (self.climb * middle * self.part);
        of.axis = Frame::new(foot, self.axis.z(), Dir3::new(spoke(&self.axis, middle * self.part)));
        Surface::Rising(Rising { of, climb: self.climb, tilt: Dir2::X })
    }

    fn finish(mut self, caps: [Vec<Vec<Step>>; 2]) -> Result<Sweep, Vec<Fault>> {
        for (k, loops) in caps.into_iter().enumerate() {
            let angle = (k * self.pieces) as f64 * self.part;
            let aside = self.axis.z().vec().cross(spoke(&self.axis, angle));
            let normal = Dir3::new(if k == 0 { -aside } else { aside }).expect("square to the axis");
            self.draft.faces.push(DraftFace { surface: Surface::Plane(Plane::new(self.axis.origin, normal)), loops });
            self.sources.push(if k == 0 { Source::Start } else { Source::End });
        }
        Ok(Sweep { body: Body::new(self.draft)?, sources: self.sources })
    }
}
