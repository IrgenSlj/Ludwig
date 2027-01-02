//! Where two bodies touch: every place is a node, known by its part of each body, so both see the same point. Decided once and with the
//! smallest parts first: a corner that meets a corner is not looked at again with the edges and faces that join there.

use super::{Operand, Refusal};
use crate::ball::{Rim, Shared};
use crate::band::{apart, misses};
use crate::body::Course;
use crate::check::{Way, leaves, meets};
use crate::crossing::{Crossing, crossed};
use crate::fault::Part;
use crate::fitted;
use crate::near::{close, nears};
use crate::oval;
use crate::parts::{On, Parts};
use crate::pipes::{Pipes, Stand};
use crate::turned::ends;
use ludwig_math::curve::{Arc3, Circle2, Line2};
use ludwig_math::intersect::{Hits2, PlaneCircle, circle_circle_2d, line_circle_2d, plane_circle};
use ludwig_math::sorted::sort_by;
use ludwig_math::tol::Tol;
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

/// Where the two touch: parts no farther apart than their tolerances together and `hair` more.
pub(super) fn contacts(sides: &[Parts; 2], hair: f64) -> Result<Contacts, Refusal> {
    let node = |s: usize, v: usize| {
        let mut on = [None; 2];
        on[s] = Some(On::Vertex(v));
        Node { at: sides[s].body.vertices[v].at, tol: sides[s].body.vertices[v].tol.mm(), on }
    };
    let count = [0, 1].map(|s| sides[s].body.vertices.len());
    let nodes = (0..count[0]).map(|v| node(0, v)).chain((0..count[1]).map(|v| node(1, v))).collect();
    let of = [(0..count[0]).collect(), (count[0]..count[0] + count[1]).collect()];
    let along = [0, 1].map(|s: usize| vec![vec![]; sides[s].joints.len()]);
    let mut c = Finder { sides, hair, found: Contacts { nodes, of, faces: vec![] }, along };
    let parts = [sides[0].boxes(), sides[1].boxes()];
    let boxes = [0, 1].map(|s: usize| parts[s].iter().map(|p| p.1.expand(0.5 * hair)).collect::<Vec<_>>());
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
    hair: f64,
    found: Contacts,
    /// Of each body, the nodes on each edge but those of its ends: a deck of a thousand edges has as many nodes, and each edge asks for its own.
    along: [Vec<Vec<usize>>; 2],
}

impl Finder<'_, '_> {
    fn names(&self, pair: [On; 2]) -> [(Operand, Part); 2] {
        [(Operand::First, self.sides[0].part(pair[0])), (Operand::Second, self.sides[1].part(pair[1]))]
    }

    fn slanting(&self, pair: [On; 2]) -> Result<(), Refusal> {
        Err(Refusal::Slanting { parts: self.names(pair) })
    }

    /// A place where a part of each body meets the other's.
    fn node(&mut self, at: Point3, on: [On; 2]) {
        let tol = self.sides[0].tol(on[0]).max(self.sides[1].tol(on[1])) + self.hair;
        self.found.nodes.push(Node { at, tol, on: on.map(Some) });
        (0..2).for_each(|s| self.lay(s, self.found.nodes.len() - 1, on[s]));
    }

    fn lay(&mut self, s: usize, node: usize, on: On) {
        if let On::Edge(e) = on {
            self.along[s][e].push(node);
        }
    }

