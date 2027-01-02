//! Lines that are no body's, as someone drew them in a view: which stretches of each lie behind the bodies. Such a line is split where
//! an edge of a body crosses it in the view and where it goes through a face, and one place on each piece decides for all of it, as on
//! an edge.

use super::{
    ASKED, BESIDE, Bend, Depth, NEAR, Piece, Placed, Ready, Scene, Strand, Unseen, covered, crossings, within,
};
use crate::body::Body;
use crate::draft::Surface;
use crate::near::each_close;
use ludwig_math::area::{Span, arc_sweep};
use ludwig_math::curve::Circle2;
use ludwig_math::effort::Effort;
use ludwig_math::free::Free;
use ludwig_math::interval::Box3;
use ludwig_math::num::atan2;
use ludwig_math::sorted::sort_by;
use ludwig_math::transform::Transform;
use ludwig_math::vec::{Dir3, Point2, Point3};

/// A line as it lies in a view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Laid {
    /// In the view's own x and y.
    pub ends: [Point2; 2],
    /// How it goes from the one to the other; equal ends of an arc make a full circle.
    pub span: Span,
    /// How far before the plane of the view each end lies, less than 0 behind it. A bent line lies as far all along.
    pub depth: [f64; 2],
}

impl Laid {
    fn strand(&self) -> Strand {
        let [a, b] = self.ends;
        let bend = match self.span {
            Span::Line => None,
            Span::Arc { center, ccw } => {
                let out = a - center;
                let circle = Circle2 { center, radius: out.length() };
                Some(Bend::Round { circle, from: atan2(out.y, out.x), sweep: arc_sweep(a, b, center, ccw) })
            }
            Span::Free { way } => Some(Bend::Oval(Free::through(a, way, b))),
        };
        Strand { faces: [0; 2], ends: self.ends, bend, depth: Depth::Straight(self.depth), cut: false, buried: false }
    }
}

impl<K: PartialEq + Copy> Scene<K> {
    /// The stretches of each of the `lines` that lie behind the bodies, each from 0 at its start to 1 at its end, in order. A line on a
    /// face lies before it, and one before the plane of the view is never hidden; nor is one too short to ask about.
    pub fn behind(
        &mut self,
        bodies: &[(K, &Body, Transform)],
        clear: impl Fn(K) -> bool,
        lines: &[Laid],
    ) -> Result<Vec<Vec<[f64; 2]>>, Unseen> {
        if !self.bodies.iter().map(|kept| kept.key).eq(bodies.iter().map(|body| body.0)) {
            self.look_through(bodies, clear)?;
        }
        let placed: Vec<(&Body, &Placed)> =
            bodies.iter().zip(&self.bodies).map(|((_, body, _), kept)| (*body, &kept.placed)).collect();
        let own: Vec<Strand> = lines.iter().map(Laid::strand).collect();
        let mine: Vec<&Strand> = own.iter().collect();
        let asked: Vec<usize> = (0..own.len()).filter(|i| own[*i].length() > 2.0 * BESIDE).collect();
        let mut pieces = Vec::new();
        for (i, cuts) in asked.iter().zip(self.splits(&placed, &asked.iter().map(|i| mine[*i]).collect::<Vec<_>>())) {
            let (line, mut from) = (mine[*i], 0.0);
            for to in cuts {
                let asked = from + (to - from) * ASKED;
                pieces.push(Piece { of: *i, from, to, asked, at: line.at(asked), depth: line.depth(asked) });
                from = to;
            }
        }
        let every: Vec<usize> = (0..own.len()).collect();
        let mut out: Vec<Vec<[f64; 2]>> = vec![vec![]; own.len()];
        for (piece, hidden) in pieces.iter().zip(covered(&placed, &mine, &every, &pieces, &mut Effort::all())) {
            if !hidden || piece.depth > NEAR {
                continue;
            }
            match out[piece.of].last_mut() {
                Some(last) if last[1] == piece.from => last[1] = piece.to,
                _ => out[piece.of].push([piece.from, piece.to]),
            }
        }
        Ok(out)
    }

    /// Where each line has to be split, its end last.
    fn splits(&self, placed: &[(&Body, &Placed)], lines: &[&Strand]) -> Vec<Vec<f64>> {
        let edges: Vec<&Strand> = self.bodies.iter().flat_map(|kept| &kept.strands).collect();
        let over: Vec<Box3> = self.bodies.iter().flat_map(|kept| &kept.boxes).copied().collect();
        let boxes: Vec<Box3> = lines.iter().map(|line| line.bounds()).collect();
        let mut cuts: Vec<Vec<f64>> = lines.iter().map(|line| line.through()).collect();
        let (own, theirs) = (Ready::of(lines), Ready::of(&edges));
        each_close(&boxes, &over, |i, j| {
            let both = |p: &Point2| within(&boxes[i], *p) && within(&over[j], *p);
            let ends = lines[i].ends.into_iter().chain(edges[j].ends);
            for p in crossings(lines[i], edges[j]).into_iter().chain(ends).filter(both) {
                if let (Some(t), Some(_)) = (own.on(i, p), theirs.on(j, p)) {
                    cuts[i].push(t);
                }
            }
        });
        // Only one that goes into the depth of the view can go through a face.
        let deep: Vec<usize> = (0..lines.len()).filter(|i| lines[*i].level().is_none()).collect();
        let reach = |i: &usize| {
            let (b, [far, near]) = (boxes[*i], lines[*i].depths());
            Box3 { min: Point3::new(b.min.x, b.min.y, far), max: Point3::new(b.max.x, b.max.y, near) }
        };
        let reach: Vec<Box3> = deep.iter().map(reach).collect();
        for (body, at) in placed {
            each_close(&reach, &at.boxes, |n, face| {
                let i = deep[n];
                cuts[i].extend(at.pierced(&body.faces[face].surface, lines[i]));
            });
        }
        for (line, cuts) in lines.iter().zip(&mut cuts) {
            let gap = 2.0 * BESIDE / line.length();
            cuts.retain(|t| *t > gap && *t < 1.0 - gap);
            sort_by(cuts, f64::total_cmp);
            cuts.dedup_by(|b, a| *b - *a <= gap);
            cuts.push(1.0);
        }
        cuts
    }
}

impl Placed {
    /// Where a straight line of the view may go through what a face lies on, past its edges too.
    fn pierced(&self, surface: &Surface, line: &Strand) -> Vec<f64> {
        let place = |t: f64| {
            let p = line.at(t);
            self.own.apply_point(Point3::new(p.x, p.y, line.depth(t)))
        };
        let (from, till) = (place(0.0), place(1.0));
        let Some(way) = Dir3::new(till - from).map(|way| way.vec()) else { return vec![] };
        let long = from.distance(till);
        match surface {
            Surface::Plane(plane) => {
                let [a, b] = [from, till].map(|p| plane.signed_distance(p));
                if (a > 0.0) == (b > 0.0) { vec![] } else { vec![a / (a - b)] }
            }
            Surface::Cylinder(c) => {
                let found = c.sight(from, way, 0.0);
                found.map_or_else(Vec::new, |(middle, half)| [middle - half, middle + half].map(|t| t / long).into())
            }
            Surface::Turned(_) | Surface::Rising(_) => {
                let of = surface.patch().expect("one of the two");
                of.pierced(from, way, long).into_iter().map(|(t, _)| t / long).collect()
            }
        }
    }
}
