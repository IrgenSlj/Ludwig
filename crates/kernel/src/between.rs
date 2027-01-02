//! A plane between two parts, so that they meet at their borders or not at all.
//!
//! Where a round goes along an edge and on round the next, no two of its faces have an axis in common, but each lies on its own
//! side of the plane they join in. A face touches such a plane inside its outline only where it looks straight at it. When one of
//! the two does not, whatever they have in common lies on an edge of that one, and the edges are asked for themselves.

use crate::body::Course;
use crate::draft::{Meridian, Rising, Surface, Turned};
use crate::parts::Parts;
use crate::surface::{Chart, SLANT, corners};
use ludwig_math::num::{atan2, cos, sin};
use ludwig_math::vec::{Dir3, Point2, Point3, Vec2, Vec3};
use std::f64::consts::PI;

/// What a round face lies on, whether it rises or not.
fn round(surface: &Surface) -> Option<Rising> {
    surface.patch().or(surface.round().map(Rising::from))
}

/// The ways a plane beside a face may look: along its axis, and along, across and out of it at its corners and its middle.
fn ways(parts: &Parts, f: usize) -> Vec<Vec3> {
    let surface = &parts.body.faces[f].surface;
    let Some(r) = round(surface) else { return surface.plane().map(|p| p.normal().vec()).into_iter().collect() };
    let t = r.of;
    let (low, high) = corners(&parts.flat[f][0]);
    let chart = Chart::new(surface, &parts.flat[f][0]);
    let mut all = vec![t.axis.z().vec()];
    for q in [low.midpoint(high), low, high, Point2::new(low.x, high.y), Point2::new(high.x, low.y)] {
        let p = chart.solid(q);
        let (out, round) = (r.front(p), r.sides(r.unwound(p).1)[2]);
        for n in [round, out, out.cross(round)] {
            // The same way twice, or its opposite, would tell nothing new.
            if all.iter().all(|m: &Vec3| m.cross(n).length() > SLANT) {
                all.push(n);
            }
        }
    }
    all
}

/// Whether a face that reaches as far as `level` along `n` touches the plane there inside its outline.
fn bulges(parts: &Parts, f: usize, n: Vec3, level: f64, limit: f64) -> bool {
    let surface = &parts.body.faces[f].surface;
    let Some(r) = round(surface) else {
        return surface.plane().is_none_or(|p| n.cross(p.normal().vec()).length() <= SLANT);
    };
    let t = r.of;
    let (low, high) = corners(&parts.flat[f][0]);
    let (chart, middle) = (Chart::new(surface, &parts.flat[f][0]), low.midpoint(high));
    let touches = |at: Point2| {
        let inside = at.x > low.x && at.x < high.x && at.y > low.y && at.y < high.y;
        let edge = [at.x - low.x, high.x - at.x, at.y - low.y, high.y - at.y].into_iter().fold(f64::INFINITY, f64::min);
        inside && edge > limit && chart.solid(at).to_vec().dot(n) >= level - limit
    };
    // One that rises looks level only where its meridian does, as one that does not; for any other way its own farthest places tell,
    // and for one that leans always.
    if r.climb != 0.0 && (r.tilt.y() != 0.0 || n.dot(t.axis.z().vec()).abs() > SLANT) {
        let straight = matches!(t.meridian, Meridian::Line(_));
        let flat = |p: Point3| if straight { Point2::new(chart.flat(p).x, middle.y) } else { chart.flat(p) };
        return r.level(n).into_iter().chain(r.tops(n)).any(|p| touches(flat(p)));
    }
    let upright = n.cross(t.axis.z().vec()).length() <= SLANT;
    spots(&t, n).into_iter().any(|(angle, q)| {
        let mut at = chart.flat(r.wound(q, angle));
        // Looking along the axis it does so all the way round, and a straight meridian does all along.
        if upright {
            at.x = middle.x;
        }
        if matches!(t.meridian, Meridian::Line(_)) {
            at.y = middle.y;
        }
        touches(at) && r.front(chart.solid(at)).cross(n).length() <= 1e-6
    })
}

