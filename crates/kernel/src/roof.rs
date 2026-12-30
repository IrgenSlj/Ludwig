//! A roof over a flat region: the body under faces that each rise from one side of it, flat, by a slope of their own or upright.
//! Where they meet is worked out before (the 2D kernel's roof); here they become planes, and the body is checked.

use crate::body::Body;
use crate::draft::{Draft, DraftFace, Step, Surface, Vertex};
use crate::loft::{Ring, Unlofted, forward};
use crate::sweep::{Source, Sweep};
use ludwig_math::area::Span;
use ludwig_math::curve::Plane;
use ludwig_math::tol::Tol;
use ludwig_math::transform::Frame;
use ludwig_math::vec::{Dir2, Dir3, Point2};

/// What rises from the side `span` of ring `ring`.
#[derive(Clone, Debug, PartialEq)]
pub struct Pitch {
    pub ring: usize,
    pub span: usize,
    /// How far it goes inward for each mm of height; nought stands upright.
    pub run: f64,
    /// Its outline, counter-clockwise as seen from outside, then its holes the other way, as numbers of the roof's corners.
    pub loops: Vec<Vec<usize>>,
}

/// The body between the region inside `rings` on the frame's plane and the faces over it. The rings are given as for [`sweep()`](crate::sweep()), of
/// lines alone. `corners` are all the corners there are, each where it lies in the plan and how high over it; each corner of the region is one
/// of them, bit for bit.
pub fn roof(
    rings: &[Ring],
    corners: &[(Point2, f64)],
    faces: &[Pitch],
    frame: &Frame,
    tol: Tol,
) -> Result<Sweep, Unlofted> {
    let mut draft = Draft::default();
    let at = |(p, up): &(Point2, f64)| frame.at_uv(*p) + frame.z() * *up;
    draft.vertices.extend(corners.iter().map(|c| Vertex { at: at(c), tol }));
    let step = |from: usize| Step { from, arc: None };
    let (mut sources, mut foot) = (vec![], vec![]);
    for (ring, given) in rings.iter().enumerate() {
        if let Some(span) = given.iter().position(|(_, s)| !matches!(s, Span::Line)) {
            return Err(Unlofted::Round { ring, span });
        }
        let forward = forward(given, ring == 0);
        let n = given.len();
        for face in faces.iter().filter(|f| f.ring == ring && f.span < n) {
            let (a, b) = (given[face.span].0, given[(face.span + 1) % n].0);
            let (a, b) = if forward { (a, b) } else { (b, a) };
            let Some(along) = Dir2::new(b - a) else { return Err(Unlofted::Gone { ring, span: face.span }) };
            // Up and outward: across the side, and so much more up the further it leans in.
            let out = along.perp().vec() * -1.0;
            let flat = frame.at_uv(Point2::ORIGIN + out) - frame.at_uv(Point2::ORIGIN);
            let Some(normal) = Dir3::new(flat + frame.z() * face.run) else {
                return Err(Unlofted::Gone { ring, span: face.span });
            };
            let plane = Plane::new(frame.at_uv(a), normal);
            // A corner of more than three planes lies on all of them only so nearly.
            for k in face.loops.iter().flatten() {
                let Some(v) = draft.vertices.get_mut(*k) else { return Err(Unlofted::Unlike { ring }) };
                let off = plane.signed_distance(v.at).abs();
                if off > v.tol.mm() {
                    let wide = Tol::new(1.5 * off).filter(|t| t.mm() <= MOST_OFF);
                    v.tol = wide.ok_or(Unlofted::Twisted { ring, span: face.span, off })?;
                }
            }
            let loops = face.loops.iter().map(|ring| ring.iter().copied().map(step).collect()).collect();
            draft.faces.push(DraftFace { surface: Surface::Plane(plane), loops });
            sources.push(Source::Side { ring, span: face.span });
        }
        let find = |p: &Point2| corners.iter().position(|(at, up)| *up == 0.0 && at == p);
        let round = given.iter().map(|(p, _)| find(p).map(step)).collect::<Option<Vec<Step>>>();
        let mut round = round.ok_or(Unlofted::Unlike { ring })?;
        if forward {
            round.reverse();
        }
        foot.push(round);
    }
    draft
        .faces
        .push(DraftFace { surface: Surface::Plane(Plane::new(frame.at_uv(Point2::ORIGIN), -frame.z())), loops: foot });
    sources.push(Source::Start);
    Ok(Sweep { body: Body::new(draft).map_err(Unlofted::Unsound)?, sources })
}

/// How far a corner may lie off its faces, mm: more is a fault in the faces, not in the last bits.
const MOST_OFF: f64 = 1e-3;
