//! Ground over a flat region: the body from a level bottom up to the faces of its surface, each of them flat. Where those meet is
//! worked out before (the 2D kernel's terrain); here they become planes, and the body is checked.

use crate::body::Body;
use crate::draft::{Draft, DraftFace, Step, Surface, Vertex};
use crate::loft::Unlofted;
use crate::sweep::{Source, Sweep};
use ludwig_math::curve::Plane;
use ludwig_math::tol::Tol;
use ludwig_math::vec::{Dir3, Point3, Vec3};

/// The surface of a piece of ground, as numbers of its corners.
#[derive(Clone, Copy, Debug)]
pub struct Cover<'a> {
    /// Where they lie. The corners of the outline come first, in its order, all of them over the bottom.
    pub corners: &'a [Point3],
    /// Each face, counter-clockwise as seen from above.
    pub faces: &'a [Vec<usize>],
    /// For each side of the outline the corners along it, from its first one on.
    pub sides: &'a [Vec<usize>],
}

/// The body between the height `bottom` and the surface over it. All faces of that surface have the one source [`Source::End`].
pub fn ground(cover: &Cover, bottom: f64, tol: Tol) -> Result<Sweep, Unlofted> {
    let Cover { corners, faces, sides } = *cover;
    let n = sides.len();
    let unlike = Unlofted::Unlike { ring: 0 };
    if n < 3 || corners.len() < n || faces.iter().chain(sides).flatten().any(|k| *k >= corners.len()) {
        return Err(unlike);
    }
    let foot = |k: usize| Point3::new(corners[k].x, corners[k].y, bottom);
    let mut draft = Draft::default();
    draft.vertices.extend(corners.iter().copied().chain((0..n).map(foot)).map(|at| Vertex { at, tol }));
    let step = |from: usize| Step { from, arc: None };
    let mut sources = Vec::with_capacity(faces.len() + n + 1);
    for ring in faces {
        let (normal, at) = lie(ring.iter().map(|k| corners[*k])).ok_or(unlike.clone())?;
        let plane = Plane::new(at, normal);
        // A corner of many faces lies on all of them only so nearly.
        for k in ring {
            let off = plane.signed_distance(corners[*k]).abs();
            let v = &mut draft.vertices[*k];
            if off > v.tol.mm() {
                let wide = Tol::new(1.5 * off).filter(|t| t.mm() <= MOST_OFF);
                v.tol = wide.ok_or(Unlofted::Twisted { ring: 0, span: 0, off })?;
            }
        }
        draft
            .faces
            .push(DraftFace { surface: Surface::Plane(plane), loops: vec![ring.iter().copied().map(step).collect()] });
        sources.push(Source::End);
    }
    let round = lie((0..n).map(foot)).ok_or(unlike)?.0;
    let forward = round.vec().z > 0.0;
    for (span, side) in sides.iter().enumerate() {
        let (a, b) = (span, (span + 1) % n);
        let out = (foot(b) - foot(a)).cross(Vec3::new(0.0, 0.0, if forward { 1.0 } else { -1.0 }));
        let Some(out) = Dir3::new(out) else { return Err(Unlofted::Gone { ring: 0, span }) };
        // Along the foot, and back over it.
        let mut ring = vec![step(corners.len() + a), step(corners.len() + b), step(b)];
        ring.extend(side.iter().rev().copied().map(step));
        if !forward {
            ring.reverse();
        }
        draft.faces.push(DraftFace { surface: Surface::Plane(Plane::new(foot(a), out)), loops: vec![ring] });
        sources.push(Source::Side { ring: 0, span });
    }
    let mut under: Vec<Step> = (0..n).map(|k| step(corners.len() + k)).collect();
    if forward {
        under.reverse();
    }
    draft.faces.push(DraftFace { surface: Surface::Plane(Plane::new(foot(0), -Dir3::Z)), loops: vec![under] });
    sources.push(Source::Start);
    Ok(Sweep { body: Body::new(draft).map_err(Unlofted::Unsound)?, sources })
}

/// Which way a flat ring looks, by all its corners, and a place in its middle.
fn lie(ring: impl ExactSizeIterator<Item = Point3> + Clone) -> Option<(Dir3, Point3)> {
    let first = ring.clone().next()?;
    let away = ring.clone().map(|p| p - first);
    let sum = away.clone().zip(away.clone().skip(1)).fold(Vec3::new(0.0, 0.0, 0.0), |s, (a, b)| s + a.cross(b));
    let middle = away.fold(Vec3::new(0.0, 0.0, 0.0), |s, a| s + a) * (1.0 / ring.len() as f64);
    Some((Dir3::new(sum)?, first + middle))
}

/// How far a corner may lie off its faces, mm: more is a fault in the faces, not in the last bits.
const MOST_OFF: f64 = 1e-3;
