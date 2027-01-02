//! Every face of a body moved out or in, square to itself, by a distance of its own; and the layer between two such bodies.
//! The parts keep their numbers and their joins: a corner goes to where its moved faces meet, and an edge stays between its two
//! faces. Where a face or an edge would be used up the body has no such copy, and that is refused by name.

use crate::body::{Body, Course};
use crate::boolean::{Join, Joined, Refusal, join};
use crate::cone::Slope;
use crate::crossing::Crossing;
use crate::draft::{Bend, Cylinder, Meridian, Surface, Turned};
use crate::fault::{Fault, Part};
use crate::oval::Turn;
use crate::pipes::{Pipes, Stand};
use crate::turned::half;
use ludwig_math::curve::{Circle2, Line2, Plane};
use ludwig_math::fitted::Fitted;
use ludwig_math::tol::{MAX_TOL, RESOLUTION, Tol};
use ludwig_math::vec::{Dir3, Point3, Vec3};
use std::f64::consts::PI;
use std::fmt;

/// Why a body's faces cannot be moved so far.
#[derive(Clone, Debug, PartialEq)]
pub enum Unmoved {
    /// There is no distance for every face, or one is no number.
    Distances,
    /// This face rises as it turns, and no such body has its faces moved yet.
    Rising { face: usize },
    /// The part shrinks to nothing on the way.
    Gone(Part),
    /// The faces round this vertex no longer meet in one point.
    Apart { vertex: usize },
    /// The moved faces bound no solid: parts of them run into each other.
    Unsound(Fault),
    /// The layer goes further in than the whole body reaches: nothing is left inside it.
    Thick,
    /// The layer is not to be had between the two bodies.
    Unlayered(Refusal),
}

impl fmt::Display for Unmoved {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Unmoved::Distances => write!(f, "every face needs a distance"),
            Unmoved::Rising { face } => write!(f, "face {face} rises as it turns, and cannot be moved yet"),
            Unmoved::Gone(part) => write!(f, "{part} is used up at this distance"),
            Unmoved::Apart { vertex } => write!(f, "the faces round vertex {vertex} no longer meet in a point"),
            Unmoved::Unsound(fault) => write!(f, "the moved faces make no solid: {fault}"),
            Unmoved::Thick => write!(f, "a wall this thick leaves no room inside"),
            Unmoved::Unlayered(why) => write!(f, "there is no layer between: {why}"),
        }
    }
}

impl Surface {
    /// The same surface so far out of the solid, or into it. `None` when it shrinks to nothing.
    fn moved(&self, by: f64) -> Option<Surface> {
        let round = |r: f64, out: bool| Some(if out { r + by } else { r - by }).filter(|r| *r > RESOLUTION);
        Some(match self {
            Surface::Plane(p) => Surface::Plane(Plane::new(p.frame.origin + p.normal() * by, p.normal())),
            Surface::Cylinder(c) => Surface::Cylinder(Cylinder { radius: round(c.radius, !c.hollow)?, ..*c }),
            Surface::Turned(t) => {
                let meridian = match t.meridian {
                    Meridian::Line(l) => {
                        Meridian::Line(Line2 { origin: l.origin + t.meridian.front(l.origin) * by, ..l })
                    }
                    Meridian::Arc { circle, ccw } => {
                        Meridian::Arc { circle: Circle2 { radius: round(circle.radius, ccw)?, ..circle }, ccw }
                    }
                };
                Surface::Turned(Turned { meridian, ..*t })
            }
            // Moved out it is no longer as steep everywhere: another kind of surface.
            Surface::Rising(_) => return None,
        })
    }

    /// How far out of the solid a point lies, and the way out there.
    pub(crate) fn out(&self, p: Point3) -> (f64, Vec3) {
        match self {
            Surface::Plane(plane) => (plane.signed_distance(p), plane.normal().vec()),
            Surface::Cylinder(c) => {
                let t = c.turned();
                (-t.meridian.within(half(&t.axis, p).0), t.front(p))
            }
            Surface::Turned(t) => (-t.meridian.within(half(&t.axis, p).0), t.front(p)),
            Surface::Rising(r) => (-r.within(p), r.front(p)),
        }
    }
}

