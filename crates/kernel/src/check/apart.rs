//! No two parts meet but where they join. Vertices, edges and faces that share nothing must be farther apart than
//! their tolerances together; faces that share vertices must share no more than their common edges.
//!
//! Enough, because two faces that met anywhere else would meet along a line whose ends lie on an edge of one of them:
//! there that edge or its end is found on the other face, unless both ends are shared vertices, which
//! [`Meetings::faces`] looks at. Faces overlapping in one plane bound the overlap with edges, found the same way, or
//! are the same face twice.
//!
//! Where two vertices meet, their edges and faces do too. Only the meetings of the smallest parts are reported.

use super::shape::{covers, members};
use crate::body::{Body, Joint};
use crate::fault::{Fault, Part};
use crate::near::{point_segment, segment_segment};
use ludwig_math::interval::Box3;
use ludwig_math::sorted::sort_by;
use ludwig_math::tol::Tol;
use ludwig_math::vec::{Point2, Point3};

struct Meetings<'a> {
    body: &'a Body,
    joints: Vec<Joint>,
    /// Of each face, its loops in its plane and its vertices in order.
    flat: Vec<Vec<Vec<Point2>>>,
    members: Vec<Vec<usize>>,
    faults: Vec<Fault>,
}

/// A part by its place in its own list, with the box its tolerance reaches.
#[derive(Clone, Copy)]
enum Item {
    Vertex(usize),
    Edge(usize),
    Face(usize),
}

pub(super) fn meetings(body: &Body) -> Vec<Fault> {
    let mut joints: Vec<Joint> = body.joints().collect();
    sort_by(&mut joints, |a, b| a.cmp(b));
    let m = Meetings {
        body,
        flat: body.faces.iter().map(|f| body.flat(f)).collect(),
        members: body.faces.iter().map(|f| members(body, f)).collect(),
        joints,
        faults: vec![],
    };
    m.sweep()
}

