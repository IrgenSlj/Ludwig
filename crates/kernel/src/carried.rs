//! A region carried along a way: its corners, edges and faces, whatever the way is made of. Where the region lies at each joint of
//! the way, and what its corners and sides draw out from one joint to the next, the way says itself.

use crate::body::Body;
use crate::draft::{Bend, Draft, DraftArc, DraftFace, Step, Surface, Vertex};
use crate::fault::{Fault, Part};
use crate::sweep::{Source, Sweep};
use ludwig_math::area::{Span, loop_area};
use ludwig_math::curve::Plane;
use ludwig_math::tol::{MAX_TOL, Tol};
use ludwig_math::vec::{Dir3, Point2, Point3};

/// A ring of the region: its points, and how it goes on from each.
pub(crate) type Ring = (Vec<Point2>, Vec<Span>);

/// A piece of the way, from one joint to another.
#[derive(Clone, Copy)]
pub(crate) struct Stretch {
    pub from: usize,
    pub to: usize,
    /// What its faces are called by.
    pub name: usize,
}

/// The circle, ellipse or helix that an edge is a part of.
pub(crate) struct Round {
    pub center: Point3,
    pub axis: Dir3,
    pub bend: Bend,
}

/// A side of the region from `a` to `b`, the solid on its left. `span` is as the ring has it, which goes the other way unless `forward`.
#[derive(Clone, Copy)]
pub(crate) struct Side {
    pub a: Point2,
    pub b: Point2,
    pub span: Span,
    pub forward: bool,
}

impl Side {
    /// The point its span starts at in the ring.
    pub fn first(self) -> Point2 {
        if self.forward { self.a } else { self.b }
    }
}

/// A side that is one face all along, on this plane.
pub(crate) struct Whole {
    pub plane: Plane,
    /// Whether, on a closed way, the edge that goes on with it is the outline and the one that comes back the hole.
    pub onward: bool,
}

pub(crate) trait Way {
    fn joints(&self) -> usize;
    fn stretches(&self) -> Vec<Stretch>;
    fn closed(&self) -> bool;
    /// Where a point of the region is at a joint.
    fn at(&self, joint: usize, p: Point2) -> Point3;
    /// What a round span of the region lies on at a joint.
    fn bow(&self, joint: usize, center: Point2, ccw: bool, radius: f64) -> Round;
    /// What a point of the region follows along a stretch, unless it goes straight.
    fn bend(&self, stretch: usize, p: Point2) -> Option<Round>;
    /// What a side makes along a stretch.
    fn surface(&self, stretch: usize, side: Side) -> Surface;
    /// Whether a side makes one flat face all along.
    fn whole(&self, _: Side) -> Option<Whole> {
        None
    }
    /// The plane the region lies in at a joint, looking on.
    fn cap(&self, joint: usize) -> Plane;
}

/// Why the region makes no solid along the way.
pub(crate) struct Faulty {
    pub faults: Vec<Fault>,
    /// From which joint of the way to which the two parts lie that a fault names.
    pub spots: Vec<Option<[[usize; 2]; 2]>>,
}

struct Carrying<'a, W> {
    way: &'a W,
    stretches: Vec<Stretch>,
    tol: Tol,
    draft: Draft,
    sources: Vec<Source>,
    /// The joints each face goes from and to, and the one each vertex is at.
    reach: Vec<[usize; 2]>,
    rows: Vec<usize>,
    /// The region's loops at the start and at the end.
    caps: [Vec<Vec<Step>>; 2],
}

/// One ring all along the way.
struct Around<'a> {
    ring: usize,
    points: &'a [Point2],
    spans: &'a [Span],
    forward: bool,
    /// Its first vertex; those of one joint follow those of the joint before.
    first: usize,
    /// The edge of each of its spans at each joint.
    across: Vec<Vec<Option<usize>>>,
    /// The edge of each of its points along each stretch.
    along: Vec<Vec<Option<usize>>>,
}

impl Around<'_> {
    fn vertex(&self, joint: usize, point: usize) -> usize {
        self.first + joint * self.points.len() + point
    }

    fn side(&self, span: usize, [a, b]: [usize; 2]) -> Side {
        Side { a: self.points[a], b: self.points[b], span: self.spans[span], forward: self.forward }
    }
}

pub(crate) fn area(points: &[Point2], spans: &[Span]) -> f64 {
    let loose = Tol::new(MAX_TOL).expect("the widest tolerance there is");
    loop_area(points, spans, loose).unwrap_or(0.0)
}

/// The body the region makes along the way. Of the rings the first is the outline and the others are holes.
pub(crate) fn carried(way: &impl Way, rings: &[Ring], tol: Tol) -> Result<Sweep, Faulty> {
    let (draft, stretches) = (Draft::default(), way.stretches());
    let mut c =
        Carrying { way, stretches, tol, draft, sources: vec![], reach: vec![], rows: vec![], caps: [vec![], vec![]] };
    for (ring, (points, spans)) in rings.iter().enumerate() {
        // The solid on the left: the outline goes round counter-clockwise, a hole clockwise.
        c.ring(ring, points, spans, (area(points, spans) > 0.0) == (ring == 0));
    }
    if !way.closed() {
        let caps = std::mem::take(&mut c.caps);
        for ((joint, back), loops) in [(0, true), (way.joints() - 1, false)].into_iter().zip(caps) {
            let on = way.cap(joint);
            let plane = if back { Plane::new(on.origin(), -on.normal()) } else { on };
            c.draft.faces.push(DraftFace { surface: Surface::Plane(plane), loops });
            c.sources.push(if back { Source::Start } else { Source::End });
            c.reach.push([joint; 2]);
        }
    }
    let arcs: Vec<[usize; 2]> = c.draft.arcs.iter().map(|a| a.ends).collect();
    let spot = |part: Part| match part {
        Part::Vertex(v) => [c.rows[v]; 2],
        Part::Edge([a, b]) => [c.rows[a].min(c.rows[b]), c.rows[a].max(c.rows[b])],
        Part::Arc(n) => [c.rows[arcs[n][0]], c.rows[arcs[n][1]]],
        Part::Face(f) => c.reach[f],
    };
    let spots = |f: &Fault| match *f {
        Fault::Meet { a, b } | Fault::Unjudged { a, b } => Some([a, b].map(spot)),
        _ => None,
    };
    let body = Body::new(c.draft).map_err(|faults| Faulty { spots: faults.iter().map(spots).collect(), faults })?;
    Ok(Sweep { body, sources: c.sources })
}

