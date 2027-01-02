//! Each face by itself: its edges on its surface, its loops the right way round and its holes in its outline.

use crate::ball::plain;
use crate::body::{Body, Course, Face};
use crate::draft::{Cylinder, Surface};
use crate::fault::{Fault, Part};
use crate::fitted;
use crate::oval;
use crate::rising::helix_strays;
use crate::surface::{across, corners, holds};
use crate::turned::RADIAN;
use ludwig_math::curve::Arc3;

/// The vertices and the edges between them lie on the surface, and no loop goes right round a cylinder.
pub(super) fn surfaces(body: &Body) -> Vec<Fault> {
    let mut faults = vec![];
    for (face, f) in body.faces.iter().enumerate() {
        for i in f.loops.iter().cloned().flatten() {
            let c = &body.coedges[i];
            let (v, w) = (&body.vertices[c.from], &body.vertices[body.coedges[c.next].from]);
            let by = f.surface.off(v.at);
            // A surface that is not a number holds no vertex.
            if by.is_nan() || by > v.tol.mm() {
                faults.push(Fault::Off { part: Part::Vertex(c.from), face, by });
                continue;
            }
            let part = c.arc.map_or(
                Part::Edge([c.from.min(body.coedges[c.next].from), c.from.max(body.coedges[c.next].from)]),
                Part::Arc,
            );
            let by = strays(&f.surface, &body.course(i));
            if by.is_nan() || by > v.tol.mm().max(w.tol.mm()) {
                faults.push(Fault::Off { part, face, by });
            }
        }
        if let Surface::Cylinder(c) = &f.surface {
            for (ring, l) in body.flat(f).iter().enumerate() {
                let wide = across(l).map_or(0.0, |(a, b)| b - a);
                if !l.closed || wide >= c.round() {
                    faults.push(Fault::Round { face, ring });
                }
            }
        }
        if let Surface::Turned(_) | Surface::Rising(_) = &f.surface {
            let flat = body.flat(f);
            let (low, high) = corners(&flat[0]);
            // One that rises goes no farther round than its surface, half a turn to either side.
            let far = low.x.min(-high.x) < -std::f64::consts::PI * RADIAN;
            let round =
                high.x - low.x >= std::f64::consts::TAU * RADIAN || matches!(f.surface, Surface::Rising(_)) && far;
            let told = match &f.surface {
                Surface::Turned(t) if t.ball().is_some() => flat.iter().all(|l| l.closed) && body.told(f, t),
                // Every edge that keeps to a cone runs one way round it, or straight up its side.
                Surface::Turned(t) if t.side().is_some() => flat.iter().all(|l| l.closed),
                _ => plain(&flat) && flat[0].closed,
            };
            if !told || round {
                faults.push(Fault::Patch { face });
            }
        }
    }
    faults
}

/// The farthest an edge gets from a surface that its ends lie on.
fn strays(surface: &Surface, edge: &Course) -> f64 {
    match (surface, edge) {
        (Surface::Plane(_), Course::Straight(_)) => 0.0,
        (Surface::Plane(p), Course::Round(a)) => {
            let (low, high) = a.reach(p.normal().vec());
            let center = p.signed_distance(a.circle.frame.origin);
            (center + low).abs().max((center + high).abs())
        }
        (Surface::Cylinder(_), Course::Straight([a, b])) => surface.off(a.lerp(*b, 0.5)),
        (Surface::Cylinder(c), Course::Round(a)) => level(c, a),
        (_, Course::Oval(a)) => oval::strays(a, surface),
        (_, Course::Fitted(f)) => fitted::strays(f, surface),
        (_, Course::Helix(h)) => helix_strays(h, surface),
        (Surface::Rising(r), _) => r.strays(edge),
        (Surface::Turned(t), _) => t.strays(edge),
    }
}

/// How far an arc is from lying level on a cylinder: out of its axis, of another radius, or slanting.
fn level(c: &Cylinder, a: &Arc3) -> f64 {
    let (low, high) = a.reach(c.axis.z().vec());
    (c.out(a.circle.frame.origin) + (a.circle.radius - c.radius).abs()).max(high - low)
}

/// Needs loops that neither cross nor touch.
pub(super) fn loops(body: &Body) -> Vec<Fault> {
    let mut faults = vec![];
    for (face, f) in body.faces.iter().enumerate() {
        let flat = body.flat(f);
        for (ring, l) in flat.iter().enumerate() {
            let area = l.area().unwrap_or(0.0);
            if if ring == 0 { area <= 0.0 } else { area >= 0.0 } {
                faults.push(Fault::Turned { face, ring });
            }
            // One point speaks for the whole hole, since no loop meets another.
            let astray = |k: usize| k != ring && holds(&flat[k..=k], l.points[0]) != (k == 0);
            if ring > 0 && (0..flat.len()).any(astray) {
                faults.push(Fault::Astray { face, ring });
            }
        }
    }
    faults
}

/// A face's vertices in ascending order.
pub(super) fn members(body: &Body, f: &Face) -> Vec<usize> {
    let mut m: Vec<usize> = f.loops.iter().flat_map(|l| body.ring(l)).collect();
    ludwig_math::sorted::sort_by(&mut m, |a, b| a.cmp(b));
    m
}