impl Meetings<'_> {
    /// Every pair of parts whose boxes meet, found by going along x.
    fn sweep(mut self) -> Vec<Fault> {
        let reach = |vs: &[usize]| {
            let around = Box3::around(vs.iter().map(|v| self.body.vertices[*v].at)).expect("a part has a vertex");
            around.expand(self.tol(vs))
        };
        let mut items: Vec<(Item, Box3)> = vec![];
        items.extend((0..self.body.vertices.len()).map(|v| (Item::Vertex(v), reach(&[v]))));
        items.extend(self.joints.iter().enumerate().map(|(e, j)| (Item::Edge(e), reach(&j.ends))));
        items.extend(self.members.iter().enumerate().map(|(f, m)| (Item::Face(f), reach(m))));
        sort_by(&mut items, |a, b| a.1.min.x.total_cmp(&b.1.min.x));
        for (i, (a, near)) in items.iter().enumerate() {
            for (b, _) in items[i + 1..]
                .iter()
                .take_while(|o| o.1.min.x <= near.max.x)
                .filter(|o| near.intersects(o.1, Tol::RESOLUTION))
            {
                self.pair(*a, *b);
            }
        }
        // By the dimensions of the two parts together: 0 for two vertices, 4 for two faces.
        let size = |f: &Fault| match f {
            Fault::Meet { a, b } => [a, b]
                .iter()
                .map(|p| match p {
                    Part::Vertex(_) => 0,
                    Part::Edge(_) => 1,
                    Part::Face(_) => 2,
                })
                .sum(),
            _ => 4,
        };
        let smallest: Option<u8> = self.faults.iter().map(size).min();
        self.faults.retain(|f| Some(size(f)) == smallest);
        self.faults
    }

    fn pair(&mut self, a: Item, b: Item) {
        use Item::{Edge, Face, Vertex};
        match (a, b) {
            (Vertex(v), Vertex(w)) => self.vertices(v.min(w), v.max(w)),
            (Vertex(v), Edge(e)) | (Edge(e), Vertex(v)) => self.vertex_edge(v, self.joints[e].ends),
            (Edge(e), Edge(g)) => self.edges(self.joints[e.min(g)].ends, self.joints[e.max(g)].ends),
            (Vertex(v), Face(f)) | (Face(f), Vertex(v)) => self.vertex_face(v, f),
            (Edge(e), Face(f)) | (Face(f), Edge(e)) => self.edge_face(self.joints[e], f),
            (Face(f), Face(g)) => self.faces(f.min(g), f.max(g)),
        }
    }

    fn at(&self, v: usize) -> Point3 {
        self.body.vertices[v].at
    }

    fn ends(&self, e: [usize; 2]) -> [Point3; 2] {
        e.map(|v| self.at(v))
    }

    /// How far a part may be from its true place, mm: as far as its loosest vertex.
    fn tol(&self, vs: &[usize]) -> f64 {
        vs.iter().fold(0.0, |t, v| self.body.vertices[*v].tol.mm().max(t))
    }

    fn has(&self, face: usize, vertex: usize) -> bool {
        self.members[face].binary_search(&vertex).is_ok()
    }

    fn covers(&self, face: usize, p: Point3) -> bool {
        covers(&self.flat[face], self.body.faces[face].plane.to_uv(p))
    }

    fn meet(&mut self, a: Part, b: Part) {
        self.faults.push(Fault::Meet { a, b });
    }

    fn vertices(&mut self, v: usize, w: usize) {
        if self.at(v).distance(self.at(w)) <= self.tol(&[v]) + self.tol(&[w]) {
            self.meet(Part::Vertex(v), Part::Vertex(w));
        }
    }

    fn vertex_edge(&mut self, v: usize, e: [usize; 2]) {
        if !e.contains(&v) && point_segment(self.at(v), self.ends(e)) <= self.tol(&[v]) + self.tol(&e) {
            self.meet(Part::Vertex(v), Part::Edge(e));
        }
    }

    fn edges(&mut self, e: [usize; 2], g: [usize; 2]) {
        let joined = e.iter().any(|v| g.contains(v));
        if !joined && segment_segment(self.ends(e), self.ends(g)) <= self.tol(&e) + self.tol(&g) {
            self.meet(Part::Edge(e), Part::Edge(g));
        }
    }

    fn vertex_face(&mut self, v: usize, f: usize) {
        let off = self.body.faces[f].plane.signed_distance(self.at(v)).abs();
        if !self.has(f, v) && off <= self.tol(&[v]) + self.tol(&self.members[f]) && self.covers(f, self.at(v)) {
            self.meet(Part::Vertex(v), Part::Face(f));
        }
    }

    /// An edge through a face, or lying across one between two of its vertices.
    fn edge_face(&mut self, j: Joint, f: usize) {
        let [a, b] = self.ends(j.ends);
        let through = match j.ends.map(|v| self.has(f, v)) {
            [true, true] => !j.faces.contains(&f) && self.covers(f, a.lerp(b, 0.5)),
            [false, false] => {
                let [da, db] = [a, b].map(|p| self.body.faces[f].plane.signed_distance(p));
                da * db < 0.0 && self.covers(f, a.lerp(b, da / (da - db)))
            }
            // It leaves the plane at the vertex they share, or lies in it and leaves the face over an edge.
            _ => false,
        };
        if through {
            self.meet(Part::Edge(j.ends), Part::Face(f));
        }
    }

    /// Two faces that cross between two vertices they share, where neither has an edge; or one face twice.
    fn faces(&mut self, f: usize, g: usize) {
        let shared: Vec<usize> = self.members[f].iter().copied().filter(|v| self.has(g, *v)).collect();
        if shared.len() == self.members[f].len() && shared.len() == self.members[g].len() {
            self.faults.push(Fault::Folded { faces: [f, g] });
            return;
        }
        for (i, &v) in shared.iter().enumerate() {
            for &w in &shared[i + 1..] {
                let middle = self.at(v).lerp(self.at(w), 0.5);
                let edge = self.joints.binary_search_by(|j| j.ends.cmp(&[v, w])).is_ok();
                if !edge && self.covers(f, middle) && self.covers(g, middle) {
                    self.meet(Part::Face(f), Part::Face(g));
                }
            }
        }
    }
}
