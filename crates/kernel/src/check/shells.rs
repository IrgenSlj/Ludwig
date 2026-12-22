//! Which faces hang together, and on which side of each closed shell the solid lies.

use crate::body::Body;
use crate::fault::Fault;
use crate::measure::volume;
use ludwig_math::num::atan2;
use ludwig_math::vec::{Point2, Point3};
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
    let wrong = |&(s, &face): &(usize, &usize)| {
        let p = body.vertices[body.coedges[body.faces[face].loops[0].start].from].at;
        let depth = (0..first.len()).filter(|t| *t != s && encloses(body, *t, p)).count();
        (volume(body, Some(s)) > 0.0) != (depth % 2 == 0)
    };
    first.iter().enumerate().filter(wrong).map(|(_, &face)| Fault::InsideOut { face }).collect()
}

/// Whether a shell goes round a point that is not on it: seen from there it covers the whole sphere of directions, or
/// adds up to none of it. No ray is cast, so none can graze an edge.
fn encloses(body: &Body, shell: usize, p: Point3) -> bool {
    let mut angle = 0.0;
    for f in body.faces.iter().filter(|f| f.shell == shell) {
        let off = f.plane.signed_distance(p);
        for l in &f.loops {
            let at: Vec<Point3> = body.ring(l).map(|v| body.vertices[v].at).collect();
            let flat: Vec<Point2> = at.iter().map(|p| f.plane.to_uv(*p)).collect();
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
