//! Edges cut at the nodes on them, and faces cut along the lines where the bodies meet. From here on places are only
//! sorted; what touches what is settled.

use super::contact::{Contacts, Node};
use super::meet::{Common, coincide, common};
use super::{OPERANDS, Refusal};
use crate::body::Course;
use crate::oval::Turn;
use crate::parts::{On, Parts};
use crate::surface::{Chart, Flat, holds};
use ludwig_math::area::Span;
use ludwig_math::predicates::{Orientation, orient2d};
use ludwig_math::sorted::sort_by;
use ludwig_math::vec::{Point2, Point3};

/// An edge between two nodes, the lower first, and the curve it follows from there if it is not straight.
#[derive(Clone, Debug)]
pub(super) struct Strand {
    pub ends: [usize; 2],
    pub arc: Option<Course>,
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
    /// Of each face, those of the other body on its surface, and whether they look the same way.
    pub level: [Vec<Vec<(usize, bool)>>; 2],
}

/// How a strand lies to a face it is level with.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Lies {
    Outside,
    Along,
    Inside,
}

pub(super) fn split<'a, 'b>(sides: &'a [Parts<'b>; 2], c: &'a Contacts) -> Result<Split<'a, 'b>, Refusal> {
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
        it.meet(f, g, &near)?;
    }
    for cuts in it.cuts.iter_mut().flatten() {
        sort_by(cuts, usize::cmp);
        cuts.dedup();
    }
    it.lengths()?;
    Ok(it)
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
    /// The strand from one node to another, straight or round `turn`: the one there is, or a new one.
    pub fn strand(&mut self, a: usize, b: usize, turn: Option<Turn>) -> Half {
        let ends = [a.min(b), a.max(b)];
        let turn = turn.map(|t| if a < b { t } else { t.back() });
        let arc = turn.and_then(|t| t.between(self.nodes[ends[0]].at, self.nodes[ends[1]].at));
        let near = 2.0 * (self.nodes[a].tol + self.nodes[b].tol);
        let same = |s: &usize| match (&arc, &self.strands[*s]) {
            (None, Strand { arc: None, ends: e }) => *e == ends,
            // Two arcs between two nodes are one when they pass the same place half way, which each may count in its own way.
            (Some(p), Strand { arc: Some(q), ends: e }) => *e == ends && q.distance(p.middle()) <= near,
            _ => false,
        };
        let known = self.from[ends[0]].iter().copied().find(same);
        let strand = known.unwrap_or_else(|| {
            self.from[ends[0]].push(self.strands.len());
            self.strands.push(Strand { ends, arc });
            self.strands.len() - 1
        });
        Half { strand, from: a, to: b }
    }

    /// Every straight strand has a length. An edge through two others a hair apart may cross both in one place, and the
    /// strand from there to there has no direction: which of them comes first cannot be told.
    fn lengths(&self) -> Result<(), Refusal> {
        for strand in self.strands.iter().filter(|s| s.arc.is_none()) {
            let [a, b] = strand.ends.map(|n| self.nodes[n]);
            let on = |s: usize| a.on[s].or(b.on[s]);
            if let (true, Some(p), Some(q)) = (a.at == b.at, on(0), on(1)) {
                let parts = [(OPERANDS[0], self.sides[0].part(p)), (OPERANDS[1], self.sides[1].part(q))];
                return Err(Refusal::Unclear { parts });
            }
        }
        Ok(())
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
            let joint = side.joints[e];
            let arc = joint.arc.map(|a| &side.body.arcs[a]);
            let forward = arc.is_none_or(|a| a.ends[0] == joint.ends[0]);
            let [p, q] = [0, 1].map(|i: usize| side.body.vertices[joint.ends[i]].at);
            let along = |n: &usize| match arc {
                None => (self.nodes[*n].at - p).dot(q - p),
                Some(a) => a.curve.place(self.nodes[*n].at) * if forward { 1.0 } else { -1.0 },
            };
            sort_by(&mut between, |m, n| along(m).total_cmp(&along(n)));
            let [a, b] = joint.ends.map(|v| of[v]);
            let stops: Vec<usize> = std::iter::once(a).chain(between).chain([b]).collect();
            let turn = arc.map(|a| Turn::of(&a.curve, forward));
            all.push(stops.windows(2).map(|w| self.strand(w[0], w[1], turn.clone())).collect());
        }
        all
    }

    fn lies(&self, s: usize, f: usize, h: Half) -> Lies {
        if self.loops[s][f].iter().flatten().any(|o| o.strand == h.strand) {
            Lies::Along
        } else if self.sides[s].covers(f, self.middle(h)) {
            Lies::Inside
        } else {
            Lies::Outside
        }
    }

    /// Two faces: on one surface the edges of each cut the other; else both are cut along the lines they have in
    /// common, where those are inside them.
    fn meet(&mut self, f: usize, g: usize, near: &[Vec<Vec<usize>>; 2]) -> Result<(), Refusal> {
        if let Some(same) = coincide(self.sides, f, g) {
            self.level[0][f].push((g, same));
            self.level[1][g].push((f, same));
            for (s, own, other) in [(0, f, g), (1, g, f)] {
                let edges: Vec<Half> = self.loops[1 - s][other].iter().flatten().copied().collect();
                for e in edges {
                    if self.lies(s, own, e) == Lies::Inside {
                        self.cuts[s][own].push(e.strand);
                    }
                }
            }
            return Ok(());
        }
        let both: Vec<usize> = near[0][f].iter().copied().filter(|n| near[1][g].binary_search(n).is_ok()).collect();
        if both.len() < 2 {
            return Ok(());
        }
        let Common { order, turns } = common(self.sides, self.nodes, [f, g], both)?;
        for w in order.windows(2).filter(|w| w[0].0 == w[1].0) {
            let (a, b, turn) = (w[0].1, w[1].1, &turns[w[0].0]);
            let half = self.edge([f, g], a, b, turn.as_ref()).unwrap_or_else(|| self.strand(a, b, turn.clone()));
            let lies = [self.lies(0, f, half), self.lies(1, g, half)];
            for (s, face) in [(0, f), (1, g)] {
                if lies[s] == Lies::Inside && lies[1 - s] != Lies::Outside {
                    self.cuts[s][face].push(half.strand);
                }
            }
        }
        Ok(())
    }

    /// The edge of one of two faces that stands for their common line round `turn`, from one node to another: it lies on the
    /// other face too. Where they meet at a flat angle the line is farther from it than either is from the face.
    fn edge(&self, faces: [usize; 2], a: usize, b: usize, turn: Option<&Turn>) -> Option<Half> {
        let line = turn?.between(self.nodes[a].at, self.nodes[b].at)?;
        let limit = self.sides[0].loose[faces[0]] + self.sides[1].loose[faces[1]];
        let chord = self.nodes[a].at.lerp(self.nodes[b].at, 0.5);
        let stands = |(s, h): &(usize, Half)| {
            let on = &self.sides[1 - s].body.faces[faces[1 - s]].surface;
            // The rest of its circle has the same two ends.
            let beside = |p: Point3| (p - chord).dot(line.middle() - chord) > 0.0;
            let ends = [h.from, h.to] == [a, b] || [h.from, h.to] == [b, a];
            ends && self.arc(*h).is_some_and(|(arc, _)| beside(arc.middle()) && on.off(arc.middle()) <= limit)
        };
        let edges = |s: usize| self.loops[s][faces[s]].iter().flatten().map(move |h| (s, *h));
        let (_, h) = edges(0).chain(edges(1)).find(stands)?;
        Some(Half { from: a, to: b, ..h })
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

    /// The regions of a face to the left of these uses, each an outline and its holes.
    pub fn regions(&self, s: usize, f: usize, mut halves: Vec<Half>) -> Result<Vec<Loops>, Refusal> {
        let open = || Refusal::Open { operand: OPERANDS[s], face: f };
        let chart = self.sides[s].chart(f);
        sort_by(&mut halves, |a, b| (a.from, a.strand, a.to).cmp(&(b.from, b.strand, b.to)));
        let mut at: Vec<usize> = halves.iter().flat_map(|h| [h.from, h.to]).collect();
        sort_by(&mut at, usize::cmp);
        at.dedup();
        let place = |n: usize| at.binary_search(&n).expect("a node of these uses");
        let mut rays: Vec<Vec<Ray>> = at.iter().map(|_| vec![]).collect();
        for (i, h) in halves.iter().enumerate() {
            for (at, h, out) in [(h.from, *h, Some(i)), (h.to, h.back(), None)] {
                let all = &mut rays[place(at)];
                match all.iter_mut().find(|r| r.half == h) {
                    Some(ray) => ray.out = ray.out.or(out),
                    None => all.push(Ray { half: h, to: Point2::ORIGIN, out }),
                }
            }
        }
        for all in &mut rays {
            // Strands that leave one way, as an arc and the line it touches, lie apart a little farther on. They do not
            // meet before the nearest of their ends, so half way there they are in the order they leave in.
            let reach = all
                .iter()
                .map(|r| self.nodes[r.half.from].at.distance(self.nodes[r.half.to].at))
                .fold(f64::INFINITY, f64::min);
            all.iter_mut().for_each(|r| r.to = chart.flat(self.along(r.half, 0.5 * reach)));
        }
        let mut done = vec![false; halves.len()];
        let mut loops = vec![];
        for first in 0..halves.len() {
            let (mut l, mut i) = (vec![], first);
            while !done[i] {
                done[i] = true;
                l.push(halves[i]);
                let at = halves[i].to;
                i = next(chart.flat(self.nodes[at].at), &rays[place(at)], halves[i]).ok_or_else(open)?;
            }
            if !l.is_empty() {
                if i != first {
                    return Err(open());
                }
                loops.push(l);
            }
        }
        let (mut out, mut holes): (Vec<(f64, Flat, Loops)>, Loops) = (vec![], vec![]);
        for l in loops {
            let flat = self.flat(&chart, &l);
            // A line walked there and back has no area: a hole of nothing.
            let slit = l.iter().all(|h| l.contains(&h.back()));
            match flat.area().filter(|a| *a > 0.0 && !slit) {
                Some(area) => out.push((area, flat, vec![l])),
                None => holes.push(l),
            }
        }
        for hole in holes {
            // The piece on the other side of its first edge has that edge in its outline, and is not round it.
            let q = chart.flat(self.middle(hole[0]));
            let round = out.iter_mut().filter(|o| !o.2[0].contains(&hole[0].back()));
            let round = round.filter(|o| holds(std::slice::from_ref(&o.1), q));
            round.min_by(|a, b| a.0.total_cmp(&b.0)).ok_or_else(open)?.2.push(hole);
        }
        Ok(out.into_iter().map(|o| o.2).collect())
    }

    /// The curve a use follows, and whether it goes the way that is stored.
    pub fn arc(&self, h: Half) -> Option<(Course, bool)> {
        self.strands[h.strand].arc.clone().map(|a| (a, h.from < h.to))
    }

    fn middle(&self, h: Half) -> Point3 {
        match self.arc(h) {
            Some((arc, _)) => arc.middle(),
            None => self.nodes[h.from].at.lerp(self.nodes[h.to].at, 0.5),
        }
    }

    /// The point of a strand this far from where it leaves, as the crow flies.
    fn along(&self, h: Half, far: f64) -> Point3 {
        let at = self.nodes[h.from].at;
        let Some((arc, forward)) = self.arc(h) else {
            let to = self.nodes[h.to].at;
            return at.lerp(to, far / at.distance(to));
        };
        at + arc.reaches(far, forward)
    }

    pub fn flat(&self, chart: &Chart, l: &[Half]) -> Flat {
        // On a round face the arcs are lines, and where one half of a circle ends the other goes on.
        let place = |n: usize| chart.flat(self.nodes[n].at);
        let tip = |n: usize| chart.tip(self.nodes[n].at, self.nodes[n].tol);
        if !l.iter().any(|h| tip(h.from)) {
            let wave = |(i, h): (usize, &Half)| Some((i, chart.wave(&self.arc(*h)?.0)?));
            let waves = l.iter().enumerate().filter_map(wave).collect();
            let mut flat = Flat { closed: true, waves, ..Flat::default() };
            for h in l {
                let spans = self.arc(*h).map(|(arc, along)| chart.spans(&arc, along));
                flat.push(place(h.from), spans.unwrap_or_else(|| vec![(None, Span::Line)]));
            }
            return flat;
        }
        // At a tip an edge has no angle of its own but its middle's, and the face is as wide there as elsewhere.
        let (mut points, mut waves) = (vec![], vec![]);
        for h in l {
            let beside = chart.flat(self.middle(*h)).x;
            let end = |n: usize| if tip(n) { Point2::new(beside, place(n).y) } else { place(n) };
            points.push(end(h.from));
            waves.extend(self.arc(*h).and_then(|(arc, _)| Some((points.len() - 1, chart.wave(&arc)?))));
            if tip(h.to) {
                points.push(end(h.to));
            }
        }
        Flat { spans: vec![Span::Line; points.len()], points, closed: true, waves }
    }
}

/// A strand as it leaves a node.
struct Ray {
    half: Half,
    /// A point it passes a little farther on.
    to: Point2,
    /// The use that goes that way, if there is one.
    out: Option<usize>,
}

/// The use that goes on from `came` round the region on its left: the first strand clockwise from where it came. `None`
/// when no use goes that way, or two strands leave in one direction.
fn next(at: Point2, rays: &[Ray], came: Half) -> Option<usize> {
    let back = rays.iter().find(|r| r.half == came.back())?;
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