/// The point nearest to `from` that lies on all of these surfaces.
fn corner(on: &[&Surface], from: Point3) -> Option<Point3> {
    let mut p = from;
    for _ in 0..40 {
        // Each surface is a plane this near. What one asks for counts only square to what those before it have settled.
        let mut open: Vec<(f64, Vec3)> = on.iter().map(|s| s.out(p)).collect();
        if open.iter().all(|(off, _)| off.abs() <= 1e-3 * RESOLUTION) {
            break;
        }
        let mut step = Vec3::ZERO;
        while let Some(k) = (0..open.len()).max_by(|i, j| open[*i].1.length().total_cmp(&open[*j].1.length())) {
            let (off, n) = open.swap_remove(k);
            let l = n.length();
            // Two faces that go on into each other ask for the same thing.
            if l < 1e-6 {
                break;
            }
            let (n, go) = (n * (1.0 / l), -off / l);
            step += n * go;
            for (off, m) in &mut open {
                let along = m.dot(n);
                *off += along * go;
                *m = *m - n * along;
            }
        }
        p = p + step;
        if step.length() <= 1e-3 * RESOLUTION {
            break;
        }
    }
    on.iter().all(|s| s.out(p).0.abs() <= RESOLUTION).then_some(p)
}

impl Body {
    /// The body with each face moved out of the solid by its distance, or into it by a negative one, in mm.
    pub fn with_faces_moved(&self, by: &[f64]) -> Result<Body, Unmoved> {
        if by.len() != self.faces.len() || !by.iter().all(|d| d.is_finite()) {
            return Err(Unmoved::Distances);
        }
        if let Some(face) = self.rising() {
            return Err(Unmoved::Rising { face });
        }
        let mut draft = self.draft();
        for (i, (f, d)) in draft.faces.iter_mut().zip(by).enumerate() {
            f.surface = f.surface.moved(*d).ok_or(Unmoved::Gone(Part::Face(i)))?;
        }
        let mut round: Vec<Vec<usize>> = vec![vec![]; self.vertices.len()];
        for c in &self.coedges {
            round[c.from].push(c.face);
        }
        let seams = self.seams();
        for (v, faces) in round.iter().enumerate() {
            let vertex = &mut draft.vertices[v];
            let on = faces.iter().map(|f| &draft.faces[*f].surface).chain(seams[v].as_ref());
            let on: Vec<&Surface> = on.collect();
            let turns = self.turns_back(v, faces, &on);
            let at = self.tip(faces, vertex.at, vertex.tol.mm(), by).or(turns).or_else(|| corner(&on, vertex.at));
            vertex.at = at.ok_or(Unmoved::Apart { vertex: v })?;
            let off = on.iter().fold(vertex.tol.mm(), |t, s| t.max(s.off(vertex.at) + 0.01 * RESOLUTION));
            vertex.tol = Tol::new(off.min(MAX_TOL)).ok_or(Unmoved::Apart { vertex: v })?;
        }
        let faces: Vec<Surface> = draft.faces.iter().map(|f| f.surface).collect();
        for (i, a) in draft.arcs.iter_mut().enumerate() {
            // An arc keeps its axis, and goes along it with its ends.
            let old = &self.arcs[i];
            if matches!(a.bend, Bend::Fitted(_)) {
                let [p, q] = a.ends.map(|v| draft.vertices[v].at);
                let limit = a.ends.iter().fold(RESOLUTION, |t, v| t.max(draft.vertices[*v].tol.mm()));
                let now = self.fitted_anew(i, &faces, [p, q], limit).ok_or(Unmoved::Gone(Part::Arc(i)))?;
                a.bend = Bend::Fitted(now);
                continue;
            }
            if matches!(a.bend, Bend::Oval { .. }) {
                // It lies where its two faces now meet, and runs the way it did.
                let turn = self.oval_faces(i).and_then(|[f, g]| match (faces[f], faces[g]) {
                    (Surface::Plane(p), Surface::Cylinder(c)) => Turn::cut(&c, &p),
                    (Surface::Plane(p), Surface::Turned(t)) => {
                        if let Slope::Ellipse(turn) = t.sloped(&p) {
                            Some(turn)
                        } else {
                            None
                        }
                    }
                    // Two equal ones that grew alike still cross in the planes they did.
                    (one, two) => {
                        let same = |t: &Turn| t.axis.dot(a.axis).abs() > 1.0 - 1e-9;
                        Crossing::of(&one, &two, RESOLUTION)?.turns.into_iter().find(same)
                    }
                });
                let turn = turn.ok_or(Unmoved::Gone(Part::Arc(i)))?;
                let axis = if turn.axis.dot(a.axis) > 0.0 { turn.axis } else { -turn.axis };
                (a.center, a.axis, a.bend) = (turn.center, axis, turn.bend);
                let [p, q] = a.ends.map(|v| draft.vertices[v].at);
                let sweep = |c: &Course| if let Course::Oval(arc) = c { arc.sweep } else { 0.0 };
                // One that has shrunk past nothing goes nearly all the way round instead.
                let now = Turn::from(&*a).between(p, q).map_or(0.0, |c| sweep(&c));
                if now <= 0.0 || (now - sweep(&old.curve)).abs() >= PI {
                    return Err(Unmoved::Gone(Part::Arc(i)));
                }
                continue;
            }
            let [p, q] = a.ends.map(|v| draft.vertices[v].at);
            let level = |p: Point3| a.center + a.axis * (p - a.center).dot(a.axis.vec());
            a.center = level(p).lerp(level(q), 0.5);
            let was = self.vertices[a.ends[0]].at - Turn::of(&old.curve, true).center;
            if (p - a.center).dot(was) <= 0.0 {
                return Err(Unmoved::Gone(Part::Arc(i)));
            }
        }
        for j in self.joints().filter(|j| j.arc.is_none()) {
            let [a, b] = j.ends;
            let was = self.vertices[b].at - self.vertices[a].at;
            if (draft.vertices[b].at - draft.vertices[a].at).dot(was) <= 0.0 {
                return Err(Unmoved::Gone(Part::Edge(j.ends)));
            }
        }
        Body::new(draft).map_err(|faults| Unmoved::Unsound(faults.into_iter().next().unwrap_or(Fault::Empty)))
    }