    fn pair(&mut self, pair: [On; 2]) -> Result<(), Refusal> {
        let limit = self.sides[0].tol(pair[0]) + self.sides[1].tol(pair[1]) + self.hair;
        match pair {
            [On::Vertex(v), On::Vertex(w)] => self.corners(v, w, limit),
            [On::Vertex(v), _] => self.corner(0, v, pair, limit),
            [_, On::Vertex(w)] => self.corner(1, w, pair, limit),
            [On::Edge(e), On::Edge(g)] => self.edges(e, g, limit),
            [On::Edge(e), On::Face(f)] => self.edge_face(0, e, f, pair, limit),
            [On::Face(f), On::Edge(e)] => self.edge_face(1, e, f, pair, limit),
            [On::Face(f), On::Face(g)] => {
                let [one, two] = [self.sides[0].body.faces[f].surface, self.sides[1].body.faces[g].surface];
                if let Some(crossing) = Crossing::of(&one, &two, limit) {
                    self.touches(crossing.touches, pair, limit);
                    self.found.faces.push([f, g]);
                } else if let Shared::Rim(rim) = Rim::of(&one, &two, limit) {
                    self.touches(rim.corners(), pair, limit);
                    self.found.faces.push([f, g]);
                } else {
                    match Pipes::of(&one, &two, limit) {
                        Stand::Apart => {}
                        Stand::Cross(pipes) => {
                            self.touches(pipes.corners(), pair, limit);
                            self.found.faces.push([f, g]);
                        }
                        _ if ends(&one, &two, limit) => self.found.faces.push([f, g]),
                        _ if apart(&self.sides[0], f, &self.sides[1], g, limit) => {}
                        // They may meet in a loop that no edge finds.
                        _ => return self.slanting(pair),
                    }
                }
                Ok(())
            }
        }
    }

