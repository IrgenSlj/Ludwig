//! No two parts meet but where they join. Vertices, edges and faces that share nothing must be farther apart than
//! their tolerances together; faces that share vertices must share no more than their common edges.
//!
//! Enough, because two faces that met anywhere else would meet along a line whose ends lie on an edge of one of them:
//! there that edge or its end is found on the other face, unless both ends are shared vertices, which
//! [`Meetings::faces`] looks at. Faces overlapping in one plane bound the overlap with edges, found the same way, or
//! are the same face twice.
//!
//! A plane and a cylinder's face meet in such lines too: straight ones, or a curve that would have to go right round to
//! close, and no face does. So do two cylinders whose axes are parallel, two equal ones whose axes meet ([`crossing`]),
//! two surfaces turned about one axis, one with a plane square to its axis or through it, and two that rise together
//! about one axis. A plane or a ball meets a ball in one circle, known whole ([`Rim`]), so a loop inside both faces is
//! looked for there. Any two others with a round face may meet in a loop that no edge finds, so those are refused by
//! name unless they keep apart in height, in distance from an axis, or on either side of a plane ([`apart`]).
//!
//! [`crossing`]: crate::crossing
//!
//! Where two vertices meet, their edges and faces do too. Only the meetings of the smallest parts are reported.

use super::shape::members;
use super::through::{Way, leaves, meets};
use crate::ball::{Rim, Shared};
use crate::band::{apart, misses};
use crate::body::{Body, Course, Joint};
use crate::cone::Slope;
use crate::crossing::{Crossing, crossed};
use crate::draft::Surface;
use crate::fault::{Fault, Part};
use crate::near::{again, nears};
use crate::parts::{On, Parts};
use crate::pipes::{Pipes, Stand};
use crate::surface::{parallel, rolled};
use crate::turned::{ends, half, lifted};
use ludwig_math::sorted::sort_by;
use ludwig_math::tol::Tol;
use ludwig_math::vec::{Point2, Point3};
use std::f64::consts::PI;

struct Meetings<'a> {
    parts: Parts<'a>,
    /// Of each face, its vertices in order.
    members: Vec<Vec<usize>>,
    faults: Vec<Fault>,
}

pub(super) fn meetings(body: &Body) -> Vec<Fault> {
    let members = body.faces.iter().map(|f| members(body, f)).collect();
    Meetings { parts: Parts::new(body), members, faults: vec![] }.sweep()
}

