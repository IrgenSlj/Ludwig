//! The lines two faces have in common: straight ones, or part of a circle.

use super::contact::Node;
use super::split::Turn;
use super::{OPERANDS, Refusal};
use crate::draft::Surface;
use crate::fault::Part;
use crate::parts::Parts;
use crate::surface::{SLANT, parallel};
use ludwig_math::curve::Plane;
use ludwig_math::sorted::sort_by;
use ludwig_math::vec::{Point3, Vec3};

/// The nodes along what two faces have in common, each with the number of its line, in order; and the circle it is part
/// of, if it is not straight.
pub(super) struct Common {
    pub order: Vec<(usize, usize)>,
    pub turn: Option<Turn>,
}

/// Whether two faces lie on one surface, and then whether they look the same way.
pub(super) fn coincide(sides: &[Parts; 2], f: usize, g: usize) -> Option<bool> {
    let faces = [&sides[0].body.faces[f], &sides[1].body.faces[g]];
    let limit = sides[0].loose[f] + sides[1].loose[g];
    match (faces[0].surface, faces[1].surface) {
        (Surface::Plane(p), Surface::Plane(q)) => {
            // One face is enough: a small one may lie on a wide one that reaches off its plane.
            let within = |s: usize, plane: Plane| {
                let body = sides[s].body;
                // The middle of each edge too: a face of an arc and its chord has two corners alone.
                faces[s].loops.iter().cloned().flatten().all(|c| {
                    let near = |p| plane.signed_distance(p).abs() <= limit;
                    near(body.vertices[body.coedges[c].from].at) && near(body.course(c).middle())
                })
            };
            (within(0, q) || within(1, p)).then(|| p.normal().dot(q.normal()) > 0.0)
        }
        (Surface::Cylinder(c), Surface::Cylinder(d)) => {
            let one = parallel(c.axis.z(), d.axis.z())
                && c.out(d.axis.origin) <= limit
                && (c.radius - d.radius).abs() <= limit;
            one.then_some(c.hollow == d.hollow)
        }
        _ => None,
    }
}

/// What two faces on different surfaces have in common, by the nodes on both.
pub(super) fn common(
    sides: &[Parts; 2],
    nodes: &[Node],
    faces: [usize; 2],
    both: Vec<usize>,
) -> Result<Common, Refusal> {
    let [one, two] = [0, 1].map(|s: usize| sides[s].body.faces[faces[s]].surface);
    let limit = sides[0].loose[faces[0]] + sides[1].loose[faces[1]];
    let at = |n: usize| nodes[n].at;
    match (one, two) {
        (Surface::Plane(p), Surface::Plane(q)) => {
            let along = p.normal().vec().cross(q.normal().vec());
            Ok(lines(both, at, p.origin(), along, None))
        }
        (Surface::Plane(p), Surface::Cylinder(c)) | (Surface::Cylinder(c), Surface::Plane(p)) => {
            let (z, slope) = (c.axis.z(), p.normal().dot(c.axis.z()));
            if parallel(p.normal(), z) {
                let s = usize::from(matches!(two, Surface::Cylinder(_)));
                let chart = sides[s].chart(faces[s]);
                let mut order: Vec<(usize, usize)> = both.into_iter().map(|n| (0, n)).collect();
                sort_by(&mut order, |a, b| chart.flat(at(a.1)).x.total_cmp(&chart.flat(at(b.1)).x));
                let center = c.axis.origin + z * (-p.signed_distance(c.axis.origin) / slope);
                let axis = if c.hollow { -z } else { z };
                return Ok(Common { order, turn: Some(Turn { center, axis }) });
            }
            if slope.abs() <= SLANT {
                let off = p.signed_distance(c.axis.origin).abs();
                let across = p.normal().vec().cross(z.vec());
                return Ok(lines(both, at, c.axis.origin, z.vec(), (c.radius - off > limit).then_some(across)));
            }
            // Part of an ellipse, which no edge can follow yet.
            let part = |s: usize| (OPERANDS[s], Part::Face(faces[s]));
            Err(Refusal::Slanting { parts: [part(0), part(1)] })
        }
        // Slanting ones never come here.
        (Surface::Cylinder(c), Surface::Cylinder(d)) => {
            let to = c.axis.to_uv(d.axis.origin).to_vec();
            let (far, big, small) = (to.length(), c.radius.max(d.radius), c.radius.min(d.radius));
            let touch = (far - big - small).abs() <= limit || (far - big + small).abs() <= limit;
            let across = c.axis.y() * to.x - c.axis.x() * to.y;
            Ok(lines(both, at, c.axis.origin, c.axis.z().vec(), (!touch).then_some(across)))
        }
        // Turned ones never come here either.
        (Surface::Turned(_), _) | (_, Surface::Turned(_)) => {
            Err(Refusal::Slanting { parts: [0, 1].map(|s: usize| (OPERANDS[s], Part::Face(faces[s]))) })
        }
    }
}

/// Nodes on one straight line, or on two either side of `across`.
fn lines(both: Vec<usize>, at: impl Fn(usize) -> Point3, o: Point3, along: Vec3, across: Option<Vec3>) -> Common {
    let side = |n: usize| usize::from(across.is_some_and(|t| (at(n) - o).dot(t) > 0.0));
    let mut order: Vec<(usize, usize)> = both.into_iter().map(|n| (side(n), n)).collect();
    let far = |n: usize| (at(n) - o).dot(along);
    sort_by(&mut order, |a, b| a.0.cmp(&b.0).then(far(a.1).total_cmp(&far(b.1))));
    Common { order, turn: None }
}
