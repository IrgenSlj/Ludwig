//! No two parts meet but where they join. Vertices, edges and faces that share nothing must be farther apart than
//! their tolerances together; faces that share vertices must share no more than their common edges.
//!
//! Enough, because two faces that met anywhere else would meet along a line whose ends lie on an edge of one of them:
//! there that edge or its end is found on the other face, unless both ends are shared vertices, which
//! [`Meetings::faces`] looks at. Faces overlapping in one plane bound the overlap with edges, found the same way, or
//! are the same face twice.
//!
//! A plane and a cylinder's face meet in such lines too: straight ones, or a curve that would have to go right round to
//! close, and no face does. So do two cylinders whose axes are parallel. Two others may meet in a loop inside both faces
//! that no edge finds, so those are refused by name when they come near.
//!
//! Where two vertices meet, their edges and faces do too. Only the meetings of the smallest parts are reported.

use super::shape::members;
use super::through::{Way, leaves, meets};
use crate::body::{Body, Course, Joint};
use crate::draft::Surface;
use crate::fault::{Fault, Part};
use crate::near::{again, nears};
use crate::surface::{Flat, covers, parallel, rolled};
use ludwig_math::interval::Box3;
use ludwig_math::sorted::sort_by;
use ludwig_math::tol::Tol;
use ludwig_math::vec::{Point2, Point3};
use std::f64::consts::PI;

struct Meetings<'a> {
    body: &'a Body,
    joints: Vec<Joint>,
    /// Of each face, its loops in its own coordinates, its vertices in order and its tolerance.
    flat: Vec<Vec<Flat>>,
    members: Vec<Vec<usize>>,
    loose: Vec<f64>,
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
    let mut m = Meetings {
        body,
        flat: body.faces.iter().map(|f| body.flat(f)).collect(),
        members: body.faces.iter().map(|f| members(body, f)).collect(),
        loose: vec![],
        joints,
        faults: vec![],
    };
    m.loose = m.members.iter().map(|vs| m.tol(vs)).collect();
    m.sweep()
}