impl Meetings<'_> {
    /// Every pair of parts whose boxes meet, found by going along x.
    fn sweep(mut self) -> Vec<Fault> {
        let mut items = self.parts.boxes();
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

    fn pair(&mut self, a: On, b: On) {
        use On::{Edge, Face, Vertex};
        match (a, b) {
            (Vertex(v), Vertex(w)) => self.vertices(v.min(w), v.max(w)),
            (Vertex(v), Edge(e)) | (Edge(e), Vertex(v)) => self.vertex_edge(v, self.parts.joints[e]),
            (Edge(e), Edge(g)) => self.edges(self.parts.joints[e.min(g)], self.parts.joints[e.max(g)]),
            (Vertex(v), Face(f)) | (Face(f), Vertex(v)) => self.vertex_face(v, f),
            (Edge(e), Face(f)) | (Face(f), Edge(e)) => self.edge_face(e, f),
            (Face(f), Face(g)) => self.faces(f.min(g), f.max(g)),
        }
    }

    fn at(&self, v: usize) -> Point3 {
        self.parts.body.vertices[v].at
    }

    fn course(&self, j: Joint) -> Course {
        self.parts.body.run(j.ends, j.arc)
    }

    /// How far a part may be from its true place, mm: as far as its loosest vertex.
    fn tol(&self, vs: &[usize]) -> f64 {
        vs.iter().fold(0.0, |t, v| self.parts.body.vertices[*v].tol.mm().max(t))
    }

    fn has(&self, face: usize, vertex: usize) -> bool {
        self.members[face].binary_search(&vertex).is_ok()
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
        let meets = match (shared.first(), &a, &b) {
            (None, ..) => nears(&a, &b, limit),
            // Two straight edges part for good where they join.
            (Some(_), Course::Straight(_), Course::Straight(_)) => false,
            (Some(&v), ..) => again(&a, &b, self.at(v), shared.get(1).map(|v| self.at(*v)), limit),
        };
        if meets {
            self.meet(part(j), part(k));
        }
    }

    fn vertex_face(&mut self, v: usize, f: usize) {
        let off = self.parts.body.faces[f].surface.off(self.at(v));
        if !self.has(f, v) && off <= self.tol(&[v]) + self.parts.loose[f] && self.parts.covers(f, self.at(v)) {
            self.meet(Part::Vertex(v), Part::Face(f));
        }
    }

    /// An edge through a face, or lying across one between two of its vertices.
    fn edge_face(&mut self, e: usize, f: usize) {
        let j = self.parts.joints[e];
        if j.faces.contains(&f) {
            return;
        }
        let (edge, surface) = (self.course(j), &self.parts.body.faces[f].surface);
        let own = j.ends.map(|v| self.has(f, v));
        let limit = self.tol(&j.ends) + self.parts.loose[f];
        let way = match meets(&edge, surface, limit) {
            Way::Unjudged => crossed(&self.parts, e, surface, limit).unwrap_or(Way::Unjudged),
            known => known,
        };
        let through = match way {
            Way::Unjudged if misses(&edge, &self.parts, f, limit) => return,
            Way::Unjudged => {
                self.faults.push(Fault::Unjudged { a: part(j), b: Part::Face(f) });
                return;
            }
            Way::On => self.parts.covers(f, edge.middle()),
            Way::At(places) => places.into_iter().any(|p| {
                // Where it joins the face at an end it has not met it again.
                let fresh = |(v, on): (usize, bool)| !on || leaves(&edge, surface, self.at(v), p, limit);
                j.ends.into_iter().zip(own).all(fresh) && self.parts.covers(f, p)
            }),
        };
        if through {
            self.meet(part(j), Part::Face(f));
        }
    }

    /// Two faces that cross between two vertices they share, where neither has an edge; or one face twice.
    fn faces(&mut self, f: usize, g: usize) {
        let shared: Vec<usize> = self.members[f].iter().copied().filter(|v| self.has(g, *v)).collect();
        let (one, two) = (self.parts.body.faces[f].surface, self.parts.body.faces[g].surface);
        if self.all_joined(f, g) && self.all_joined(g, f) && !self.halves(f, g) {
            self.faults.push(Fault::Folded { faces: [f, g] });
            return;
        }
        let limit = self.parts.loose[f] + self.parts.loose[g];
        let crossing = Crossing::of(&one, &two, limit);
        let rim = if let Shared::Rim(rim) = Rim::of(&one, &two, limit) { Some(rim) } else { None };
        let pipes = if let Stand::Cross(pipes) = Pipes::of(&one, &two, limit) { Some(pipes) } else { None };
        if crossing.is_none() && rim.is_none() && pipes.is_none() && !ends(&one, &two, limit) {
            if !apart(&self.parts, f, &self.parts, g, limit) {
                self.faults.push(Fault::Unjudged { a: Part::Face(f), b: Part::Face(g) });
            }
            return;
        }
        let common = if shared.len() > 1 { self.common(f, g) } else { vec![] };
        // Where two equal cylinders touch no edge need be, nor where the circle of a ball turns back.
        let places = crossing.iter().flat_map(|x| x.touches).chain(rim.iter().flat_map(Rim::corners));
        let places = places.chain(pipes.iter().filter(|_| crossing.is_none()).flat_map(Pipes::corners));
        for p in places {
            let known = shared.iter().any(|v| self.at(*v).distance(p) <= limit);
            let inside = !known && common.iter().all(|e| e.distance(p) > limit);
            if inside && self.parts.covers(f, p) && self.parts.covers(g, p) {
                self.meet(Part::Face(f), Part::Face(g));
            }
        }
        for (i, &v) in shared.iter().enumerate() {
            for &w in &shared[i + 1..] {
                let (a, b) = (self.at(v), self.at(w));
                let between = match (&crossing, &rim, &pipes) {
                    (Some(x), ..) => x.middles(a, b),
                    (_, Some(rim), _) => rim.middles(a, b),
                    (.., Some(pipes)) => pipes.middles(a, b, 2.0 * limit),
                    _ => middles(&one, &two, a, b, limit),
                }
                .into_iter();
                let met = between.filter(|p| one.off(*p) <= limit && two.off(*p) <= limit);
                // Not on an edge they have in common, between these two vertices or others, nor at a third vertex: the
                // stretches on either side of that are looked at too.
                let mut open = met.filter(|p| {
                    let corner = shared.iter().any(|u| *u != v && *u != w && self.at(*u).distance(*p) <= limit);
                    !corner && common.iter().all(|e| e.distance(*p) > limit)
                });
                if open.any(|p| self.parts.covers(f, p) && self.parts.covers(g, p)) {
                    self.meet(Part::Face(f), Part::Face(g));
                }
            }
        }
    }

    /// Whether two faces are the two halves of a ball or the like, or half a one and its flat side, or what two round bodies bite off
    /// each other: all their edges in common, and the solid between them.
    fn halves(&self, f: usize, g: usize) -> bool {
        let [one, two] = [f, g].map(|f| &self.parts.body.faces[f].surface);
        let lens = matches!(Pipes::of(one, two, self.parts.loose[f] + self.parts.loose[g]), Stand::Cross(_));
        let clear = |f: usize, g: usize| {
            let (body, middle) = (self.parts.body, self.parts.body.middle(f));
            let off = body.faces[g].surface.off(middle) > self.parts.tol(On::Face(g));
            (body.faces[f].surface.patch().is_some() || lens) && (off || !self.parts.covers(g, middle))
        };
        clear(f, g) || clear(g, f)
    }

    /// The edges two faces have in common.
    fn common(&self, f: usize, g: usize) -> Vec<Course> {
        let (few, other) = if self.members[f].len() < self.members[g].len() { (f, g) } else { (g, f) };
        let coedges = &self.parts.body.coedges;
        let all = self.parts.body.faces[few].loops.iter().cloned().flatten();
        all.filter(|c| coedges[coedges[*c].twin].face == other).map(|c| self.parts.body.course(c)).collect()
    }

    /// Whether every edge of one face is the other's too.
    fn all_joined(&self, f: usize, g: usize) -> bool {
        let coedges = &self.parts.body.coedges;
        self.parts.body.faces[f].loops.iter().cloned().flatten().all(|c| coedges[coedges[c].twin].face == g)
    }
}