    /// Places inside both faces, where no edge is: two equal cylinders touch there, and a circle on a ball or the curve of
    /// two unlike cylinders turns back.
    fn touches(&mut self, places: impl IntoIterator<Item = Point3>, pair: [On; 2], limit: f64) {
        for p in places {
            let there = |s: usize| if let On::Face(f) = pair[s] { self.sides[s].covers(f, p) } else { false };
            let known = |n: &Node| {
                let on = |s: usize| n.on[s].is_some_and(|on| self.sides[s].holds(pair[s], on));
                on(0) && on(1) && n.at.distance(p) <= limit
            };
            if there(0) && there(1) && !self.found.nodes.iter().any(known) {
                self.node(p, pair);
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
        node.tol = node.tol.max(b.tol.mm()) + self.hair;
        Ok(())
    }

    /// Corner `v` of body `s`, and an edge or a face of the other.
    fn corner(&mut self, s: usize, v: usize, pair: [On; 2], limit: f64) -> Result<(), Refusal> {
        let (other, on) = (&self.sides[1 - s], pair[1 - s]);
        let at = self.sides[s].body.vertices[v].at;
        let (gap, there) = match on {
            On::Edge(e) => (other.course(e).distance(at), true),
            On::Face(f) => (other.body.faces[f].surface.off(at), other.covers(f, at)),
            On::Vertex(_) => return Ok(()),
        };
        if gap > limit || !there {
            return Ok(());
        }
        let node = self.found.of[s][v];
        match self.found.nodes[node].on[1 - s] {
            Some(small) if other.holds(on, small) => Ok(()),
            Some(_) => Err(Refusal::Unclear { parts: self.names(pair) }),
            None => {
                self.found.nodes[node].on[1 - s] = Some(on);
                let tol = &mut self.found.nodes[node].tol;
                *tol = tol.max(self.sides[1 - s].tol(on)) + self.hair;
                self.lay(1 - s, node, on);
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
        let pair = [On::Edge(e), On::Edge(g)];
        let (Course::Straight(s), Course::Straight(t)) = (&a, &b) else {
            let (one, other, places) = match (&a, &b) {
                (Course::Fitted(f), other) => (&a, other, fitted::crossings(f, other, limit)),
                (other, Course::Fitted(f)) => (&b, other, fitted::crossings(f, other, limit)),
                (Course::Oval(oval), other) => (&a, other, oval::crossings(oval, other, limit)),
                (other, Course::Oval(oval)) => (&b, other, oval::crossings(oval, other, limit)),
                (Course::Round(arc), other) => (&a, other, crossings(arc, other, limit)),
                (other, Course::Round(arc)) => (&b, other, crossings(arc, other, limit)),
                _ => return Ok(()),
            };
            let fresh = |p: &Point3| {
                let old = |n: &usize| !one.parted(self.found.nodes[*n].at, *p, |q| other.distance(q) > limit);
                one.distance(*p) <= limit && other.distance(*p) <= limit && !shared.iter().any(old)
            };
            let places: Vec<Point3> = places.into_iter().filter(fresh).collect();
            if places.is_empty() && shared.is_empty() && nears(&a, &b, limit) {
                return Err(Refusal::Unclear { parts: self.names(pair) });
            }
            places.into_iter().for_each(|p| self.node(p, pair));
            return Ok(());
        };
        // Where an end of one lies on the other, they part or run together from there.
        let Some([p, q]) = passing(*s, *t).filter(|_| shared.is_empty()) else { return Ok(()) };
        if p.distance(q) <= limit {
            self.node(p.lerp(q, 0.5), pair);
        }
        Ok(())
    }

    /// Edge `e` of body `s` through face `f` of the other.
    fn edge_face(&mut self, s: usize, e: usize, f: usize, pair: [On; 2], limit: f64) -> Result<(), Refusal> {
        let (edge, other) = (self.sides[s].course(e), &self.sides[1 - s]);
        let surface = &other.body.faces[f].surface;
        let found = crossed(&self.sides[s], e, surface, limit).unwrap_or_else(|| meets(&edge, surface, limit));
        let places = match found {
            // It is a cut in the face, found with the faces beside it.
            Way::On => return Ok(()),
            Way::Unjudged if misses(&edge, other, f, limit) => return Ok(()),
            Way::Unjudged => return self.slanting(pair),
            Way::At(places) => places,
        };
        let on_edge = self.ends(s, e).into_iter().chain(self.along[s][e].iter().copied());
        let touches: Vec<Point3> =
            on_edge.filter(|n| self.lies(*n, 1 - s, On::Face(f))).map(|n| self.found.nodes[n].at).collect();
        let fresh = |p: &Point3| touches.iter().all(|n| leaves(&edge, surface, *n, *p, limit)) && other.covers(f, *p);
        let places: Vec<Point3> = places.into_iter().filter(fresh).collect();
        places.into_iter().for_each(|p| self.node(p, pair));
        Ok(())
    }
}

/// Where an arc and another edge may cross or touch: every place where their whole circles or lines do.
fn crossings(arc: &Arc3, other: &Course, limit: f64) -> Vec<Point3> {
    let tol = Tol::new(limit.min(1.0)).unwrap_or(Tol::RESOLUTION);
    let (frame, plane, circle) = (&arc.circle.frame, arc.circle.plane(), arc.circle.local());
    let hits = |h: Hits2| match h {
        Hits2::Two(p, q) => vec![p, q],
        Hits2::Tangent(p) => vec![p],
        Hits2::None | Hits2::Coincident => vec![],
    };
    let flat = |h: Hits2| hits(h).into_iter().map(|p| frame.at_uv(p)).collect();
    match other {
        Course::Straight([a, b]) => {
            let [da, db] = [a, b].map(|p| plane.signed_distance(*p));
            if da.abs() <= limit && db.abs() <= limit {
                let line = Line2::through(frame.to_uv(*a), frame.to_uv(*b));
                return line.map_or(vec![], |l| flat(line_circle_2d(&l, &circle, tol)));
            }
            vec![a.lerp(*b, (da / (da - db)).clamp(0.0, 1.0))]
        }
        Course::Round(b) => match plane_circle(&plane, &b.circle, tol) {
            PlaneCircle::None => vec![],
            PlaneCircle::Tangent { at, .. } => vec![at],
            PlaneCircle::Two { at: (p, q), .. } => vec![p, q],
            PlaneCircle::Contained => {
                let c = Circle2 { center: frame.to_uv(b.circle.frame.origin), radius: b.circle.radius };
                flat(circle_circle_2d(&circle, &c, tol))
            }
        },
        Course::Oval(_) | Course::Fitted(_) => unreachable!("asked in `oval.rs` and `fitted.rs`"),
        Course::Helix(_) => unreachable!("its body is refused"),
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
