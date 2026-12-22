//! A flat region swept straight up: the body, and what each of its faces was made from.

use crate::body::Body;
use crate::draft::{Draft, DraftFace, Vertex};
use crate::fault::Fault;
use ludwig_math::area::polygon_area;
use ludwig_math::curve::Plane;
use ludwig_math::tol::Tol;
use ludwig_math::transform::Frame;
use ludwig_math::vec::{Dir3, Point2};

/// What made a face of a swept body.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Source {
    /// The region itself, where the sweep starts.
    Start,
    /// The region where the sweep ends.
    End,
    /// The span from point `span` to the next of ring `ring`, in the caller's own numbers.
    Side { ring: usize, span: usize },
}

/// A swept body and the source of each face, by the face's number. Two faces never have the same source, however they
/// lie: a name made from it needs no geometry.
#[derive(Clone, Debug, PartialEq)]
pub struct Sweep {
    pub body: Body,
    pub sources: Vec<Source>,
}

/// Sweeps the region inside `rings` along the frame's z, from its plane to `depth` above. The first ring is the outline
/// and the others are holes, in the frame's x and y; each may run either way. The body's checks are the only ones: a
/// ring that crosses itself, a hole outside or a depth that is not positive comes back as their faults.
pub fn sweep(rings: &[Vec<Point2>], frame: &Frame, depth: f64, tol: Tol) -> Result<Sweep, Vec<Fault>> {
    let (mut draft, mut sources) = (Draft::default(), vec![]);
    let (mut start, mut end) = (vec![], vec![]);
    let rise = frame.z() * depth;
    for (ring, points) in rings.iter().enumerate() {
        let (n, o) = (points.len(), draft.vertices.len());
        let low = points.iter().map(|p| Vertex { at: frame.at_uv(*p), tol });
        draft.vertices.extend(low.clone().chain(low.map(|v| Vertex { at: v.at + rise, tol })));
        // Solid on the left: the outline goes round counter-clockwise, a hole clockwise.
        let forward = (polygon_area(points) > 0.0) == (ring == 0);
        for span in 0..n {
            let (a, b) = if forward { (span, (span + 1) % n) } else { ((span + 1) % n, span) };
            let along = draft.vertices[o + b].at - draft.vertices[o + a].at;
            // A span of no length has no side; any plane serves until the checks name its two vertices.
            let normal = Dir3::new(along.cross(frame.z().vec())).unwrap_or(frame.x());
            let plane = Plane::new(draft.vertices[o + a].at, normal);
            draft.faces.push(DraftFace { plane, loops: vec![vec![o + a, o + b, o + n + b, o + n + a]] });
            sources.push(Source::Side { ring, span });
        }
        let round = |level: usize, up: bool| {
            let ids = o + level..o + level + n;
            if up { ids.collect::<Vec<_>>() } else { ids.rev().collect() }
        };
        start.push(round(0, !forward));
        end.push(round(n, forward));
    }
    let o = frame.at_uv(Point2::ORIGIN);
    draft.faces.push(DraftFace { plane: Plane::new(o, -frame.z()), loops: start });
    draft.faces.push(DraftFace { plane: Plane::new(o + rise, frame.z()), loops: end });
    sources.extend([Source::Start, Source::End]);
    Ok(Sweep { body: Body::new(draft)?, sources })
}