fn part(j: Joint) -> Part {
    j.arc.map_or(Part::Edge(j.ends), Part::Arc)
}

/// The points half way between two points on both surfaces, on the lines the surfaces may meet in: the straight one, and
/// on a cylinder either way round.
fn middles(one: &Surface, two: &Surface, a: Point3, b: Point3, limit: f64) -> Vec<Point3> {
    if let Some(all) = round_one_axis(one, two, a, b, limit) {
        return all;
    }
    let mut all = vec![a.lerp(b, 0.5)];
    if let (Surface::Plane(p), Surface::Turned(t)) | (Surface::Turned(t), Surface::Plane(p)) = (one, two) {
        match t.sloped(p) {
            Slope::Ellipse(turn) => {
                all.extend([(a, b), (b, a)].into_iter().filter_map(|(a, b)| turn.between(a, b)).map(|e| e.middle()));
                return all;
            }
            Slope::Open(cut) => {
                all.push(cut.between(a, b));
                return all;
            }
            Slope::Nothing | Slope::Untold => {}
        }
    }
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
    for r in [one, two].into_iter().filter_map(|s| if let Surface::Rising(r) = s { Some(r) } else { None }) {
        all.extend(r.middles(a, b));
    }
    for t in [one, two].into_iter().filter_map(|s| if let Surface::Turned(t) = s { Some(t) } else { None }) {
        // Round the axis either way, or along the meridian.
        let [(p, from), (q, to)] = [a, b].map(|p| half(&t.axis, p));
        // On the axis there is no angle; the other point's counts.
        let [from, to] = if p.x <= q.x * 1e-9 {
            [to; 2]
        } else if q.x <= p.x * 1e-9 {
            [from; 2]
        } else {
            [from, to]
        };
        let s = t.meridian.place(p, 0.0);
        let (angle, s) = (0.5 * (from + to), 0.5 * (s + t.meridian.place(q, s)));
        let far = s + 0.5 * t.meridian.round();
        for s in [s, far].into_iter().filter(|s| s.is_finite()) {
            all.extend([t.at(angle, s), t.at(angle + PI, s)]);
        }
    }
    all
}

/// The same for two surfaces round one axis, one of them no cylinder, or one and a flat one square to its axis: they meet in
/// whole circles, and which is known. Where they
/// cross at a small angle, a point only near such a circle is near both surfaces too, and would tell of a second meeting.
fn round_one_axis(one: &Surface, two: &Surface, a: Point3, b: Point3, limit: f64) -> Option<Vec<Point3>> {
    let ((Surface::Turned(t), other) | (other, Surface::Turned(t))) = (one, two) else { return None };
    let tol = Tol::new(limit.min(1.0))?;
    let rings = if let Surface::Plane(flat) = other {
        let square = parallel(t.axis.z(), flat.normal());
        square.then(|| t.levels(t.axis.to_local(flat.frame.origin).z, tol))?
    } else {
        t.rings(&other.round().filter(|o| t.beside(&o.axis, limit))?, tol)?
    };
    let [(a, from), (b, to)] = [a, b].map(|p| half(&t.axis, p));
    let angle = 0.5 * (from + to);
    // Only a circle that both points stand on runs from one to the other.
    let on = |p: Point2, q: Point2| rings.iter().all(|r| p.distance(q) <= p.distance(*r));
    let round = rings.iter().copied().filter(|q| q.x > limit && on(a, *q) && on(b, *q));
    Some(round.flat_map(|q| [angle, angle + PI].map(|angle| lifted(&t.axis, q, angle))).collect())
}
