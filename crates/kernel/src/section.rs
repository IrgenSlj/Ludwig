//! A body cut by a plane: closed loops of straight pieces, each on the face it cuts.
//!
//! The cut is taken just above the plane, on the side its normal points to: a corner within its own tolerance of the
//! plane counts as below. So a plane through a floor, a sill or a head has one meaning, and the loops always close.

use crate::body::Body;
use ludwig_math::area::polygon_area;
use ludwig_math::curve::Plane;
use ludwig_math::sorted::sort_by;
use ludwig_math::vec::{Point3, Vec3};
use std::fmt;

/// One closed loop of a section. Seen with the plane's normal towards the eye, the solid lies on its left: an outline
/// runs counter-clockwise and a hole clockwise.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CutLoop {
    pub points: Vec<Point3>,
    /// The face each piece lies on, by its number: piece `i` runs from point `i` to the next.
    pub faces: Vec<usize>,
}

/// A body's section by a plane, and its area in mm².
#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    pub loops: Vec<CutLoop>,
    pub area: f64,
}

/// The plane passes two joined corners of this face within their tolerances, and these say it goes between them where
/// their places say it does not. Only corners of unlike tolerance can.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unclear {
    pub face: usize,
}

impl fmt::Display for Unclear {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "the plane passes corners of face {} too closely for their tolerances to tell where it cuts",
            self.face
        )
    }
}

impl std::error::Error for Unclear {}

/// Where the plane cuts an edge.
#[derive(Clone, Copy)]
struct Hit {
    /// The lower of the edge's two coedges, so both its faces name it alike.
    edge: usize,
    at: Point3,
    /// How the cut moves along the edge as the plane rises by one.
    drift: Vec3,
    /// Whether this face's loop goes up through the plane here. With the face on its left, that is where a line along
    /// the cut leaves it.
    leaves: bool,
    /// How far from the true cut it may be: the looser tolerance of the edge's ends.
    tol: f64,
}

/// One piece of the section: from the cut it starts at to the edge it ends at.
#[derive(Clone, Copy)]
struct Piece {
    from: Hit,
    to: usize,
    face: usize,
}

impl Body {
    pub fn section(&self, cut: &Plane) -> Result<Section, Unclear> {
        let height: Vec<f64> = self.vertices.iter().map(|v| cut.signed_distance(v.at)).collect();
        let above = |v: usize| height[v] > self.vertices[v].tol.mm();
        // Each cut edge starts the piece in one of its faces and ends the piece in the other.
        let mut pieces: Vec<Option<Piece>> = vec![None; self.coedges.len()];
        for (face, f) in self.faces.iter().enumerate() {
            let Some(plane) = f.surface.plane() else { return Err(Unclear { face }) };
            let mut hits = vec![];
            for i in f.loops.iter().cloned().flatten() {
                let c = &self.coedges[i];
                let (from, to) = (c.from, self.coedges[c.twin].from);
                if above(from) != above(to) {
                    let leaves = above(to);
                    let (low, high) = if leaves { (from, to) } else { (to, from) };
                    let hit = self.hit(low, high, &height).ok_or(Unclear { face })?;
                    hits.push(Hit { edge: i.min(c.twin), leaves, ..hit });
                }
            }
            let Some(&Hit { at: o, .. }) = hits.first() else { continue };
            let along = cut.normal().vec().cross(plane.normal().vec());
            // Cuts at one corner part as the plane rises.
            let key = |h: &Hit| ((h.at - o).dot(along), h.drift.dot(along));
            sort_by(&mut hits, |a, b| {
                let (a, b) = (key(a), key(b));
                a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1))
            });
            // In and out take turns: a checked body keeps its edges far enough apart for rounding never to swap two.
            for pair in hits.chunks_exact(2) {
                debug_assert!(!pair[0].leaves && pair[1].leaves, "face {face}");
                pieces[pair[0].edge] = Some(Piece { from: pair[0], to: pair[1].edge, face });
            }
        }
        let mut section = Section { loops: vec![], area: 0.0 };
        for start in 0..pieces.len() {
            let Some((l, area)) = chain(&mut pieces, start, cut) else { continue };
            section.area += area;
            section.loops.push(l);
        }
        Ok(section)
    }

    /// Where the plane cuts the edge between a vertex below it and one above. Worked out from the lower end, so both
    /// faces of the edge get the same bits; at that end itself when it is within its tolerance of the plane.
    fn hit(&self, low: usize, high: usize, height: &[f64]) -> Option<Hit> {
        let (l, h) = (&self.vertices[low], &self.vertices[high]);
        let rise = height[high] - height[low];
        // Ends of unlike tolerance may count as below and above while they lie the other way round.
        (rise > 0.0).then(|| {
            let on = height[low].abs() <= l.tol.mm();
            let at = if on { l.at } else { l.at.lerp(h.at, -height[low] / rise) };
            let tol = l.tol.mm().max(h.tol.mm());
            Hit { edge: 0, at, drift: (h.at - l.at) * (1.0 / rise), leaves: false, tol }
        })
    }
}

/// Takes the loop that starts at an edge, with its area. `None` when there is none, or the solid only touches the plane
/// there: the loop is no wider than its tolerance.
fn chain(pieces: &mut [Option<Piece>], start: usize, cut: &Plane) -> Option<(CutLoop, f64)> {
    let (mut l, mut at, mut tol, mut length) = (CutLoop::default(), start, 0.0f64, 0.0);
    while let Some(p) = pieces[at].take() {
        // A step of no length, between two edges cut at the corner they share, is no piece.
        if l.points.last() == Some(&p.from.at) {
            l.faces.pop();
        } else {
            length += l.points.last().map_or(0.0, |q| q.distance(p.from.at));
            l.points.push(p.from.at);
        }
        l.faces.push(p.face);
        tol = tol.max(p.from.tol);
        at = p.to;
    }
    if l.points.len() > 1 && l.points.first() == l.points.last() {
        l.points.pop();
        l.faces.pop();
    }
    let flat: Vec<_> = l.points.iter().map(|p| cut.to_uv(*p)).collect();
    let area = polygon_area(&flat);
    (area.abs() > tol * length).then_some((l, area))
}
