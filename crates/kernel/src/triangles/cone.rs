//! A cone's face with an outline of its own, unrolled: its sides stay straight, so triangles from edge to edge lie as close to it as
//! the edges' own parts. At the tip it is as wide as elsewhere there, and gets a point for every place round it that an edge has.
//! Close to the tip one part of an edge may go far round, so the sides between triangles are then changed for nearer ones.

use super::net::Net;
use super::{Facets, Fineness, LOW, Rings, left, steady};
use crate::body::{Body, Face};
use crate::draft::Turned;
use crate::oval::Wave;
use crate::turned::{RADIAN, half, spoke};
use ludwig_math::num::cos;
use ludwig_math::sorted::sort_by;
use ludwig_math::tol::RESOLUTION;
use ludwig_math::vec::{Dir3, Point2, Point3};
use std::f64::consts::TAU;

/// A point of an edge: its place, unrolled and in the world.
struct Spot {
    on: Point2,
    at: Point3,
    /// The ellipses it is on, by the numbers of their coedges: the one that ends there and the one that goes on.
    waves: [Option<usize>; 2],
    /// Whether the tip goes on from it to the next.
    tip: bool,
}

pub(super) fn trimmed(body: &Body, f: &Face, t: &Turned, fine: &Fineness) -> Option<Facets> {
    let flat = body.flat(f);
    if flat.iter().any(|l| !l.closed) {
        return None;
    }
    let mut loops: Vec<Vec<Spot>> = vec![];
    for (l, coedges) in flat.iter().zip(&f.loops) {
        let (mut ring, mut k): (Vec<Spot>, usize) = (vec![], 0);
        for c in coedges.clone() {
            let (a, b) = (l.points[k], l.points[(k + 1) % l.points.len()]);
            let (points, wave) = (body.along_edge(c, fine), l.wave(k));
            let (n, own) = (points.len(), wave.map(|_| c));
            let drawn = if let Some(Wave::Drawn(w)) = wave { Some(body.unrolled(c, w, a, fine)) } else { None };
            ring.extend(points.into_iter().enumerate().map(|(i, p)| {
                let part = i as f64 / n as f64;
                let on = match wave.filter(|_| i > 0) {
                    Some(Wave::Drawn(_)) => drawn.as_ref().map_or(a, |d| d[i]),
                    // Equal parts of an ellipse are not equal angles round the axis.
                    Some(w) => {
                        let (x, round) = (half(&t.axis, p).1 * RADIAN, TAU * RADIAN);
                        let near = a.x + (b.x - a.x) * part;
                        let x = x + ((near - x) / round).round() * round;
                        Point2::new(x, w.at(x))
                    }
                    None => a.lerp(b, part),
                };
                let waves = if i > 0 { [own; 2] } else { [None, own] };
                Spot { on, at: p, waves, tip: false }
            }));
            k += 1;
            let to = &body.vertices[body.coedges[body.coedges[c].next].from];
            if half(&t.axis, to.at).0.x <= to.tol.mm() {
                ring.push(Spot { on: b, at: to.at, waves: [None; 2], tip: true });
                k += 1;
            }
        }
        // An edge ends where the next begins; none that is an ellipse ends at the tip.
        for i in 0..ring.len() {
            let before = ring[(i + ring.len() - 1) % ring.len()].waves[1];
            if ring[i].waves[0].is_none() {
                ring[i].waves[0] = before;
            }
        }
        loops.push(ring);
    }
    let across = steady(loops.iter().flatten().map(|p| p.on.x).collect());
    let up = steady(loops.iter().flatten().map(|p| p.on.y).collect());
    for p in loops.iter_mut().flatten() {
        p.on = Point2::new(across(p.on.x), up(p.on.y) * LOW);
    }
    let mut all: Vec<f64> = loops.iter().flatten().map(|p| p.on.x).collect();
    sort_by(&mut all, f64::total_cmp);
    all.dedup();
    for ring in &mut loops {
        let Some(i) = ring.iter().position(|p| p.tip) else { continue };
        let (from, tip, to) = (ring[i].on, ring[i].at, ring[(i + 1) % ring.len()].on);
        let (low, high) = (from.x.min(to.x), from.x.max(to.x));
        let spot = |x: &f64| Spot { on: Point2::new(*x, from.y), at: tip, waves: [None; 2], tip: false };
        let mut between: Vec<Spot> = all.iter().filter(|x| **x > low && **x < high).map(spot).collect();
        if to.x < from.x {
            between.reverse();
        }
        ring.splice(i + 1..i + 1, between);
    }
    let rings: Vec<Vec<Point2>> = loops.iter().map(|l| l.iter().map(|p| p.on).collect()).collect();
    let all: Vec<Spot> = loops.into_iter().flatten().collect();
    let n = t.meridian.front(t.side()?.origin);
    let normal = |p: &Spot| Dir3::new(spoke(&t.axis, p.on.x / RADIAN) * n.x + t.axis.z() * n.y);
    let normals = all.iter().map(normal).collect::<Option<Vec<_>>>()?;
    let mut triangles = near(t, &rings, &all, &normals)?;
    // Between two places of the tip there is nothing.
    triangles.retain(|t| {
        let [a, b, c] = t.map(|i| all[i].at);
        a != b && b != c && c != a
    });
    let mut own = vec![usize::MAX; all.len()];
    let mut drawn = Facets::default();
    for i in triangles.iter_mut().flatten() {
        if own[*i] == usize::MAX {
            own[*i] = drawn.points.len();
            drawn.points.push(all[*i].at);
            drawn.normals.push(normals[*i]);
        }
        *i = own[*i];
    }
    drawn.triangles = triangles;
    Some(drawn)
}

