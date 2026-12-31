//! Which faces hang together, and on which side of each closed shell the solid lies.

use crate::body::{Body, Face};
use crate::draft::Surface;
use crate::fault::{Fault, Part};
use crate::measure::volume;
use crate::surface::covers;
use ludwig_math::curve::{Circle2, Line2};
use ludwig_math::intersect::{Hits2, line_circle_2d};
use ludwig_math::interval::Box3;
use ludwig_math::num::{atan2, cos, sin};
use ludwig_math::tol::{RESOLUTION, Tol};
use ludwig_math::vec::{Point2, Point3, Vec3};
use std::f64::consts::PI;

/// Marks each face with its shell, then checks that solid and void take turns from the outside in: a shell inside an
/// even number of others encloses solid, one inside an odd number a cavity. Needs shells that do not meet.
pub(super) fn sides(body: &mut Body) -> Vec<Fault> {
    let mut first = vec![];
    let mut shell_of = vec![usize::MAX; body.faces.len()];
    for face in 0..body.faces.len() {
        if shell_of[face] != usize::MAX {
            continue;
        }
        let mut open = vec![face];
        shell_of[face] = first.len();
        while let Some(f) = open.pop() {
            for c in body.faces[f].loops.iter().cloned().flatten() {
                let g = body.coedges[body.coedges[c].twin].face;
                if shell_of[g] == usize::MAX {
                    shell_of[g] = first.len();
                    open.push(g);
                }
            }
        }
        first.push(face);
    }
    for (f, s) in body.faces.iter_mut().zip(shell_of) {
        f.shell = s;
    }
    body.shells = first.len();
    let boxes = if first.len() > 1 { boxes(body) } else { vec![] };
    let mut faults = vec![];
    for (s, &face) in first.iter().enumerate() {
        let vertex = body.coedges[body.faces[face].loops[0].start].from;
        let p = body.vertices[vertex].at;
        let unjudged = |t: usize| Fault::Unjudged { a: Part::Vertex(vertex), b: Part::Face(first[t]) };
        let round = |t: usize| goes_round(body, t, p).ok_or(unjudged(t));
        // A row of posts is a thousand shells: only those whose box holds the point are asked.
        let holds = |t: &usize| *t != s && boxes[*t].is_some_and(|b| b.contains(p, Tol::RESOLUTION));
        match (0..first.len()).filter(holds).map(round).collect::<Result<Vec<_>, _>>() {
            Err(fault) => faults.push(fault),
            Ok(outer) => {
                let depth = outer.iter().filter(|o| **o).count();
                if (volume(body, s) > 0.0) != (depth % 2 == 0) {
                    faults.push(Fault::InsideOut { face });
                }
            }
        }
    }
    faults
}

/// The box of each shell.
fn boxes(body: &Body) -> Vec<Option<Box3>> {
    let mut all: Vec<Option<Box3>> = vec![None; body.shells];
    for f in &body.faces {
        let own = body.face_box(f, &body.flat(f));
        all[f.shell] = Some(all[f.shell].map_or(own, |b| b.union(own)));
    }
    all
}

/// Whether a shell goes round a point that is not on it; `None` when that cannot be told.
pub(crate) fn goes_round(body: &Body, shell: usize, p: Point3) -> Option<bool> {
    let own = body.faces.iter().filter(|f| f.shell == shell);
    if own.flat_map(|f| f.loops.iter().cloned().flatten()).all(|c| body.coedges[c].arc.is_none()) {
        return Some(encloses(body, shell, p));
    }
    pierces(body, shell, p)
}

/// Whether a point lies in the solid; `None` when that cannot be told, as on a face.
pub(crate) fn inside(body: &Body, p: Point3) -> Option<bool> {
    let limit = body.vertices.iter().fold(RESOLUTION, |most, v| most.max(v.tol.mm()));
    let on = |f: &Face| {
        let near = |c: usize| body.course(c).distance(p) <= limit;
        // At a tip a point has no angle, so its edges tell.
        f.surface.off(p) <= limit
            && (covers(&f.surface, &body.flat(f), p) || f.loops.iter().cloned().flatten().any(near))
    };
    if body.faces.iter().any(on) {
        return None;
    }
    (0..body.shells).try_fold(false, |solid, s| Some(solid != goes_round(body, s, p)?))
}

