//! Edges cut at the nodes on them, and faces cut along the lines where the bodies meet. From here on places are only sorted; what
//! touches what is settled.

use super::contact::{Contacts, Node};
use super::{Operand, Refusal};
use crate::body::Course;
use crate::parts::{On, Parts};
use crate::surface::{Flat, holds};
use ludwig_math::area::{Span, loop_area};
use ludwig_math::curve::{Arc3, Plane};
use ludwig_math::predicates::{Orientation, orient2d};
use ludwig_math::sorted::sort_by;
use ludwig_math::tol::{MAX_TOL, Tol};
use ludwig_math::vec::Point2;

/// An edge between two nodes, the lower first, or a whole arc of one of the bodies.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Strand {
    pub ends: [usize; 2],
    pub arc: Option<(usize, usize)>,
}

/// One use of a strand, by its number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Half {
    pub strand: usize,
    pub from: usize,
    pub to: usize,
}

impl Half {
    pub fn back(self) -> Half {
        Half { from: self.to, to: self.from, ..self }
    }
}

pub(super) type Loops = Vec<Vec<Half>>;

pub(super) struct Split<'a, 'b> {
    pub sides: &'a [Parts<'b>; 2],
    pub nodes: &'a [Node],
    pub strands: Vec<Strand>,
    /// The strands from each node to a later one.
    from: Vec<Vec<usize>>,
    /// Of each body, the loops of each face, their edges cut.
    pub loops: [Vec<Loops>; 2],
    /// Of each body, the strands that cut each face.
    pub cuts: [Vec<Vec<usize>>; 2],
    /// Of each face, those of the other body in its plane, and whether they look the same way.
    pub level: [Vec<Vec<(usize, bool)>>; 2],
}

/// How a strand lies to a face it is level with.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Lies {
    Outside,
    Along,
    Inside,
}

pub(super) fn split<'a, 'b>(sides: &'a [Parts<'b>; 2], c: &'a Contacts) -> Split<'a, 'b> {
    let empty = |s: usize| vec![vec![]; sides[s].body.faces.len()];
    let mut it = Split {
        sides,
        nodes: &c.nodes,
        strands: vec![],
        from: vec![vec![]; c.nodes.len()],
        loops: [vec![], vec![]],
        cuts: [empty(0), empty(1)],
        level: [vec![vec![]; sides[0].body.faces.len()], vec![vec![]; sides[1].body.faces.len()]],
    };
    for (s, side) in sides.iter().enumerate() {
        let chains = it.chains(s, &c.of[s]);
        it.loops[s] =
            side.body.faces.iter().map(|f| f.loops.iter().map(|l| chain(side, &chains, l)).collect()).collect();
    }
    let near = [0, 1].map(|s: usize| {
        let mut on: Vec<Vec<usize>> = empty(s);
        for (n, node) in c.nodes.iter().enumerate() {
            for f in node.on[s].iter().flat_map(|p| sides[s].faces(*p)) {
                on[f].push(n);
            }
        }
        on
    });
    for &[f, g] in &c.faces {
        it.meet(f, g, &near);
    }
    for cuts in it.cuts.iter_mut().flatten() {
        sort_by(cuts, usize::cmp);
        cuts.dedup();
    }
    it
}

/// A loop's edges, each as its strands in the way it runs.
fn chain(side: &Parts, chains: &[Vec<Half>], l: &std::ops::Range<usize>) -> Vec<Half> {
    let one = |c: usize| {
        let (e, whole) = (side.joint[c], &chains[side.joint[c]]);
        if side.body.coedges[c].from == side.joints[e].ends[0] {
            whole.clone()
        } else {
            whole.iter().rev().map(|h| h.back()).collect()
        }
    };
    l.clone().flat_map(one).collect()
}

impl Split<'_, '_> {
    fn strand(&mut self, a: usize, b: usize, arc: Option<(usize, usize)>) -> Half {
        let key = Strand { ends: [a.min(b), a.max(b)], arc };
        let known = self.from[key.ends[0]].iter().copied().find(|s| self.strands[*s] == key);
        let strand = known.unwrap_or_else(|| {
            self.from[key.ends[0]].push(self.strands.len());
            self.strands.push(key);
            self.strands.len() - 1
        });
        Half { strand, from: a, to: b }
    }

    /// Every edge of a body, cut at its nodes, from its first end.
    fn chains(&mut self, s: usize, of: &[usize]) -> Vec<Vec<Half>> {
        let side = &self.sides[s];
        let mut on = vec![vec![]; side.joints.len()];
        for (n, node) in self.nodes.iter().enumerate() {
            if let Some(On::Edge(e)) = node.on[s] {
                on[e].push(n);
            }
        }
        let mut all = vec![];
        for (e, mut between) in on.into_iter().enumerate() {
            let [a, b] = side.joints[e].ends.map(|v| of[v]);
            if let Course::Straight([p, q]) = side.course(e) {
                let along = |n: usize| (self.nodes[n].at - p).dot(q - p);
                sort_by(&mut between, |m, n| along(*m).total_cmp(&along(*n)));
            }
            let stops: Vec<usize> = std::iter::once(a).chain(between).chain([b]).collect();
            let arc = side.joints[e].arc.map(|a| (s, a));
            all.push(stops.windows(2).map(|w| self.strand(w[0], w[1], arc)).collect());
        }
        all
    }

