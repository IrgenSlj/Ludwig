//! The parts of a body as the checks and the booleans look at them: edges once, faces in their own coordinates, how loose each is.

use crate::body::{Body, Course, Joint};
use crate::draft::Surface;
use crate::fault::Part;
use crate::surface::{Chart, Flat, covers};
use ludwig_math::interval::Box3;
use ludwig_math::sorted::sort_by;
use ludwig_math::vec::Point3;

/// A part of a body; an edge by its place in [`Parts::joints`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum On {
    Vertex(usize),
    Edge(usize),
    Face(usize),
}

impl On {
    /// Its dimension: 0 for a vertex, 2 for a face.
    pub fn size(self) -> usize {
        match self {
            On::Vertex(_) => 0,
            On::Edge(_) => 1,
            On::Face(_) => 2,
        }
    }
}

/// A body with what is asked of it again and again.
pub(crate) struct Parts<'a> {
    pub body: &'a Body,
    pub joints: Vec<Joint>,
    /// The joint each coedge is a use of.
    pub joint: Vec<usize>,
    pub flat: Vec<Vec<Flat>>,
    /// How far a face may be from its true place, mm.
    pub loose: Vec<f64>,
    round: Vec<Vec<usize>>,
}

impl<'a> Parts<'a> {
    pub fn new(body: &'a Body) -> Self {
        let mut uses = vec![];
        for (c, it) in body.coedges.iter().enumerate() {
            let twin = &body.coedges[it.twin];
            if it.from < twin.from {
                uses.push((Joint { ends: [it.from, twin.from], arc: it.arc, faces: [it.face, twin.face] }, c));
            }
        }
        sort_by(&mut uses, Ord::cmp);
        let (mut joint, mut round) = (vec![0; body.coedges.len()], vec![vec![]; body.vertices.len()]);
        for (e, (j, c)) in uses.iter().enumerate() {
            (joint[*c], joint[body.coedges[*c].twin]) = (e, e);
            j.ends.iter().for_each(|v| round[*v].push(e));
        }
        let joints = uses.into_iter().map(|u| u.0).collect();
        let tol = |v: usize| body.vertices[v].tol.mm();
        let loose = |f: &crate::body::Face| {
            f.loops.iter().cloned().flatten().map(|c| tol(body.coedges[c].from)).fold(0.0, f64::max)
        };
        let flat = body.faces.iter().map(|f| body.flat(f)).collect();
        Parts { body, joints, joint, flat, loose: body.faces.iter().map(loose).collect(), round }
    }

    pub fn course(&self, e: usize) -> Course {
        self.body.run(self.joints[e].ends, self.joints[e].arc)
    }

    pub fn tol(&self, on: On) -> f64 {
        let of = |v: usize| self.body.vertices[v].tol.mm();
        match on {
            On::Vertex(v) => of(v),
            On::Edge(e) => self.joints[e].ends.map(of).into_iter().fold(0.0, f64::max),
            On::Face(f) => self.loose[f],
        }
    }

    pub fn part(&self, on: On) -> Part {
        match on {
            On::Vertex(v) => Part::Vertex(v),
            On::Edge(e) => self.joints[e].arc.map_or(Part::Edge(self.joints[e].ends), Part::Arc),
            On::Face(f) => Part::Face(f),
        }
    }

    /// The faces a part belongs to.
    pub fn faces(&self, on: On) -> Vec<usize> {
        let mut all: Vec<usize> = match on {
            On::Vertex(v) => self.round[v].iter().flat_map(|e| self.joints[*e].faces).collect(),
            On::Edge(e) => self.joints[e].faces.to_vec(),
            On::Face(f) => vec![f],
        };
        sort_by(&mut all, usize::cmp);
        all.dedup();
        all
    }

    /// Whether the smaller part belongs to the larger.
    pub fn holds(&self, large: On, small: On) -> bool {
        match (large, small) {
            (On::Edge(e), On::Vertex(v)) => self.joints[e].ends.contains(&v),
            (On::Face(f), On::Vertex(_) | On::Edge(_)) => self.faces(small).contains(&f),
            _ => large == small,
        }
    }

    pub fn covers(&self, f: usize, p: Point3) -> bool {
        covers(&self.body.faces[f].surface, &self.flat[f], p)
    }

    /// Whether a face lies on one side of a plane, and off it.
    pub fn beyond(&self, f: usize, plane: &Surface, limit: f64) -> bool {
        let Some(p) = plane.plane() else { return false };
        let n = p.normal().vec();
        let (low, high) = self.body.reach(&self.body.faces[f], &self.flat[f], n);
        let level = p.origin().to_vec().dot(n);
        low > level + limit || high < level - limit
    }

    pub fn chart(&self, f: usize) -> Chart<'_> {
        Chart::new(&self.body.faces[f].surface, &self.flat[f][0])
    }

    /// The parts and the boxes their tolerances reach: vertices, then edges, then faces.
    pub fn boxes(&self) -> Vec<(On, Box3)> {
        let vertices = (0..self.body.vertices.len())
            .map(|v| (On::Vertex(v), Box3::around([self.body.vertices[v].at]).expect("a point")));
        let edges = (0..self.joints.len()).map(|e| (On::Edge(e), self.course(e).bounds()));
        let faces = self.body.faces.iter().enumerate().map(|(i, f)| {
            if let Surface::Turned(_) = f.surface {
                return (On::Face(i), self.body.face_box(f, &self.flat[i]));
            }
            let edges = f.loops.iter().cloned().flatten().map(|c| self.body.course(c).bounds());
            (On::Face(i), edges.reduce(Box3::union).expect("a face has edges"))
        });
        vertices.chain(edges).chain(faces).map(|(on, b)| (on, b.expand(self.tol(on)))).collect()
    }
}