impl Meetings<'_> {
    /// Every pair of parts whose boxes meet, found by going along x.
    fn sweep(mut self) -> Vec<Fault> {
        let edge = |j: &Joint| self.body.run(j.ends, j.arc).bounds().expand(self.tol(&j.ends));
        let mut items: Vec<(Item, Box3)> = vec![];
        items.extend(
            (0..self.body.vertices.len())
                .map(|v| (Item::Vertex(v), Box3::around([self.at(v)]).expect("a point").expand(self.tol(&[v])))),
        );
        items.extend(self.joints.iter().enumerate().map(|(e, j)| (Item::Edge(e), edge(j))));
        // A face lies within the box of its edges: every point of a cylinder is on an upright line between two of them.
        items.extend(self.body.faces.iter().enumerate().map(|(i, f)| {
            let edges = f.loops.iter().cloned().flatten().map(|c| self.body.course(c).bounds());
            (Item::Face(i), edges.reduce(Box3::union).expect("a face has edges").expand(self.loose[i]))
        }));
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
            Fault::Meet { a, b } | Fault::Unjudged { a, b } => [a, b]
                .iter()
                .map(|p| match p {
                    Part::Vertex(_) => 0,
                    Part::Edge(_) | Part::Arc(_) => 1,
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
            (Vertex(v), Edge(e)) | (Edge(e), Vertex(v)) => self.vertex_edge(v, self.joints[e]),
            (Edge(e), Edge(g)) => self.edges(self.joints[e.min(g)], self.joints[e.max(g)]),
            (Vertex(v), Face(f)) | (Face(f), Vertex(v)) => self.vertex_face(v, f),
            (Edge(e), Face(f)) | (Face(f), Edge(e)) => self.edge_face(self.joints[e], f),
            (Face(f), Face(g)) => self.faces(f.min(g), f.max(g)),
        }
    }

    fn at(&self, v: usize) -> Point3 {
        self.body.vertices[v].at
    }

    fn course(&self, j: Joint) -> Course {
        self.body.run(j.ends, j.arc)
    }

    /// How far a part may be from its true place, mm: as far as its loosest vertex.
    fn tol(&self, vs: &[usize]) -> f64 {
        vs.iter().fold(0.0, |t, v| self.body.vertices[*v].tol.mm().max(t))
    }

    fn has(&self, face: usize, vertex: usize) -> bool {
        self.members[face].binary_search(&vertex).is_ok()
    }

    fn covers(&self, face: usize, p: Point3) -> bool {
        covers(&self.body.faces[face].surface, &self.flat[face], p)
    }

    fn meet(&mut self, a: Part, b: Part) {
        self.faults.push(Fault::Meet { a, b });
    }

    fn vertices(&mut self, v: usize, w: usize) {
        if self.at(v).distance(self.at(w)) <= self.tol(&[v]) + self.tol(&[w]) {
            self.meet(Part::Vertex(v), Part::Vertex(w));
        }
    }

    fn vertex_edge(&mut self, v: usize, j: Joint) {
        if !j.ends.contains(&v) && self.course(j).distance(self.at(v)) <= self.tol(&[v]) + self.tol(&j.ends) {
            self.meet(Part::Vertex(v), part(j));
        }
    }

    fn edges(&mut self, j: Joint, k: Joint) {
        let limit = self.tol(&j.ends) + self.tol(&k.ends);
        let shared: Vec<usize> = j.ends.into_iter().filter(|v| k.ends.contains(v)).collect();
        let (a, b) = (self.course(j), self.course(k));
        let meets = match (shared.first(), a, b) {
            (None, ..) => nears(&a, &b, limit),
            // Two straight edges part for good where they join.
            (Some(_), Course::Straight(_), Course::Straight(_)) => false,
            (Some(&v), Course::Round(arc), other) | (Some(&v), other, Course::Round(arc)) => {
                again(&arc, &other, self.at(v), shared.len() == 2, limit)
            }
        };
        if meets {
            self.meet(part(j), part(k));
        }
    }

    fn vertex_face(&mut self, v: usize, f: usize) {
        let off = self.body.faces[f].surface.off(self.at(v));
        if !self.has(f, v) && off <= self.tol(&[v]) + self.loose[f] && self.covers(f, self.at(v)) {
            self.meet(Part::Vertex(v), Part::Face(f));
        }
    }

    /// An edge through a face, or lying across one between two of its vertices.
    fn edge_face(&mut self, j: Joint, f: usize) {
        if j.faces.contains(&f) {
            return;
        }
        let (edge, surface) = (self.course(j), &self.body.faces[f].surface);
        let own = j.ends.map(|v| self.has(f, v));
        let limit = self.tol(&j.ends) + self.loose[f];
        let through = match meets(&edge, surface, limit) {
            Way::Unjudged => {
                self.faults.push(Fault::Unjudged { a: part(j), b: Part::Face(f) });
                return;
            }
            Way::On => self.covers(f, edge.middle()),
            Way::At(places) => places.into_iter().flatten().any(|p| {
                // Where it joins the face at an end it has not met it again.
                let fresh = |(v, on): (usize, bool)| !on || leaves(&edge, surface, self.at(v), p, limit);
                j.ends.into_iter().zip(own).all(fresh) && self.covers(f, p)
            }),
        };
        if through {
            self.meet(part(j), Part::Face(f));
        }
    }

    /// Two faces that cross between two vertices they share, where neither has an edge; or one face twice.
    fn faces(&mut self, f: usize, g: usize) {
        let shared: Vec<usize> = self.members[f].iter().copied().filter(|v| self.has(g, *v)).collect();
        let (one, two) = (self.body.faces[f].surface, self.body.faces[g].surface);
        if self.all_joined(f, g) && self.all_joined(g, f) {
            self.faults.push(Fault::Folded { faces: [f, g] });
            return;
        }
        if let (Surface::Cylinder(c), Surface::Cylinder(d)) = (one, two)
            && !parallel(c.axis.z(), d.axis.z())
        {
            self.faults.push(Fault::Unjudged { a: Part::Face(f), b: Part::Face(g) });
            return;
        }
        let limit = self.loose[f] + self.loose[g];
        let common = if shared.len() > 1 { self.common(f, g) } else { vec![] };
        for (i, &v) in shared.iter().enumerate() {
            for &w in &shared[i + 1..] {
                let between = middles(&one, &two, self.at(v), self.at(w)).into_iter();
                let met = between.filter(|p| one.off(*p) <= limit && two.off(*p) <= limit);
                // Not on an edge they have in common, between these two vertices or others.
                let mut open = met.filter(|p| common.iter().all(|e| e.distance(*p) > limit));
                if open.any(|p| self.covers(f, p) && self.covers(g, p)) {
                    self.meet(Part::Face(f), Part::Face(g));
                }
            }
        }
    }

    /// The edges two faces have in common.
    fn common(&self, f: usize, g: usize) -> Vec<Course> {
        let (few, other) = if self.members[f].len() < self.members[g].len() { (f, g) } else { (g, f) };
        let coedges = &self.body.coedges;
        let all = self.body.faces[few].loops.iter().cloned().flatten();
        all.filter(|c| coedges[coedges[*c].twin].face == other).map(|c| self.body.course(c)).collect()
    }

    /// Whether every edge of one face is the other's too.
    fn all_joined(&self, f: usize, g: usize) -> bool {
        let coedges = &self.body.coedges;
        self.body.faces[f].loops.iter().cloned().flatten().all(|c| coedges[coedges[c].twin].face == g)
    }
}

fn part(j: Joint) -> Part {
    j.arc.map_or(Part::Edge(j.ends), Part::Arc)
}

/// The points half way between two points on both surfaces, on the lines the surfaces may meet in: the straight one, and
/// on a cylinder either way round.
fn middles(one: &Surface, two: &Surface, a: Point3, b: Point3) -> Vec<Point3> {
    let mut all = vec![a.lerp(b, 0.5)];
    if let (Surface::Plane(p), Surface::Cylinder(c)) | (Surface::Cylinder(c), Surface::Plane(p)) = (one, two) {
        let slope = p.normal().dot(c.axis.z());
        let half = 0.5 * (c.angle(a) + c.angle(b));
        for angle in [half, half + PI] {
            let level = rolled(c, Point2::new(angle * c.radius * c.way(), 0.0));
            if slope != 0.0 {
                all.push(level + c.axis.z() * (-p.signed_distance(level) / slope));
            }
        }
    }
    all
}