/// Whether a ray from a point goes through a shell an odd number of times. The solid angle of a round face has no closed
/// form. A ray that grazes a face or comes near an edge tells nothing, so another is cast; `None` if none is clear.
fn pierces(body: &Body, shell: usize, p: Point3) -> Option<bool> {
    // No ray need go farther: a face lies within the reach of its corners, or of a ring's own size beyond them.
    let far = 4.0 * body.vertices.iter().fold(1.0, |far: f64, v| far.max(v.at.distance(p)));
    let clear = |n: u32| {
        // Directions spread evenly and in no pattern a building has.
        let (h, turn) = (1.0 - (2.0 * f64::from(n) + 1.0) / 40.0, 2.399_963_229_728_653 * f64::from(n) + 0.3);
        let flat = (1.0 - h * h).sqrt();
        let along = Vec3::new(flat * cos(turn), flat * sin(turn), h);
        let mut times = 0;
        for f in body.faces.iter().filter(|f| f.shell == shell) {
            for q in struck(&f.surface, p, along, far)? {
                // Wider than an edge may be off its place, and than rounding moves the place a ray strikes.
                let near = |c: usize| {
                    let ends = [c, body.coedges[c].next].map(|c| body.vertices[body.coedges[c].from].tol.mm());
                    body.course(c).distance(q) <= 10.0 * ends[0].max(ends[1])
                };
                if f.loops.iter().cloned().flatten().any(near) {
                    return None;
                }
                times += usize::from(covers(&f.surface, &body.flat(f), q));
            }
        }
        Some(times % 2 == 1)
    };
    (0..20).find_map(clear)
}

/// Where a ray strikes a surface; `None` when it grazes it.
fn struck(surface: &Surface, p: Point3, along: Vec3, far: f64) -> Option<Vec<Point3>> {
    let ways = match surface {
        Surface::Plane(plane) => {
            let steep = along.dot(plane.normal().vec());
            if steep.abs() < 1e-3 {
                return None;
            }
            vec![-plane.signed_distance(p) / steep]
        }
        Surface::Cylinder(c) => {
            let (q, tip) = (c.axis.to_uv(p), c.axis.to_uv(p + along));
            let line = Line2::through(q, tip)?;
            let (speed, circle) = (q.distance(tip), Circle2 { center: Point2::ORIGIN, radius: c.radius });
            let grazes = (line.signed_distance(circle.center).abs() - c.radius).abs() < 1e-3 * c.radius;
            match line_circle_2d(&line, &circle, Tol::RESOLUTION) {
                Hits2::None if !grazes => vec![],
                Hits2::Two(a, b) if !grazes => vec![line.param(a) / speed, line.param(b) / speed],
                _ => return None,
            }
        }
        Surface::Turned(t) => t.struck(p, along, far)?,
        Surface::Rising(r) => r.struck(p, along, far)?,
    };
    Some(ways.into_iter().filter(|t| *t > 0.0).map(|t| p + along * t).collect())
}

/// Whether a shell goes round a point that is not on it: seen from there it covers the whole sphere of directions, or
/// adds up to none of it. No ray is cast, so none can graze an edge.
fn encloses(body: &Body, shell: usize, p: Point3) -> bool {
    let mut angle = 0.0;
    for f in body.faces.iter().filter(|f| f.shell == shell) {
        let Some(plane) = f.surface.plane() else { continue };
        let off = plane.signed_distance(p);
        // Seen edge-on a face covers nothing. Its triangles would, by rounding, where the point is in line with a side.
        if off.abs() <= RESOLUTION {
            continue;
        }
        for l in &f.loops {
            let at: Vec<Point3> = body.ring(l).map(|v| body.vertices[v].at).collect();
            let flat: Vec<Point2> = at.iter().map(|p| plane.to_uv(*p)).collect();
            for i in 1..at.len() - 1 {
                // The triangles of a fan reach outside a bent outline and cancel there. Seen edge-on their own corners
                // would give each a sign by rounding, so all take it from the one plane.
                let twice = (flat[i] - flat[0]).cross(flat[i + 1] - flat[0]);
                angle += solid_angle(p, [at[0], at[i], at[i + 1]], -off * twice);
            }
        }
    }
    angle.abs() > 2.0 * PI
}

/// The signed solid angle of a triangle seen from a point (Van Oosterom and Strackee 1983), given six times the volume
/// between them: positive when the point is behind it.
fn solid_angle(p: Point3, t: [Point3; 3], volume: f64) -> f64 {
    let [a, b, c] = t.map(|q| q - p);
    let (la, lb, lc) = (a.length(), b.length(), c.length());
    let under = la * lb * lc + a.dot(b) * lc + b.dot(c) * la + c.dot(a) * lb;
    2.0 * atan2(volume, under)
}