    fn plane(&self, s: usize, f: usize) -> Plane {
        self.sides[s].body.faces[f].surface.plane().expect("only flat faces are cut")
    }

    fn lies(&self, s: usize, f: usize, strand: usize) -> Lies {
        if self.loops[s][f].iter().flatten().any(|h| h.strand == strand) {
            return Lies::Along;
        }
        let Strand { ends: [a, b], arc } = self.strands[strand];
        let middle = match arc {
            Some((t, a)) => self.sides[t].body.arcs[a].curve.middle(),
            None => self.nodes[a].at.lerp(self.nodes[b].at, 0.5),
        };
        if self.sides[s].covers(f, middle) { Lies::Inside } else { Lies::Outside }
    }

    /// Two flat faces: in one plane the edges of each cut the other; else both are cut along their common line, where
    /// it is inside them.
    fn meet(&mut self, f: usize, g: usize, near: &[Vec<Vec<usize>>; 2]) {
        let planes = [self.plane(0, f), self.plane(1, g)];
        let within = |s: usize, face: usize| {
            let (body, limit) = (self.sides[s].body, self.sides[1 - s].loose[[g, f][s]] + self.sides[s].loose[face]);
            // The middle of each edge too: a face of an arc and its chord has two corners alone.
            body.faces[face].loops.iter().cloned().flatten().all(|c| {
                let near = |p| planes[1 - s].signed_distance(p).abs() <= limit;
                near(body.vertices[body.coedges[c].from].at) && near(body.course(c).middle())
            })
        };
        if within(0, f) || within(1, g) {
            let same = planes[0].normal().dot(planes[1].normal()) > 0.0;
            self.level[0][f].push((g, same));
            self.level[1][g].push((f, same));
            for (s, own, other) in [(0, f, g), (1, g, f)] {
                let edges: Vec<usize> = self.loops[1 - s][other].iter().flatten().map(|h| h.strand).collect();
                for e in edges {
                    if self.lies(s, own, e) == Lies::Inside {
                        self.cuts[s][own].push(e);
                    }
                }
            }
            return;
        }
        let along = planes[0].normal().vec().cross(planes[1].normal().vec());
        let mut both: Vec<usize> = near[0][f].iter().copied().filter(|n| near[1][g].binary_search(n).is_ok()).collect();
        let place = |n: usize| (self.nodes[n].at - planes[0].origin()).dot(along);
        sort_by(&mut both, |a, b| place(*a).total_cmp(&place(*b)));
        for w in both.windows(2) {
            let strand = self.strand(w[0], w[1], None).strand;
            let lies = [self.lies(0, f, strand), self.lies(1, g, strand)];
            for (s, face) in [(0, f), (1, g)] {
                if lies[s] == Lies::Inside && lies[1 - s] != Lies::Outside {
                    self.cuts[s][face].push(strand);
                }
            }
        }
    }

    /// The pieces of a face: each an outline and its holes.
    pub fn pieces(&self, s: usize, f: usize) -> Result<Vec<Loops>, Refusal> {
        if self.cuts[s][f].is_empty() {
            return Ok(vec![self.loops[s][f].clone()]);
        }
        let cut = |e: &usize| {
            let [from, to] = self.strands[*e].ends;
            let h = Half { strand: *e, from, to };
            [h, h.back()]
        };
        let halves = self.loops[s][f].iter().flatten().copied().chain(self.cuts[s][f].iter().flat_map(cut));
        self.regions(s, f, halves.collect())
    }

