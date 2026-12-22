//! Where two bodies touch: every place is a node, known by its part of each body, so both see the same point. Decided once and with the
//! smallest parts first: a corner that meets a corner is not looked at again with the edges and faces that join there.

use super::{Operand, Refusal};
use crate::body::Course;
use crate::check::{Way, leaves, meets};
use crate::draft::Surface;
use crate::fault::Part;
use crate::near::{again, close, nears};
use crate::parts::{On, Parts};
use crate::surface::parallel;
use ludwig_math::sorted::sort_by;
use ludwig_math::vec::Point3;

#[derive(Clone, Copy, Debug)]
pub(super) struct Node {
    pub at: Point3,
    /// As loose as the parts it lies on; the result widens it to reach the faces that keep it.
    pub tol: f64,
    pub on: [Option<On>; 2],
}

/// The nodes, the node of each body's vertices, and the pairs of faces that may meet.
pub(super) struct Contacts {
    pub nodes: Vec<Node>,
    pub of: [Vec<usize>; 2],
    pub faces: Vec<[usize; 2]>,
}

pub(super) fn contacts(sides: &[Parts; 2]) -> Result<Contacts, Refusal> {
    let node = |s: usize, v: usize| {
        let mut on = [None; 2];
        on[s] = Some(On::Vertex(v));
        Node { at: sides[s].body.vertices[v].at, tol: sides[s].body.vertices[v].tol.mm(), on }
    };
    let count = [0, 1].map(|s| sides[s].body.vertices.len());
    let nodes = (0..count[0]).map(|v| node(0, v)).chain((0..count[1]).map(|v| node(1, v))).collect();
    let of = [(0..count[0]).collect(), (count[0]..count[0] + count[1]).collect()];
    let mut c = Finder { sides, found: Contacts { nodes, of, faces: vec![] } };
    let parts = [sides[0].boxes(), sides[1].boxes()];
    let boxes = [0, 1].map(|s: usize| parts[s].iter().map(|p| p.1).collect::<Vec<_>>());
    let mut pairs: Vec<[On; 2]> =
        close(&boxes[0], &boxes[1]).into_iter().map(|(i, j)| [parts[0][i].0, parts[1][j].0]).collect();
    // The pairs come in the order of the parts, and equal ones keep it.
    sort_by(&mut pairs, |a, b| (a[0].size() + a[1].size()).cmp(&(b[0].size() + b[1].size())));
    for pair in pairs {
        c.pair(pair)?;
    }
    Ok(c.found)
}

struct Finder<'a, 'b> {
    sides: &'a [Parts<'b>; 2],
    found: Contacts,
}

impl Finder<'_, '_> {
    fn names(&self, pair: [On; 2]) -> [(Operand, Part); 2] {
        [(Operand::First, self.sides[0].part(pair[0])), (Operand::Second, self.sides[1].part(pair[1]))]
    }

    fn round(&self, pair: [On; 2]) -> Result<(), Refusal> {
        Err(Refusal::Round { parts: self.names(pair) })
    }

    fn pair(&mut self, pair: [On; 2]) -> Result<(), Refusal> {
        let limit = self.sides[0].tol(pair[0]) + self.sides[1].tol(pair[1]);
        match pair {
            [On::Vertex(v), On::Vertex(w)] => self.corners(v, w, limit),
            [On::Vertex(v), _] => self.corner(0, v, pair, limit),
            [_, On::Vertex(w)] => self.corner(1, w, pair, limit),
            [On::Edge(e), On::Edge(g)] => self.edges(e, g, limit),
            [On::Edge(e), On::Face(f)] => self.edge_face(0, e, f, pair, limit),
            [On::Face(f), On::Edge(e)] => self.edge_face(1, e, f, pair, limit),
            [On::Face(f), On::Face(g)] => {
                match (self.sides[0].body.faces[f].surface, self.sides[1].body.faces[g].surface) {
                    (Surface::Plane(_), Surface::Plane(_)) => self.found.faces.push([f, g]),
                    // Two slanting cylinders may meet in a loop that no edge finds.
                    (Surface::Cylinder(c), Surface::Cylinder(d)) if !parallel(c.axis.z(), d.axis.z()) => {
                        return self.round(pair);
                    }
                    _ => {}
                }
                Ok(())
            }
        }
    }

    fn corners(&mut self, v: usize, w: usize, limit: f64) -> Result<(), Refusal> {
        let [a, b] = [self.sides[0].body.vertices[v], self.sides[1].body.vertices[w]];
        if a.at.distance(b.at) > limit {
            return Ok(());
        }
        let pair = [On::Vertex(v), On::Vertex(w)];
        let own = self.sides[0].body.vertices.len() + w;
        if self.found.of[1][w] != own || self.found.nodes[v].on[1].is_some() {
            return Err(Refusal::Unclear { parts: self.names(pair) });
        }
        self.found.of[1][w] = v;
        let node = &mut self.found.nodes[v];
        node.on[1] = Some(On::Vertex(w));
        node.tol = node.tol.max(b.tol.mm());
        Ok(())
    }

