//! Why a draft is no body.

use std::fmt;

/// A part of a draft, in its own numbers. A straight edge is its two vertices, the lower first; a curved one is its arc.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Part {
    Vertex(usize),
    Edge([usize; 2]),
    Arc(usize),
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
    /// The face has no outline, or this loop of it has fewer than three vertices, or two without an arc between
    /// them, or names a vertex or an arc that does not exist.
    Loop { face: usize, ring: usize },
    /// The arc does not run from one of its vertices to the other, an edge that names it has other ends, or none does.
    Arc { arc: usize },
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
    /// The part lies farther from its face's plane or cylinder than its tolerance.
    Off { part: Part, face: usize, by: f64 },
    /// The face, or this loop of it, goes right round its cylinder.
    Round { face: usize, ring: usize },
    /// The turned face is not one patch between two circles round its axis and two meridians.
    Patch { face: usize },
    /// The loop runs the wrong way round for an outline (the first loop) or a hole (any other).
    Turned { face: usize, ring: usize },
    /// The hole lies outside the face's outline or inside another hole.
    Astray { face: usize, ring: usize },
    /// Two parts that do not join meet, or come nearer than their tolerances allow.
    Meet { a: Part, b: Part },
    /// Whether these two parts meet is more than the check can tell: two round surfaces whose axes are
    /// not one, or a turned one and a plane that slants to it.
    Unjudged { a: Part, b: Part },
    /// The two faces have the same vertices, so they lie on each other with nothing between.
    Folded { faces: [usize; 2] },
    /// The shell this face belongs to has its solid on the wrong side: an outer one encloses it, a cavity excludes it.
    InsideOut { face: usize },
    /// The face rises as it turns, which a STEP file does not hold yet. A body may have such a face; only the file is
    /// refused.
    Rising { face: usize },
}

impl Fault {
    /// Order of a report: by kind, then by the parts named. Never by how the check walked the draft.
    pub(crate) fn key(&self) -> (u8, Part, Part) {
        use Part::{Arc, Edge, Face, Vertex};
        match *self {
            Fault::Empty => (0, Face(0), Face(0)),
            Fault::Outside { vertex } => (1, Vertex(vertex), Vertex(vertex)),
            Fault::Unused { vertex } => (2, Vertex(vertex), Vertex(vertex)),
            Fault::Loop { face, ring } => (3, Face(face), Face(ring)),
            Fault::Arc { arc } => (4, Arc(arc), Arc(arc)),
            Fault::Twice { face, vertex } => (5, Face(face), Vertex(vertex)),
            Fault::Open { edge, face } => (6, Edge(edge), Face(face)),
            Fault::SameWay { edge, faces } => (7, Edge(edge), Face(faces[0])),
            Fault::Crowded { edge, ref faces } => (8, Edge(edge), Face(faces[0])),
            Fault::Pinched { vertex, .. } => (9, Vertex(vertex), Vertex(vertex)),
            Fault::Off { part, face, .. } => (10, part, Face(face)),
            Fault::Round { face, ring } => (11, Face(face), Face(ring)),
            Fault::Turned { face, ring } => (12, Face(face), Face(ring)),
            Fault::Astray { face, ring } => (13, Face(face), Face(ring)),
            Fault::Meet { a, b } => (14, a, b),
            Fault::Unjudged { a, b } => (15, a, b),
            Fault::Folded { faces } => (16, Face(faces[0]), Face(faces[1])),
            Fault::InsideOut { face } => (17, Face(face), Face(face)),
            Fault::Patch { face } => (18, Face(face), Face(face)),
            Fault::Rising { face } => (19, Face(face), Face(face)),
        }
    }
}

impl fmt::Display for Part {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Part::Vertex(v) => write!(f, "vertex {v}"),
            Part::Edge([a, b]) => write!(f, "edge {a}-{b}"),
            Part::Arc(n) => write!(f, "arc {n}"),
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
            Fault::Loop { face, ring } => write!(f, "loop {ring} of face {face} does not go round over known vertices"),
            Fault::Arc { arc } => write!(f, "arc {arc} does not join the two vertices of an edge"),
            Fault::Twice { face, vertex } => write!(f, "face {face} passes through vertex {vertex} twice"),
            Fault::Open { edge: e, face } => write!(f, "{} belongs to face {face} alone: the body is open", edge(e)),
            Fault::SameWay { edge: e, faces: [a, b] } => {
                write!(f, "faces {a} and {b} run the same way along {}: one of them faces inwards", edge(e))
            }
            Fault::Crowded { edge: e, faces } => write!(f, "{} faces share {}: {faces:?}", faces.len(), edge(e)),
            Fault::Pinched { vertex, fans } => write!(f, "{fans} parts of the body touch only in vertex {vertex}"),
            Fault::Off { part, face, by } => write!(f, "{part} is {by} mm off the surface of face {face}"),
            Fault::Round { face, ring } => write!(f, "loop {ring} of face {face} goes right round its cylinder"),
            Fault::Patch { face } => write!(
                f,
                "the turned face {face} is not one patch with four sides, nor a ball's with an outline of circles"
            ),
            Fault::Turned { face, ring } => write!(f, "loop {ring} of face {face} runs the wrong way round"),
            Fault::Astray { face, ring } => write!(f, "hole {ring} of face {face} is not a hole in its outline"),
            Fault::Meet { a, b } => write!(f, "{a} and {b} meet, or are nearer than their tolerances"),
            Fault::Unjudged { a, b } => write!(f, "{a} and {b} are too near to tell whether they meet"),
            Fault::Folded { faces: [a, b] } => write!(f, "faces {a} and {b} lie on each other"),
            Fault::InsideOut { face } => write!(f, "the shell of face {face} is inside out"),
            Fault::Rising { face } => write!(f, "face {face} rises as it turns, which a STEP file cannot hold yet"),
        }
    }
}