    /// Where the two faces of a fitted edge, as they lie now, meet between two points, the way it ran. `None` when it has shrunk past nothing.
    fn fitted_anew(&self, arc: usize, now: &[Surface], [p, q]: [Point3; 2], limit: f64) -> Option<Fitted> {
        let (Course::Fitted(was), [f, g]) = (&self.arcs[arc].curve, self.oval_faces(arc)?) else { return None };
        if let Stand::Cross(pipes) = Pipes::of(&now[f], &now[g], RESOLUTION) {
            return pipes.between([p, q], was, limit);
        }
        let (Surface::Plane(plane), Surface::Turned(t)) = (now[f], now[g]) else { return None };
        let Slope::Open(cut) = t.sloped(&plane) else { return None };
        let on = cut.far(q) - cut.far(p);
        let [r, s] = was.ends().map(|p| cut.far(p));
        // One that has shrunk past nothing would run the other way.
        let curve = cut.through([p, q].into_iter()).filter(|_| on * (s - r) > 0.0)?;
        Some(if on > 0.0 { curve } else { curve.reversed() })
    }

    /// Of each vertex at the end of a seam, the plane through the seam and the axis: the two halves of a cylinder or a cone leave open
    /// where along the round they meet, and the seam stays straight only when both its ends stay in that plane.
    fn seams(&self) -> Vec<Option<Surface>> {
        let mut all = vec![None; self.vertices.len()];
        for j in self.joints().filter(|j| j.arc.is_none()) {
            let [one, two] = j.faces.map(|f| self.faces[f].surface);
            let axis = match (one, two) {
                (Surface::Cylinder(c), Surface::Cylinder(d)) if c == d => c.axis,
                (Surface::Turned(t), Surface::Turned(u)) if t == u => t.axis,
                _ => continue,
            };
            // A cone's tip looks no way out of the axis, the other end does.
            let outs = j.ends.map(|v| axis.z().vec().cross(self.vertices[v].at - axis.origin));
            let out = if outs[0].length() > outs[1].length() { outs[0] } else { outs[1] };
            if let Some(n) = Dir3::new(out) {
                let plane = Surface::Plane(Plane::new(axis.origin, n));
                j.ends.iter().for_each(|v| all[*v] = Some(plane));
            }
        }
        all
    }