    /// Corner `v` of body `s`, and an edge or a face of the other.
    fn corner(&mut self, s: usize, v: usize, pair: [On; 2], limit: f64) -> Result<(), Refusal> {
        let (other, on) = (&self.sides[1 - s], pair[1 - s]);
        let at = self.sides[s].body.vertices[v].at;
        let (gap, there, flat) = match on {
            On::Edge(e) => (other.course(e).distance(at), true, other.joints[e].arc.is_none()),
            On::Face(f) => (other.body.faces[f].surface.off(at), other.covers(f, at), other.flat_face(f)),
            On::Vertex(_) => return Ok(()),
        };
        if gap > limit || !there {
            return Ok(());
        }
        let node = self.found.of[s][v];
        match self.found.nodes[node].on[1 - s] {
            Some(small) if other.holds(on, small) => Ok(()),
            Some(_) => Err(Refusal::Unclear { parts: self.names(pair) }),
            None if !flat => self.round(pair),
            None => {
                self.found.nodes[node].on[1 - s] = Some(on);
                let tol = &mut self.found.nodes[node].tol;
                *tol = tol.max(self.sides[1 - s].tol(on));
                Ok(())
            }
        }
    }

    /// The nodes of an edge's two ends.
    fn ends(&self, s: usize, e: usize) -> [usize; 2] {
        self.sides[s].joints[e].ends.map(|v| self.found.of[s][v])
    }

    /// Whether a node lies on this part of body `s`.
    fn lies(&self, node: usize, s: usize, part: On) -> bool {
        self.found.nodes[node].on[s].is_some_and(|on| self.sides[s].holds(part, on))
    }

    fn edges(&mut self, e: usize, g: usize, limit: f64) -> Result<(), Refusal> {
        let (a, b) = (self.sides[0].course(e), self.sides[1].course(g));
        let mut shared = self.ends(0, e).into_iter().filter(|n| self.lies(*n, 1, On::Edge(g))).collect::<Vec<_>>();
        shared.extend(self.ends(1, g).into_iter().filter(|n| self.lies(*n, 0, On::Edge(e))));
        sort_by(&mut shared, usize::cmp);
        shared.dedup();
        let (Course::Straight(s), Course::Straight(t)) = (a, b) else {
            let ((Course::Round(arc), other) | (other, Course::Round(arc))) = (a, b) else { return Ok(()) };
            let at: Vec<Point3> = shared.iter().map(|n| self.found.nodes[*n].at).collect();
            let met = match (&at[..], other) {
                ([], _) => nears(&a, &b, limit),
                // The arc's end may lie anywhere along a straight edge, which goes on from there both ways.
                (&[p], Course::Straight(s)) => s
                    .into_iter()
                    .any(|q| p.distance(q) > limit && again(&arc, &Course::Straight([p, q]), p, false, limit)),
                (&[p, q, ..], Course::Straight(_)) => again(&arc, &Course::Straight([p, q]), p, true, limit),
                (&[p, ..], _) => again(&arc, &other, p, at.len() > 1, limit),
            };
            return if met { self.round([On::Edge(e), On::Edge(g)]) } else { Ok(()) };
        };
        // Where an end of one lies on the other, they part or run together from there.
        let Some([p, q]) = passing(s, t).filter(|_| shared.is_empty()) else { return Ok(()) };
        let gap = p.distance(q);
        if gap <= limit {
            let tol = self.sides[0].tol(On::Edge(e)).max(self.sides[1].tol(On::Edge(g)));
            self.found.nodes.push(Node { at: p.lerp(q, 0.5), tol, on: [Some(On::Edge(e)), Some(On::Edge(g))] });
        }
        Ok(())
    }

    /// Edge `e` of body `s` through face `f` of the other.
    fn edge_face(&mut self, s: usize, e: usize, f: usize, pair: [On; 2], limit: f64) -> Result<(), Refusal> {
        let (edge, other) = (self.sides[s].course(e), &self.sides[1 - s]);
        let surface = &other.body.faces[f].surface;
        let on_edge = |n: &usize| self.lies(*n, s, On::Edge(e));
        let touches: Vec<usize> =
            (0..self.found.nodes.len()).filter(on_edge).filter(|n| self.lies(*n, 1 - s, On::Face(f))).collect();
        let straight = matches!(edge, Course::Straight(_));
        let places = match meets(&edge, surface, limit) {
            // In a flat face it is a cut, found with the faces beside it. A straight edge along a round one has its ends
            // on that face's border, or was refused there.
            Way::On if straight || other.flat_face(f) => return Ok(()),
            Way::On | Way::Unjudged => return self.round(pair),
            Way::At(places) => places,
        };
        if straight && other.flat_face(f) {
            let place = places[0].filter(|p| touches.is_empty() && other.covers(f, *p));
            let Some(at) = place else { return Ok(()) };
            let tol = self.sides[0].tol(pair[0]).max(self.sides[1].tol(pair[1]));
            let mut on = [None; 2];
            (on[s], on[1 - s]) = (Some(On::Edge(e)), Some(On::Face(f)));
            self.found.nodes.push(Node { at, tol, on });
            return Ok(());
        }
        let fresh = |p: &Point3| touches.iter().all(|n| leaves(&edge, surface, self.found.nodes[*n].at, *p, limit));
        if places.iter().flatten().any(|p| fresh(p) && other.covers(f, *p)) {
            return self.round(pair);
        }
        Ok(())
    }
}

/// The nearest points of two straight edges, where they pass each other between their ends.
fn passing(s: [Point3; 2], t: [Point3; 2]) -> Option<[Point3; 2]> {
    let (u, v, w) = (s[1] - s[0], t[1] - t[0], s[0] - t[0]);
    let n = u.cross(v);
    let n2 = n.length_squared();
    if n2 == 0.0 {
        return None;
    }
    let (i, j) = (v.cross(w).dot(n) / n2, u.cross(w).dot(n) / n2);
    let within = |x: f64| x > 0.0 && x < 1.0;
    (within(i) && within(j)).then(|| [s[0].lerp(s[1], i), t[0].lerp(t[1], j)])
}
