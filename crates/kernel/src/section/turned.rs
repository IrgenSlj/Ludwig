//! A turned face cut level or through its axis: in circles round the axis, or in its meridian on one side of it or both.
//! Any other plane is for `slant.rs`, or `rising.rs` where it cuts a ring; so is any that cuts a face that rises as it
//! turns.

use super::{Cut, CutArc, Hit, Unclear};
use crate::draft::{Meridian, Rising, Turned};
use crate::surface::{corners, parallel};
use crate::turned::{RADIAN, spoke};
use ludwig_math::curve::Arc3;
use ludwig_math::transform::Frame;
use ludwig_math::vec::{Dir3, Point3, Vec3};

/// Pieces of one face from a cut to a cut, with the arc each follows.
pub(super) type Pieces = Vec<([Hit; 2], Option<CutArc>)>;

/// Adds the pieces of a cut that goes from one place to another by way of others within the face: what each follows,
/// and its end.
pub(super) fn strung([from, to]: [Hit; 2], ends: Vec<(Option<CutArc>, Point3)>, fresh: &mut usize, out: &mut Pieces) {
    let (mut last, count) = (from, ends.len());
    for (k, (arc, at)) in ends.into_iter().enumerate() {
        let next = if k + 1 == count { to } else { Hit::within(at, fresh) };
        out.push(([last, next], arc));
        last = next;
    }
}

