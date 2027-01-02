//! The lines two faces have in common: straight ones, part of a circle or an ellipse, or a curve that is fitted.

use super::contact::Node;
use super::{OPERANDS, Refusal};
use crate::ball::{Rim, Shared};
use crate::cone::Slope;
use crate::crossing::Crossing;
use crate::draft::{Bend, Meridian, Surface, Turned};
use crate::fault::Part;
use crate::oval::Turn;
use crate::parts::Parts;
use crate::pipes::{Pipes, Stand};
use crate::surface::{Chart, SLANT, parallel};
use crate::turned::half;
use ludwig_math::curve::Plane;
use ludwig_math::sorted::sort_by;
use ludwig_math::tol::Tol;
use ludwig_math::vec::{Dir3, Point2, Point3, Vec3};

/// The nodes along what two faces have in common, each with the number of its line, in order; and of each line the circle or
/// ellipse it is part of, if it is not straight.
pub(super) struct Common {
    pub order: Vec<(usize, usize)>,
    pub turns: Vec<Option<Turn>>,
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
        (Surface::Turned(t), Surface::Turned(u)) if t.beside(&u.axis, limit) && t.rings(&u, wide(limit)).is_none() => {
            let p = sides[0].body.middle(f);
            Some(t.front(p).dot(u.front(p)) > 0.0)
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
    let slanting = || {
        let part = |s: usize| (OPERANDS[s], Part::Face(faces[s]));
        Err(Refusal::Slanting { parts: [part(0), part(1)] })
    };
    match (one, two) {
        (Surface::Rising(_), _) | (_, Surface::Rising(_)) => unreachable!("its body is refused"),
        (Surface::Turned(t), other) | (other, Surface::Turned(t)) => {
            if let Shared::Rim(rim) = Rim::of(&one, &two, limit) {
                return Ok(round(&rim, both, at));
            }
            if let Stand::Cross(pipes) = Pipes::of(&one, &two, limit) {
                return crossing(&pipes, &both, nodes, limit).map_or_else(slanting, Ok);
            }
            let s = usize::from(!matches!(one, Surface::Turned(_)));
            let chart = sides[s].chart(faces[s]);
            let along = |t: &Turned, rings: Vec<Point2>| Ok(circles(t, both.clone(), at, &chart, &rings));
            match other {
                Surface::Plane(p) if parallel(p.normal(), t.axis.z()) => {
                    let z = -p.signed_distance(t.axis.origin) / p.normal().dot(t.axis.z());
                    along(&t, t.levels(z, wide(limit)))
                }
                Surface::Plane(p) => match t.sloped(&p) {
                    Slope::Ellipse(turn) => {
                        let mut order: Vec<(usize, usize)> = both.into_iter().map(|n| (0, n)).collect();
                        sort_by(&mut order, |a, b| chart.flat(at(a.1)).x.total_cmp(&chart.flat(at(b.1)).x));
                        let axis = if turn.axis.dot(t.axis.z()) > 0.0 { turn.axis } else { -turn.axis };
                        Ok(Common { order, turns: vec![Some(Turn { axis, ..turn })] })
                    }
                    Slope::Open(cut) => {
                        let mut order: Vec<(usize, usize)> = both.into_iter().map(|n| (0, n)).collect();
                        sort_by(&mut order, |a, b| cut.far(at(a.1)).total_cmp(&cut.far(at(b.1))));
                        let Some(curve) = cut.through(order.iter().map(|n| at(n.1))) else { return slanting() };
                        Ok(Common { order, turns: vec![Some(Turn::fitted(curve))] })
                    }
                    Slope::Nothing => Ok(Common { order: vec![], turns: vec![] }),
                    Slope::Untold => meridians(&t, both, at, &chart, p, limit).map_or_else(slanting, Ok),
                },
                _ => match other.round().and_then(|o| t.rings(&o, wide(limit))) {
                    Some(rings) => along(&t, rings),
                    None => slanting(),
                },
            }
        }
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
                return Ok(Common { order, turns: vec![Some(Turn { center, axis, bend: Bend::Circle })] });
            }
            if slope.abs() <= SLANT {
                let off = p.signed_distance(c.axis.origin).abs();
                let across = p.normal().vec().cross(z.vec());
                return Ok(lines(both, at, c.axis.origin, z.vec(), (c.radius - off > limit).then_some(across)));
            }
            let Some(turn) = Turn::cut(&c, &p) else { return slanting() };
            let s = usize::from(matches!(two, Surface::Cylinder(_)));
            let chart = sides[s].chart(faces[s]);
            let mut order: Vec<(usize, usize)> = both.into_iter().map(|n| (0, n)).collect();
            sort_by(&mut order, |a, b| chart.flat(at(a.1)).x.total_cmp(&chart.flat(at(b.1)).x));
            let axis = if (slope > 0.0) == c.hollow { -turn.axis } else { turn.axis };
            Ok(Common { order, turns: vec![Some(Turn { axis, ..turn })] })
        }
        (Surface::Cylinder(c), Surface::Cylinder(d)) => {
            if let Some(crossing) = Crossing::of(&one, &two, limit) {
                return Ok(ellipses(&crossing, both, nodes, &sides[0].chart(faces[0]), limit));
            }
            if let Stand::Cross(pipes) = Pipes::of(&one, &two, limit) {
                return crossing(&pipes, &both, nodes, limit).map_or_else(slanting, Ok);
            }
            // Others that slant never come here.
            let to = c.axis.to_uv(d.axis.origin).to_vec();
            let (far, big, small) = (to.length(), c.radius.max(d.radius), c.radius.min(d.radius));
            let touch = (far - big - small).abs() <= limit || (far - big + small).abs() <= limit;
            let across = c.axis.y() * to.x - c.axis.x() * to.y;
            Ok(lines(both, at, c.axis.origin, c.axis.z().vec(), (!touch).then_some(across)))
        }
    }
}