    /// The two faces that meet in an ellipse or a fitted edge, a flat one first.
    fn oval_faces(&self, arc: usize) -> Option<[usize; 2]> {
        let c = self.coedges.iter().find(|c| c.arc == Some(arc))?;
        let faces = [c.face, self.coedges[c.twin].face];
        let flat = |f: usize| matches!(self.faces[f].surface, Surface::Plane(_));
        Some(if flat(faces[0]) { faces } else { [faces[1], faces[0]] })
    }

    /// Where a vertex goes that two round bodies alone meet in: there their edge turns back round one of the axes, and so it does where
    /// they are moved to.
    fn turns_back(&self, v: usize, faces: &[usize], moved: &[&Surface]) -> Option<Point3> {
        let ([f, g], [one, two]) = (faces, moved) else { return None };
        let limit = self.vertices[v].tol.mm();
        let (Stand::Cross(was), Stand::Cross(now)) =
            (Pipes::of(&self.faces[*f].surface, &self.faces[*g].surface, limit), Pipes::of(one, two, limit))
        else {
            return None;
        };
        let at = self.vertices[v].at;
        if was.corners().iter().all(|c| c.distance(at) > 2.0 * limit) {
            return None;
        }
        now.corners().into_iter().min_by(|a, b| a.distance(at).total_cmp(&b.distance(at)))
    }

    /// Where a vertex on the axis of a turned face goes: along that axis. There the face looks no way of its own.
    fn tip(&self, faces: &[usize], at: Point3, tol: f64, by: &[f64]) -> Option<Point3> {
        faces.iter().find_map(|f| {
            let Surface::Turned(t) = &self.faces[*f].surface else { return None };
            let (q, _) = half(&t.axis, at);
            if q.x > tol {
                return None;
            }
            let up = t.meridian.front(q).y;
            (up.abs() > 1e-6).then(|| at + t.axis.z() * (by[*f] / up))
        })
    }

    /// The layer that lies `inner` deep in the body and `outer` above its faces. At an `open` face it ends, and what it goes
    /// round is seen there. Each face of the layer names the face of the body it runs along.
    pub fn layer(&self, inner: f64, outer: f64, open: &[usize]) -> Result<Joined, Unmoved> {
        if !(inner >= 0.0 && outer >= 0.0 && inner + outer > 0.0) {
            return Err(Unmoved::Distances);
        }
        let all = self.bounds();
        if inner >= all.min.distance(all.max) {
            return Err(Unmoved::Thick);
        }
        let side = |d: f64| {
            let by: Vec<f64> = (0..self.faces.len()).map(|f| if open.contains(&f) { 0.0 } else { d }).collect();
            if d == 0.0 { Ok(self.clone()) } else { self.with_faces_moved(&by) }
        };
        join(&side(outer)?, &side(-inner)?, Join::Cut).map_err(Unmoved::Unlayered)
    }
}