impl Cut<'_> {
    /// The pieces the plane cuts from a turned face. `fresh` is the first place no edge has; places from there on are
    /// taken for tips the cut runs over.
    pub(super) fn turned(
        &self,
        t: &Turned,
        face: usize,
        hits: Vec<(usize, Hit)>,
        fresh: &mut usize,
    ) -> Result<Pieces, Unclear> {
        let n = self.plane.normal();
        let f = &self.body.faces[face];
        let tol =
            f.loops[0].clone().map(|c| self.body.vertices[self.body.coedges[c].from].tol.mm()).fold(0.0, f64::max);
        if self.body.trimmed(f, &self.body.flat(f)) {
            // Its circle or ellipse is held against the outline as it is, whichever way the plane lies.
            let clear = hits.is_empty() && !self.reached(face, tol);
            return if clear { Ok(vec![]) } else { self.slanted(t, face, hits, fresh) };
        }
        if parallel(t.axis.z(), n) {
            return self.rounds(t, face, &hits);
        }
        let sideways = n.vec() - t.axis.z() * n.dot(t.axis.z());
        let through =
            self.plane.signed_distance(t.axis.origin).abs() <= 2.0 * tol && (n.vec() - sideways).length() < 1e-9;
        if let Some(n) = Dir3::new(sideways).filter(|_| through) {
            return self.meridians(t, face, &hits, n, fresh);
        }
        if hits.is_empty() && !self.reached(face, tol) {
            return Ok(vec![]);
        }
        match &t.meridian {
            Meridian::Arc { circle, .. } if circle.center.x != 0.0 => {
                // The surface is told from half a turn before its x to half a turn after: so the face is put in the
                // middle.
                let (from, to) = corners(&self.body.flat(f)[0]);
                let half = 0.5 * (to.x - from.x) / RADIAN;
                let x = Dir3::new(spoke(&t.axis, from.x / RADIAN + half));
                let of = Turned { axis: Frame::new(t.axis.origin, t.axis.z(), x), ..*t };
                self.rising(&of.into(), [-half, half], face, hits, fresh)
            }
            _ => self.slanted(t, face, hits, fresh),
        }
    }

    /// The pieces the plane cuts from a face that rises as it turns.
    pub(super) fn risen(
        &self,
        r: &Rising,
        face: usize,
        hits: Vec<(usize, Hit)>,
        fresh: &mut usize,
    ) -> Result<Pieces, Unclear> {
        if hits.is_empty() && !self.reached(face, 0.0) {
            return Ok(vec![]);
        }
        let (from, to) = corners(&self.body.flat(&self.body.faces[face])[0]);
        self.rising(r, [from.x / RADIAN, to.x / RADIAN], face, hits, fresh)
    }

    /// Whether a face lies on both sides of the plane; one that does not is passed by, or touched between its edges.
    fn reached(&self, face: usize, tol: f64) -> bool {
        let (f, n) = (&self.body.faces[face], self.plane.normal().vec());
        let (low, high) = self.body.reach(f, &self.body.flat(f), n);
        let level = self.plane.origin().to_vec().dot(n);
        low < level - tol && level + tol < high
    }

    /// A level cut: both meridians of the face are cut at one height, once or twice.
    fn rounds(&self, t: &Turned, face: usize, hits: &[(usize, Hit)]) -> Result<Pieces, Unclear> {
        let unclear = Unclear::Corners { face };
        // For each height, where the face lies on the left of its outline: the cut on its left side and on its right.
        let mut found = [[None; 2]; 2];
        for (c, h) in hits {
            let up = self.body.step(*c, &(*t).into()).y;
            if up == 0.0 {
                return Err(unclear);
            }
            let right = up > 0.0;
            if found[usize::from(right == h.leaves)][usize::from(right)].replace(*h).is_some() {
                return Err(unclear);
            }
        }
        let apart = |k: usize| match (found[0][k], found[1][k]) {
            (Some(a), Some(b)) => a.at != b.at,
            (a, b) => a.is_some() == found[0][1 - k].is_some() && b.is_some() == found[1][1 - k].is_some(),
        };
        if !apart(0) || !apart(1) {
            // The plane touches the lowest or the highest circle: nothing lies between its two sides.
            let touch = |k: usize| match (found[0][k], found[1][k]) {
                (Some(a), Some(b)) => Ok(Some((if a.leaves { [b, a] } else { [a, b] }, None))),
                (None, None) => Ok(None),
                _ => Err(unclear),
            };
            return Ok([touch(0)?, touch(1)?].into_iter().flatten().collect());
        }
        let mut all = vec![];
        for pair in found {
            let [Some(left), Some(right)] = pair else { continue };
            let on = t.axis.to_local(left.at).z;
            let (ends, axis) = if right.leaves { ([left, right], t.axis.z()) } else { ([right, left], -t.axis.z()) };
            let arc = Arc3::between(t.axis.origin + t.axis.z() * on, axis, ends[0].at, ends[1].at);
            all.push((ends, arc.map(CutArc::Round)));
        }
        Ok(all)
    }

    /// A cut through the axis runs along the meridian, up on the side that `z × n` points to and down on the other. At
    /// a tip the two sides join.
    fn meridians(
        &self,
        t: &Turned,
        face: usize,
        hits: &[(usize, Hit)],
        n: Dir3,
        fresh: &mut usize,
    ) -> Result<Pieces, Unclear> {
        let unclear = Unclear::Corners { face };
        let (z, body) = (t.axis.z(), self.body);
        let out = z.vec().cross(n.vec());
        // The face from below: its left and its right side, and the lower and the upper end of both.
        let mut above = [None; 2];
        let mut tips: [Option<usize>; 2] = [None; 2];
        let mut at_tip = [[None; 2]; 2];
        let mut on_circle = [[None; 2]; 2];
        for c in body.faces[face].loops[0].clone() {
            let step = body.step(c, &(*t).into());
            let here = || hits.iter().filter(|(i, _)| *i == c).map(|(_, h)| *h);
            let ends = [body.coedges[c].from, body.coedges[body.coedges[c].next].from];
            if step.y == 0.0 {
                for h in here() {
                    let line = usize::from((h.at - t.axis.origin).dot(out) < 0.0);
                    if on_circle[usize::from(step.x < 0.0)][line].replace(h).is_some() {
                        return Err(unclear);
                    }
                }
                continue;
            }
            let side = usize::from(step.y > 0.0);
            let ends = if side == 1 { ends } else { [ends[1], ends[0]] };
            let tip = ends.map(|v| t.axis.to_uv(body.vertices[v].at).to_vec().length() <= body.vertices[v].tol.mm());
            for (end, v) in ends.into_iter().enumerate() {
                if tip[end] {
                    tips[end] = Some(v);
                } else if above[side].replace(self.above(v)).is_some_and(|other| other != self.above(v)) {
                    return Err(unclear);
                }
            }
            for h in here() {
                let near = |end: usize| tip[end] && h.at == body.vertices[ends[end]].at;
                let Some(end) = [0, 1].into_iter().find(|e| near(*e)) else { return Err(unclear) };
                above[side].get_or_insert(true);
                at_tip[end][side] = Some(h);
            }
        }
        let above = above.map(|a| a.unwrap_or(false));
        let middle = body.middle(face);
        let lines: &[usize] = match above {
            // As the angle grows the face goes below on the first side and comes up on the second.
            [true, false] => &[0],
            [false, true] => &[1],
            [a, _] if a == ((middle - t.axis.origin).dot(n.vec()) > 0.0) => &[],
            [true, true] => &[0, 1],
            [false, false] => &[1, 0],
        };
        let mut used = 0;
        let mut ends = [[None; 2]; 2];
        for end in [0, 1] {
            let found = on_circle[end].iter().chain(&at_tip[end]).flatten().count();
            used += found;
            for (k, line) in lines.iter().enumerate() {
                ends[*line][end] = match tips[end] {
                    None => on_circle[end][*line],
                    Some(_) if lines.len() == 1 => at_tip[end][usize::from(above[1])],
                    Some(_) if above[0] => at_tip[end][k],
                    // It runs over the tip and out on the other side.
                    Some(v) => {
                        let v = &body.vertices[v];
                        let (at, tol) = (v.at, v.tol.mm());
                        Some(Hit { place: *fresh + end, at, up: Vec3::ZERO, bend: None, leaves: true, tol })
                    }
                };
            }
        }
        *fresh += 2;
        if used != hits.len() {
            return Err(unclear);
        }
        lines
            .iter()
            .map(|line| {
                let [Some(low), Some(high)] = ends[*line] else { return Err(unclear) };
                let ends = if *line == 0 { [low, high] } else { [high, low] };
                let arc = match &t.meridian {
                    Meridian::Line(_) => None,
                    Meridian::Arc { circle, ccw } => {
                        let c = circle.center;
                        let way = if *line == 0 { out } else { -out };
                        let center: Point3 = t.axis.origin + way * c.x + z * c.y;
                        Arc3::between(center, if *ccw { n } else { -n }, ends[0].at, ends[1].at).map(CutArc::Round)
                    }
                };
                Ok((ends, arc))
            })
            .collect()
    }
}
