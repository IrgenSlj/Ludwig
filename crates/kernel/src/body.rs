//! A checked body: who joins whom. Vertices and faces keep the draft's numbers; every other index is private.

use crate::check;
use crate::draft::{Draft, Surface, Vertex};
use crate::fault::Fault;
use ludwig_math::curve::Arc3;
use ludwig_math::fitted::Fitted;
use ludwig_math::helix::Helix;
use ludwig_math::oval::OvalArc;
use ludwig_math::vec::Point3;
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
    /// The arc it follows; a straight edge has none.
    pub arc: Option<usize>,
}

/// An arc, and the vertices it starts and ends at.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Arc {
    /// Never a straight one.
    pub curve: Course,
    pub ends: [usize; 2],
}

/// Where an edge runs.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Course {
    Straight([Point3; 2]),
    Round(Arc3),
    Oval(OvalArc),
    Helix(Helix),
    Fitted(Fitted),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Face {
    pub surface: Surface,
    /// The coedges of each loop, the outline first. A loop's are in order, one after another.
    pub loops: Vec<Range<usize>>,
    pub shell: usize,
}

/// A solid: closed shells of flat, cylindrical, turned and rising faces that has passed every check. It never changes;
/// an operation makes another.
#[derive(Clone, Debug, PartialEq)]
pub struct Body {
    pub(crate) vertices: Vec<Vertex>,
    pub(crate) arcs: Vec<Arc>,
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

/// An edge: its vertices, the lower first, the arc it follows if it is not straight, and its faces, first the one that
/// runs from the lower vertex. An arc and its chord, or two halves of a circle, are two edges between the same vertices.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Joint {
    pub ends: [usize; 2],
    pub arc: Option<usize>,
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

    /// The first face that rises as it turns. What cannot take one yet asks this first; without one there is no helix
    /// either.
    pub(crate) fn rising(&self) -> Option<usize> {
        self.faces.iter().position(|f| matches!(f.surface, Surface::Rising(_)))
    }

    /// A vertex, by its number.
    pub fn vertex(&self, vertex: usize) -> Option<Vertex> {
        self.vertices.get(vertex).copied()
    }

    /// Whether a point that is on no face lies in the solid; `None` when it is too near one to tell.
    pub fn contains(&self, p: Point3) -> Option<bool> {
        check::inside(self, p)
    }

    /// Every edge once, by its vertices.
    pub fn joints(&self) -> impl Iterator<Item = Joint> + '_ {
        self.coedges.iter().filter_map(|c| {
            let twin = &self.coedges[c.twin];
            (c.from < twin.from).then_some(Joint { ends: [c.from, twin.from], arc: c.arc, faces: [c.face, twin.face] })
        })
    }

    /// The vertices of one loop, in order.
    pub(crate) fn ring(&self, coedges: &Range<usize>) -> impl Iterator<Item = usize> + '_ {
        self.coedges[coedges.clone()].iter().map(|c| c.from)
    }

    /// Where a coedge's edge runs: an arc as it is stored, whichever way the coedge goes.
    pub(crate) fn course(&self, coedge: usize) -> Course {
        let c = &self.coedges[coedge];
        self.run([c.from, self.coedges[c.next].from], c.arc)
    }

    pub(crate) fn run(&self, ends: [usize; 2], arc: Option<usize>) -> Course {
        match arc {
            Some(a) => self.arcs[a].curve.clone(),
            None => Course::Straight(ends.map(|v| self.vertices[v].at)),
        }
    }

    /// Whether a coedge goes the way its arc is stored.
    pub(crate) fn along(&self, coedge: usize) -> bool {
        let c = &self.coedges[coedge];
        c.arc.is_none_or(|a| self.arcs[a].ends[0] == c.from)
    }
}