/// Where a surface may look along `n`, either way: an angle round the axis and a point of the meridian.
fn spots(t: &Turned, n: Vec3) -> Vec<(f64, Point2)> {
    let [x, y, z] = [t.axis.x(), t.axis.y(), t.axis.z()].map(|a| a.vec().dot(n));
    let (angle, out) = (atan2(y, x), (x * x + y * y).sqrt());
    let turns = [(angle, out), (angle + PI, -out)];
    match &t.meridian {
        Meridian::Line(l) => turns.map(|(a, _)| (a, l.origin)).to_vec(),
        Meridian::Arc { circle, .. } => {
            let at = |out: f64, sign: f64| circle.center + Vec2::new(out, z) * (circle.radius * sign);
            let all = turns.into_iter().flat_map(|(a, out)| [(a, at(out, 1.0)), (a, at(out, -1.0))]);
            all.filter(|(_, q)| q.x >= 0.0).collect()
        }
    }
}

/// Sums and differences too: past a right angle the plane lies between the two ways.
fn tried(a: Vec<Vec3>, b: Vec<Vec3>, by: impl Fn(Vec3) -> bool) -> bool {
    if a.iter().chain(&b).any(|n| by(*n)) {
        return true;
    }
    let mixed = a.iter().flat_map(|m| b.iter().flat_map(|n| [*m + *n, *m - *n]));
    mixed.filter_map(Dir3::new).any(|n| by(n.vec()))
}

/// Whether two faces keep to their own sides of a plane, and one of them touches it at its edges alone.
pub(crate) fn faces(a: &Parts, f: usize, b: &Parts, g: usize, limit: f64) -> bool {
    tried(ways(a, f), ways(b, g), |n| {
        let (low, high) = a.body.reach(&a.body.faces[f], &a.flat[f], n);
        let (from, to) = b.body.reach(&b.body.faces[g], &b.flat[g], n);
        // The way from the first to the second.
        let (n, gap, own, other) =
            if from + to > low + high { (n, from - high, high, -from) } else { (-n, low - to, -low, to) };
        gap > limit || gap >= -limit && !(bulges(a, f, n, own, limit) && bulges(b, g, -n, other, limit))
    })
}

/// Whether an edge and a face keep to their own sides of a plane that the edge touches at an end alone.
pub(crate) fn edge(edge: &Course, parts: &Parts, f: usize, limit: f64) -> bool {
    let ends = [edge.at(0.0), edge.at(1.0)];
    let own = match edge {
        Course::Straight([a, b]) => Dir3::new(*b - *a).map(Dir3::vec).into_iter().collect(),
        Course::Round(arc) => {
            let z = arc.circle.frame.z().vec();
            let along = ends.map(|p| z.cross(p - arc.circle.frame.origin) * (1.0 / arc.circle.radius));
            vec![z, along[0], along[1]]
        }
        Course::Oval(arc) => {
            let n = arc.long.cross(arc.short);
            let along = |t: f64| arc.short * cos(t) - arc.long * sin(t);
            let all = [n, along(arc.from), along(arc.from + arc.sweep)];
            all.into_iter().filter_map(Dir3::new).map(Dir3::vec).collect()
        }
        Course::Fitted(f) => {
            let along = [f.speed(0.0), f.speed(f.whole())];
            [along[0].cross(along[1]), along[0], along[1]].into_iter().filter_map(Dir3::new).map(Dir3::vec).collect()
        }
        Course::Helix(h) => {
            let z = h.axis.z().vec();
            let along = ends.map(|p| z.cross(p - h.axis.origin) + z * h.climb);
            [z, along[0], along[1]].into_iter().filter_map(Dir3::new).map(Dir3::vec).collect()
        }
    };
    tried(ways(parts, f), own, |n| {
        let (low, high) = edge.reach(n);
        let (from, to) = parts.body.reach(&parts.body.faces[f], &parts.flat[f], n);
        let (n, gap, far) = if from + to > low + high { (n, from - high, high) } else { (-n, low - to, -low) };
        let [p, q] = ends.map(|p| p.to_vec().dot(n));
        // It reaches farthest at one end, and leaves the plane from there.
        let at_end = high - low > limit && far - p.max(q) <= 0.01 * limit;
        gap > limit || gap >= -limit && at_end
    })
}