/// Nodes on one straight line, or on two either side of `across`.
fn lines(both: Vec<usize>, at: impl Fn(usize) -> Point3, o: Point3, along: Vec3, across: Option<Vec3>) -> Common {
    let side = |n: usize| usize::from(across.is_some_and(|t| (at(n) - o).dot(t) > 0.0));
    let mut order: Vec<(usize, usize)> = both.into_iter().map(|n| (side(n), n)).collect();
    let far = |n: usize| (at(n) - o).dot(along);
    sort_by(&mut order, |a, b| a.0.cmp(&b.0).then(far(a.1).total_cmp(&far(b.1))));
    Common { order, turns: vec![None, None] }
}

/// Nodes on the arcs in which two round bodies meet; `None` where one cannot be told.
fn crossing(pipes: &Pipes, both: &[usize], nodes: &[Node], limit: f64) -> Option<Common> {
    let turns = pipes.turns()?;
    let order = (0..turns.len()).flat_map(|arc| {
        let near = both.iter().map(|n| (*n, nodes[*n].at, 2.0 * nodes[*n].tol + limit));
        pipes.along(arc, near).into_iter().map(move |n| (arc, n))
    });
    Some(Common { order: order.collect(), turns: turns.into_iter().map(Some).collect() })
}

/// Nodes on the two ellipses of equal cylinders, those where the two cross on both.
fn ellipses(crossing: &Crossing, both: Vec<usize>, nodes: &[Node], chart: &Chart, limit: f64) -> Common {
    let on = |line: usize, n: usize| {
        let at = nodes[n].at;
        crossing.touches.iter().any(|t| t.distance(at) <= limit)
            || crossing.along(line, at) <= crossing.along(1 - line, at)
    };
    let both = &both;
    let mut order: Vec<(usize, usize)> =
        [0, 1].into_iter().flat_map(|l| both.iter().filter(move |n| on(l, **n)).map(move |n| (l, *n))).collect();
    let round = |n: usize| chart.flat(nodes[n].at).x;
    sort_by(&mut order, |a, b| a.0.cmp(&b.0).then(round(a.1).total_cmp(&round(b.1))));
    Common { order, turns: crossing.turns.iter().cloned().map(Some).collect() }
}

/// Nodes on one circle that may close within both faces: the first comes again at the end.
fn round(rim: &Rim, both: Vec<usize>, at: impl Fn(usize) -> Point3) -> Common {
    let mut order: Vec<(usize, usize)> = both.into_iter().map(|n| (0, n)).collect();
    sort_by(&mut order, |a, b| rim.angle(at(a.1)).total_cmp(&rim.angle(at(b.1))));
    order.extend(order.first().copied());
    Common { order, turns: vec![Some(rim.turn.clone())] }
}

fn wide(limit: f64) -> Tol {
    Tol::new(limit.min(1.0)).unwrap_or(Tol::RESOLUTION)
}

/// Nodes on circles round the axis, each on the one it is nearest to.
fn circles(t: &Turned, both: Vec<usize>, at: impl Fn(usize) -> Point3, chart: &Chart, rings: &[Point2]) -> Common {
    let near = |n: usize| {
        let far = |i: &usize| half(&t.axis, at(n)).0.distance(rings[*i]);
        (0..rings.len()).min_by(|i, j| far(i).total_cmp(&far(j)))
    };
    let mut order: Vec<(usize, usize)> = both.into_iter().filter_map(|n| Some((near(n)?, n))).collect();
    let angle = |n: usize| chart.flat(at(n)).x;
    sort_by(&mut order, |a, b| a.0.cmp(&b.0).then(angle(a.1).total_cmp(&angle(b.1))));
    let turn =
        |q: &Point2| Some(Turn { center: t.axis.origin + t.axis.z() * q.y, axis: t.axis.z(), bend: Bend::Circle });
    Common { order, turns: rings.iter().map(turn).collect() }
}

/// Nodes on the two meridians in a plane through the axis, a tip on both.
fn meridians(
    t: &Turned,
    both: Vec<usize>,
    at: impl Fn(usize) -> Point3,
    chart: &Chart,
    plane: Plane,
    limit: f64,
) -> Option<Common> {
    let (o, z) = (t.axis.origin, t.axis.z());
    let out = Dir3::new(z.vec().cross(plane.normal().vec()))?;
    let far = |n: usize| (at(n) - o).dot(out.vec());
    let on = |line: usize, n: &usize| if line == 0 { far(*n) >= -limit } else { far(*n) <= limit };
    let both = &both;
    let mut order: Vec<(usize, usize)> =
        [0, 1].into_iter().flat_map(|l| both.iter().filter(move |n| on(l, n)).map(move |n| (l, *n))).collect();
    let up = |n: usize| chart.flat(at(n)).y;
    sort_by(&mut order, |a, b| a.0.cmp(&b.0).then(up(a.1).total_cmp(&up(b.1))));
    let turn = |out: Dir3| match &t.meridian {
        Meridian::Line(_) => None,
        Meridian::Arc { circle: c, ccw } => {
            let axis = Dir3::new(out.vec().cross(z.vec()))?;
            Some(Turn {
                center: o + out * c.center.x + z * c.center.y,
                axis: if *ccw { axis } else { -axis },
                bend: Bend::Circle,
            })
        }
    };
    Some(Common { order, turns: vec![turn(out), turn(-out)] })
}