    /// The regions of a flat face to the left of these uses, each an outline and its holes.
    pub fn regions(&self, s: usize, f: usize, mut halves: Vec<Half>) -> Result<Vec<Loops>, Refusal> {
        let open = || Refusal::Open { operand: [Operand::First, Operand::Second][s], face: f };
        let plane = self.plane(s, f);
        sort_by(&mut halves, |a, b| (a.from, a.strand, a.to).cmp(&(b.from, b.strand, b.to)));
        let mut at: Vec<usize> = halves.iter().flat_map(|h| [h.from, h.to]).collect();
        sort_by(&mut at, usize::cmp);
        at.dedup();
        let place = |n: usize| at.binary_search(&n).expect("a node of these uses");
        let mut rays: Vec<Vec<Ray>> = at.iter().map(|_| vec![]).collect();
        for (i, h) in halves.iter().enumerate() {
            let q = |n: usize| plane.to_uv(self.nodes[n].at);
            for (at, h, out) in [(h.from, *h, Some(i)), (h.to, h.back(), None)] {
                let to = match self.arc(h) {
                    // Off along the arc: square to its radius.
                    Some((arc, along)) => {
                        let turn = (arc.circle.frame.z().dot(plane.normal()) > 0.0) == along;
                        let out = q(at) - plane.to_uv(arc.circle.frame.origin);
                        q(at) + if turn { out.perp() } else { -out.perp() }
                    }
                    None => q(h.to),
                };
                let all = &mut rays[place(at)];
                match all.iter_mut().find(|r| r.strand == h.strand && r.far == h.to) {
                    Some(ray) => ray.out = ray.out.or(out),
                    None => all.push(Ray { strand: h.strand, far: h.to, to, out }),
                }
            }
        }
        let mut done = vec![false; halves.len()];
        let mut loops = vec![];
        for first in 0..halves.len() {
            let (mut l, mut i) = (vec![], first);
            while !done[i] {
                done[i] = true;
                l.push(halves[i]);
                let at = halves[i].to;
                i = turn(plane.to_uv(self.nodes[at].at), &rays[place(at)], halves[i]).ok_or_else(open)?;
            }
            if !l.is_empty() {
                if i != first {
                    return Err(open());
                }
                loops.push(l);
            }
        }
        let loose = Tol::new(MAX_TOL).expect("the widest tolerance there is");
        let (mut out, mut holes): (Vec<(f64, Flat, Loops)>, Loops) = (vec![], vec![]);
        for l in loops {
            let flat = self.flat(&plane, &l);
            // A line walked there and back has no area: a hole of nothing.
            let slit = l.iter().all(|h| l.contains(&h.back()));
            match loop_area(&flat.points, &flat.spans, loose).ok().filter(|a| *a > 0.0 && !slit) {
                Some(area) => out.push((area, flat, vec![l])),
                None => holes.push(l),
            }
        }
        for hole in holes {
            // The piece on the other side of its first edge has that edge in its outline, and is not round it.
            let q = plane.to_uv(self.middle(hole[0]));
            let round = out.iter_mut().filter(|o| !o.2[0].contains(&hole[0].back()));
            let round = round.filter(|o| holds(std::slice::from_ref(&o.1), q));
            round.min_by(|a, b| a.0.total_cmp(&b.0)).ok_or_else(open)?.2.push(hole);
        }
        Ok(out.into_iter().map(|o| o.2).collect())
    }

    /// The arc a use follows, and whether it goes the way the arc is stored.
    pub fn arc(&self, h: Half) -> Option<(Arc3, bool)> {
        let (s, a) = self.strands[h.strand].arc?;
        let arc = &self.sides[s].body.arcs[a];
        let start = arc.curve.at(0.0);
        let near = |n: usize| self.nodes[n].at.distance(start);
        Some((arc.curve, near(h.from) <= near(h.to)))
    }

    fn middle(&self, h: Half) -> ludwig_math::vec::Point3 {
        match self.arc(h) {
            Some((arc, _)) => arc.middle(),
            None => self.nodes[h.from].at.lerp(self.nodes[h.to].at, 0.5),
        }
    }

    pub fn flat(&self, plane: &Plane, l: &[Half]) -> Flat {
        let span = |h: &Half| match self.arc(*h) {
            None => Span::Line,
            Some((arc, along)) => {
                let up = arc.circle.frame.z().dot(plane.normal()) > 0.0;
                Span::Arc { center: plane.to_uv(arc.circle.frame.origin), ccw: up == along }
            }
        };
        let points = l.iter().map(|h| plane.to_uv(self.nodes[h.from].at)).collect();
        Flat { points, spans: l.iter().map(span).collect(), closed: true }
    }
}

/// A strand as it leaves a node.
struct Ray {
    strand: usize,
    far: usize,
    /// A point in the direction it leaves.
    to: Point2,
    /// The use that goes that way, if there is one.
    out: Option<usize>,
}

/// The use that goes on from `came` round the region on its left: the first strand clockwise from where it came. `None`
/// when no use goes that way, or two strands leave in one direction.
fn turn(at: Point2, rays: &[Ray], came: Half) -> Option<usize> {
    let back = rays.iter().find(|r| r.strand == came.strand && r.far == came.from)?;
    // Clockwise from the way back: up to straight on, past it, and the way back itself.
    let side = |r: &Ray| match orient2d(at, back.to, r.to) {
        Orientation::Negative => 0,
        Orientation::Zero if (back.to - at).dot(r.to - at) < 0.0 => 0,
        Orientation::Positive => 1,
        Orientation::Zero => 2,
    };
    let others = rays.iter().filter(|r| !std::ptr::eq(*r, back));
    let mut best: Option<(i32, &Ray)> = None;
    for r in others {
        let s = side(r);
        if s == 2 {
            return None;
        }
        best = match best {
            Some((t, b)) if t < s => Some((t, b)),
            Some((t, b)) if t == s => match orient2d(at, b.to, r.to) {
                Orientation::Zero => return None,
                Orientation::Positive => Some((s, r)),
                Orientation::Negative => Some((t, b)),
            },
            _ => Some((s, r)),
        };
    }
    best.map_or(back.out, |(_, r)| r.out)
}
