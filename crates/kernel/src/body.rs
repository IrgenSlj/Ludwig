//! A checked body: who joins whom. Vertices and faces keep the draft's numbers; every other index is private.

use crate::check;
use crate::draft::{Draft, Vertex};
use crate::fault::Fault;
use ludwig_math::curve::Plane;
use ludwig_math::vec::Point2;
use std::ops::Range;

/// One directed use of an edge in a face's loop.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Coedge {
    /// The vertex it leaves.
    pub from: usize,
    /// The next use round the loop; it leaves the vertex this one reaches.
    pub next: usize,
    /// The same edge the other way, in the neighbouring face.
    pub twin: usize,
    pub face: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Face {
    pub plane: Plane,
    /// The coedges of each loop, the outline first. A loop's are in order, one after another.
    pub loops: Vec<Range<usize>>,
    pub shell: usize,
}

/// A solid: closed shells of flat faces that has passed every check. It never changes; an operation makes another.
#[derive(Clone, Debug, PartialEq)]
pub struct Body {
    pub(crate) vertices: Vec<Vertex>,
    pub(crate) coedges: Vec<Coedge>,
    pub(crate) faces: Vec<Face>,
    pub(crate) shells: usize,
}

/// How many parts a body has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Counts {
    pub vertices: usize,
    pub edges: usize,
    pub faces: usize,
    /// Holes in faces, over all of them.
    pub holes: usize,
    pub shells: usize,
}

/// An edge: its vertices, the lower first, and its faces, first the one that runs that way.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Joint {
    pub ends: [usize; 2],
    pub faces: [usize; 2],
}

impl Body {
    /// The body a draft describes, or everything the first failing check found. Checks run in order (joins, planes and
    /// clearances, loops, shells), each on what the ones before have settled.
    pub fn new(draft: Draft) -> Result<Body, Vec<Fault>> {
        check::run(draft)
    }

    pub fn counts(&self) -> Counts {
        Counts {
            vertices: self.vertices.len(),
            edges: self.coedges.len() / 2,
            faces: self.faces.len(),
            holes: self.faces.iter().map(|f| f.loops.len() - 1).sum(),
            shells: self.shells,
        }
    }

    /// How many ways lead through the body: 0 for a box, 1 for a frame round an opening. From the count of its parts:
    /// V − E + F − H = 2 (shells − genus).
    pub fn genus(&self) -> usize {
        let c = self.counts();
        (2 * c.shells + c.edges + c.holes - c.vertices - c.faces) / 2
    }

    /// Every edge once, by its vertices.
    pub fn joints(&self) -> impl Iterator<Item = Joint> + '_ {
        self.coedges.iter().filter_map(|c| {
            let twin = &self.coedges[c.twin];
            (c.from < twin.from).then_some(Joint { ends: [c.from, twin.from], faces: [c.face, twin.face] })
        })
    }

    /// The vertices of one loop, in order.
    pub(crate) fn ring(&self, coedges: &Range<usize>) -> impl Iterator<Item = usize> + '_ {
        self.coedges[coedges.clone()].iter().map(|c| c.from)
    }

    /// A face's loops in its plane's own coordinates.
    pub(crate) fn flat(&self, face: &Face) -> Vec<Vec<Point2>> {
        face.loops.iter().map(|l| self.ring(l).map(|v| face.plane.to_uv(self.vertices[v].at)).collect()).collect()
    }
}
