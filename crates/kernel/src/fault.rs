//! Why a draft is no body.

use std::fmt;

/// A part of a draft, in its own numbers. An edge is its two vertices, the lower first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Part {
    Vertex(usize),
    Edge([usize; 2]),
    Face(usize),
}

/// One thing wrong with a draft, and the parts it concerns. Lengths are in mm.
#[derive(Clone, Debug, PartialEq)]
pub enum Fault {
    /// There are no faces.
    Empty,
    /// The vertex is not a finite point inside model space.
    Outside { vertex: usize },
    /// No face uses the vertex.
    Unused { vertex: usize },
    /// The face has no outline, or this loop of it has fewer than three vertices or names one that does not exist.
    Loop { face: usize, ring: usize },
    /// The face passes through the vertex more than once.
    Twice { face: usize, vertex: usize },
    /// Only this face uses the edge: the body is open there.
    Open { edge: [usize; 2], face: usize },
    /// Both faces run along the edge the same way, so one of them faces inwards.
    SameWay { edge: [usize; 2], faces: [usize; 2] },
    /// More than two faces use the edge.
    Crowded { edge: [usize; 2], faces: Vec<usize> },
    /// The faces round the vertex make several fans: parts of the body touch in this point alone.
    Pinched { vertex: usize, fans: usize },
    /// The vertex lies farther from its face's plane than its tolerance.
    OffPlane { vertex: usize, face: usize, by: f64 },
    /// The loop runs the wrong way round for an outline (the first loop) or a hole (any other).
    Turned { face: usize, ring: usize },
    /// The hole lies outside the face's outline or inside another hole.
    Astray { face: usize, ring: usize },
    /// Two parts that do not join meet, or come nearer than their tolerances allow.
    Meet { a: Part, b: Part },
    /// The two faces have the same vertices, so they lie on each other with nothing between.
    Folded { faces: [usize; 2] },
    /// The shell this face belongs to has its solid on the wrong side: an outer one encloses it, a cavity excludes it.
    InsideOut { face: usize },
}

impl Fault {
    /// Order of a report: by kind, then by the parts named. Never by how the check walked the draft.
    pub(crate) fn key(&self) -> (u8, Part, Part) {
        use Part::{Edge, Face, Vertex};
        match *self {
            Fault::Empty => (0, Face(0), Face(0)),
            Fault::Outside { vertex } => (1, Vertex(vertex), Vertex(vertex)),
            Fault::Unused { vertex } => (2, Vertex(vertex), Vertex(vertex)),
            Fault::Loop { face, ring } => (3, Face(face), Face(ring)),
            Fault::Twice { face, vertex } => (4, Face(face), Vertex(vertex)),
            Fault::Open { edge, face } => (5, Edge(edge), Face(face)),
            Fault::SameWay { edge, faces } => (6, Edge(edge), Face(faces[0])),
            Fault::Crowded { edge, ref faces } => (7, Edge(edge), Face(faces[0])),
            Fault::Pinched { vertex, .. } => (8, Vertex(vertex), Vertex(vertex)),
            Fault::OffPlane { vertex, face, .. } => (9, Vertex(vertex), Face(face)),
            Fault::Turned { face, ring } => (10, Face(face), Face(ring)),
            Fault::Astray { face, ring } => (11, Face(face), Face(ring)),
            Fault::Meet { a, b } => (12, a, b),
            Fault::Folded { faces } => (13, Face(faces[0]), Face(faces[1])),
            Fault::InsideOut { face } => (14, Face(face), Face(face)),
        }
    }
}

impl fmt::Display for Part {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Part::Vertex(v) => write!(f, "vertex {v}"),
            Part::Edge([a, b]) => write!(f, "edge {a}-{b}"),
            Part::Face(n) => write!(f, "face {n}"),
        }
    }
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let edge = |e: &[usize; 2]| Part::Edge(*e);
        match self {
            Fault::Empty => write!(f, "the body has no faces"),
            Fault::Outside { vertex } => write!(f, "vertex {vertex} is not a point within 10 km of the origin"),
            Fault::Unused { vertex } => write!(f, "no face uses vertex {vertex}"),
            Fault::Loop { face, ring } => write!(f, "loop {ring} of face {face} is not three or more known vertices"),
            Fault::Twice { face, vertex } => write!(f, "face {face} passes through vertex {vertex} twice"),
            Fault::Open { edge: e, face } => write!(f, "{} belongs to face {face} alone: the body is open", edge(e)),
            Fault::SameWay { edge: e, faces: [a, b] } => {
                write!(f, "faces {a} and {b} run the same way along {}: one of them faces inwards", edge(e))
            }
            Fault::Crowded { edge: e, faces } => write!(f, "{} faces share {}: {faces:?}", faces.len(), edge(e)),
            Fault::Pinched { vertex, fans } => write!(f, "{fans} parts of the body touch only in vertex {vertex}"),
            Fault::OffPlane { vertex, face, by } => {
                write!(f, "vertex {vertex} is {by} mm off the plane of face {face}")
            }
            Fault::Turned { face, ring } => write!(f, "loop {ring} of face {face} runs the wrong way round"),
            Fault::Astray { face, ring } => write!(f, "hole {ring} of face {face} is not a hole in its outline"),
            Fault::Meet { a, b } => write!(f, "{a} and {b} meet, or are nearer than their tolerances"),
            Fault::Folded { faces: [a, b] } => write!(f, "faces {a} and {b} lie on each other"),
            Fault::InsideOut { face } => write!(f, "the shell of face {face} is inside out"),
        }
    }
}
