//! A flat region swept straight up: the body, and what each of its faces was made from.

use crate::body::Body;
use crate::draft::{Bend, Cylinder, Draft, DraftArc, DraftFace, Step, Surface, Vertex};
use crate::fault::Fault;
use ludwig_math::area::{Span, loop_area};
use ludwig_math::curve::Plane;
use ludwig_math::tol::{MAX_TOL, Tol};
use ludwig_math::transform::Frame;
use ludwig_math::vec::{Dir3, Point2};

/// What made a face of a swept or a turned body.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Source {
    /// The region itself, where the sweep starts.
    Start,
    /// The region where the sweep ends.
    End,
    /// The span from point `span` to the next of ring `ring`, in the caller's own numbers.
    Side { ring: usize, span: usize },
    /// The same span on the far half of a whole turn.
    Back { ring: usize, span: usize },
    /// The same span along one piece of the path it was carried along; [`climb()`](crate::climb()) says which has two.
    Along { ring: usize, span: usize, piece: usize },
}

/// A swept or turned body and the source of each face, by the face's number. Two faces never have the same source, however they
/// lie: a name made from it needs no geometry.
#[derive(Clone, Debug, PartialEq)]
pub struct Sweep {
    pub body: Body,
    pub sources: Vec<Source>,
}

/// Sweeps the region inside `rings` along the frame's z, from its plane to `depth` above. The first ring is the outline
/// and the others are holes, each by its corners, in the frame's x and y, and how it goes on from there; it may run
/// either way. A circle takes two arcs or more. The body's checks are the only ones: a ring that crosses itself, a hole
/// outside or a depth that is not positive comes back as their faults.
pub fn sweep(rings: &[Vec<(Point2, Span)>], frame: &Frame, depth: f64, tol: Tol) -> Result<Sweep, Vec<Fault>> {
    let (mut draft, mut sources) = (Draft::default(), vec![]);
    let (mut start, mut end) = (vec![], vec![]);
    let rise = frame.z() * depth;
    let loose = Tol::new(MAX_TOL).expect("the widest tolerance there is");
    for (ring, corners) in rings.iter().enumerate() {
        let (n, o) = (corners.len(), draft.vertices.len());
        let (points, spans): (Vec<Point2>, Vec<Span>) = corners.iter().copied().unzip();
        let low = points.iter().map(|p| Vertex { at: frame.at_uv(*p), tol });
        draft.vertices.extend(low.clone().chain(low.map(|v| Vertex { at: v.at + rise, tol })));
        // Solid on the left: the outline goes round counter-clockwise, a hole clockwise. A ring without an area is
        // refused by the checks.
        let forward = (loop_area(&points, &spans, loose).unwrap_or(0.0) > 0.0) == (ring == 0);
        let mut arcs = vec![];
        for span in 0..n {
            let next = (span + 1) % n;
            let (a, b) = if forward { (span, next) } else { (next, span) };
            let surface = match spans[span] {
                Span::Line => {
                    arcs.push(None);
                    let along = draft.vertices[o + b].at - draft.vertices[o + a].at;
                    // A span of no length has no side; any plane serves until the checks name its two vertices.
                    let normal = Dir3::new(along.cross(frame.z().vec())).unwrap_or(frame.x());
                    Surface::Plane(Plane::new(draft.vertices[o + a].at, normal))
                }
                Span::Free { .. } => unreachable!("a profile has lines and arcs"),
                Span::Arc { center, ccw } => {
                    arcs.push(Some(draft.arcs.len()));
                    let axis = if ccw { frame.z() } else { -frame.z() };
                    let foot = frame.at_uv(center);
                    draft.arcs.push(DraftArc { center: foot, axis, ends: [o + span, o + next], bend: Bend::Circle });
                    draft.arcs.push(DraftArc {
                        center: foot + rise,
                        axis,
                        ends: [o + n + span, o + n + next],
                        bend: Bend::Circle,
                    });
                    let axis = Frame::new(foot, frame.z(), Some(frame.x()));
                    Surface::Cylinder(Cylinder { axis, radius: center.distance(points[span]), hollow: ccw != forward })
                }
            };
            let arc = |level: usize| arcs[span].map(|a| a + level);
            let steps = [(o + a, arc(0)), (o + b, None), (o + n + b, arc(1)), (o + n + a, None)];
            draft.faces.push(DraftFace { surface, loops: vec![steps.map(|(from, arc)| Step { from, arc }).to_vec()] });
            sources.push(Source::Side { ring, span });
        }
        let round = |level: usize, up: bool| -> Vec<Step> {
            let step = |v: usize, span: usize| Step { from: o + level * n + v, arc: arcs[span].map(|a| a + level) };
            if up {
                (0..n).map(|i| step(i, i)).collect()
            } else {
                (0..n).rev().map(|i| step(i, (i + n - 1) % n)).collect()
            }
        };
        start.push(round(0, !forward));
        end.push(round(1, forward));
    }
    let o = frame.at_uv(Point2::ORIGIN);
    for (at, normal, loops) in [(o, -frame.z(), start), (o + rise, frame.z(), end)] {
        draft.faces.push(DraftFace { surface: Surface::Plane(Plane::new(at, normal)), loops });
    }
    sources.extend([Source::Start, Source::End]);
    Ok(Sweep { body: Body::new(draft)?, sources })
}