/// The triangles between the spots, their sides as near to the cone as may be.
fn near(t: &Turned, rings: &[Vec<Point2>], all: &[Spot], normals: &[Dir3]) -> Option<Vec<[usize; 3]>> {
    // Three points of one ellipse lie in its plane, not on the cone. And a side to the tip goes straight up from its other end, wherever
    // round the tip it is drawn: a triangle that it takes out of the face folds back. One with all its corners on such a side is flat and
    // looks nowhere, which is less bad: changing for it may be the way to a good one.
    let bad = |[a, b, c]: [usize; 3]| {
        let on = |w: &Option<usize>| w.is_some() && all[b].waves.contains(w) && all[c].waves.contains(w);
        let sides = [all[b].at - all[a].at, all[c].at - all[b].at, all[a].at - all[c].at].map(|s| s.length());
        let looks = (all[b].at - all[a].at).cross(all[c].at - all[a].at);
        let flat = looks.length() <= RESOLUTION * sides.iter().copied().fold(0.0, f64::max);
        let folds = || [a, b, c].iter().any(|i| looks.dot(normals[*i].vec()) < 0.0);
        if all[a].waves.iter().any(on) || !flat && folds() { 2 } else { usize::from(flat && !sides.contains(&0.0)) }
    };
    let mut net = Net::new(Rings::joined(rings)?.narrow(|t| bad(t) > 0)?);
    let wide: Vec<(f64, f64)> = all.iter().map(|p| (half(&t.axis, p.at).0.x.max(0.0), p.on.x / RADIAN)).collect();
    // How far a straight line between two places round the axis lies from the cone, at most.
    let off = |a: usize, b: usize| {
        let ((r, at), (s, to)) = (wide[a], wide[b]);
        let roots = r.sqrt() + s.sqrt();
        if roots > 0.0 { r * s / (roots * roots) * (1.0 - cos(to - at)) } else { 0.0 }
    };
    // The narrowest corner first is not always the nearest to the cone: close to its tip a side may go far round, at its foot not.
    let turns = |[a, b, c]: [usize; 3]| left(all[a].on, all[b].on, all[c].on);
    net.change(net.sides(), |[a, b, c, d]| {
        let count = |x: [usize; 3], y: [usize; 3]| bad(x) + bad(y);
        let (now, then) = (count([a, b, c], [a, d, b]), count([a, d, c], [d, b, c]));
        turns([a, d, c]) && turns([d, b, c]) && (then < now || then == now && off(c, d) < off(a, b))
    });
    Some(net.triangles)
}