impl<W: Way> Carrying<'_, W> {
    fn arc(&mut self, round: Round, ends: [usize; 2]) -> Option<usize> {
        let Round { center, axis, bend } = round;
        self.draft.arcs.push(DraftArc { center, axis, ends, bend });
        Some(self.draft.arcs.len() - 1)
    }

    fn ring(&mut self, ring: usize, points: &[Point2], spans: &[Span], forward: bool) {
        let (n, joints) = (points.len(), self.way.joints());
        let first = self.draft.vertices.len();
        for joint in 0..joints {
            let row = points.iter().map(|p| Vertex { at: self.way.at(joint, *p), tol: self.tol });
            self.draft.vertices.extend(row);
            self.rows.extend(points.iter().map(|_| joint));
        }
        let mut of = Around { ring, points, spans, forward, first, across: vec![], along: vec![] };
        for joint in 0..joints {
            let row = (0..n).map(|span| self.bow(&of, joint, span)).collect();
            of.across.push(row);
        }
        for stretch in 0..self.stretches.len() {
            let row = (0..n).map(|point| self.bend(&of, stretch, point)).collect();
            of.along.push(row);
        }
        for span in 0..n {
            let next = (span + 1) % n;
            self.side(&of, span, if forward { [span, next] } else { [next, span] });
        }
        if !self.way.closed() {
            self.ends(&of);
        }
    }

    /// What the ring adds to the faces at both ends.
    fn ends(&mut self, of: &Around) {
        let (n, last) = (of.points.len(), self.way.joints() - 1);
        for (k, (loops, joint)) in self.caps.iter_mut().zip([0, last]).enumerate() {
            let step = |v: usize, span: usize| Step { from: of.vertex(joint, v), arc: of.across[joint][span] };
            loops.push(if (k == 0) == of.forward {
                (0..n).map(|i| step(i, i)).collect()
            } else {
                (0..n).rev().map(|i| step(i, (i + n - 1) % n)).collect()
            });
        }
    }

    /// The edge of a round span where the region lies at a joint.
    fn bow(&mut self, of: &Around, joint: usize, span: usize) -> Option<usize> {
        let Span::Arc { center, ccw } = of.spans[span] else { return None };
        let ends = [span, (span + 1) % of.points.len()].map(|p| of.vertex(joint, p));
        self.arc(self.way.bow(joint, center, ccw, center.distance(of.points[span])), ends)
    }

    /// The edge of a point along a stretch.
    fn bend(&mut self, of: &Around, stretch: usize, point: usize) -> Option<usize> {
        let s = self.stretches[stretch];
        let ends = [s.from, s.to].map(|joint| of.vertex(joint, point));
        self.arc(self.way.bend(stretch, of.points[point])?, ends)
    }

    /// The faces of a side from point `a` to `b`: one all along, or one for each stretch.
    fn side(&mut self, of: &Around, span: usize, [a, b]: [usize; 2]) {
        let side = of.side(span, [a, b]);
        if let Some(whole) = self.way.whole(side) {
            self.whole(of, whole, [a, b]);
            self.sources.push(Source::Side { ring: of.ring, span });
            self.reach.push([0, self.way.joints() - 1]);
            return;
        }
        let step = |joint: usize, point: usize, arc: Option<usize>| Step { from: of.vertex(joint, point), arc };
        for (k, s) in self.stretches.iter().enumerate() {
            let l = vec![
                step(s.to, a, of.across[s.to][span]),
                step(s.to, b, of.along[k][b]),
                step(s.from, b, of.across[s.from][span]),
                step(s.from, a, of.along[k][a]),
            ];
            self.draft.faces.push(DraftFace { surface: self.way.surface(k, side), loops: vec![l] });
            self.sources.push(Source::Along { ring: of.ring, span, piece: s.name });
            self.reach.push([s.from, s.to]);
        }
    }

    fn whole(&mut self, of: &Around, whole: Whole, [a, b]: [usize; 2]) {
        let on = |v: usize| -> Vec<Step> {
            let step = |(k, s): (usize, &Stretch)| Step { from: of.vertex(s.from, v), arc: of.along[k][v] };
            self.stretches.iter().enumerate().map(step).collect()
        };
        let back = |v: usize| -> Vec<Step> {
            let step = |(k, s): (usize, &Stretch)| Step { from: of.vertex(s.to, v), arc: of.along[k][v] };
            self.stretches.iter().enumerate().rev().map(step).collect()
        };
        let span = if of.forward { a } else { b };
        let loops = if self.way.closed() {
            if whole.onward { vec![on(a), back(b)] } else { vec![back(b), on(a)] }
        } else {
            let last = self.way.joints() - 1;
            let mut all = on(a);
            all.push(Step { from: of.vertex(last, a), arc: of.across[last][span] });
            all.extend(back(b));
            all.push(Step { from: of.vertex(0, b), arc: of.across[0][span] });
            vec![all]
        };
        self.draft.faces.push(DraftFace { surface: Surface::Plane(whole.plane), loops });
    }
}
