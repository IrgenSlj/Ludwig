//! A walk worked out (4.5, CAM4): where the eye is at each moment on its way along a drawn line or through kept views, how long it
//! takes, and which solids it goes through. It goes at one speed. Along a line it looks ahead, and turns at a corner a little before
//! and after it; through views it bends from one to the next, and a turn on the spot takes its time too.

use std::sync::Arc;

use ludwig_book::eye::{EyeDef, Stand};
use ludwig_book::model::{Book, PartId};
use ludwig_book::walk::{Rail, Walk};
use ludwig_geometry::DVec3;
use ludwig_math::num::atan2;
use ludwig_plane::curve::Curve;

use crate::solids::Shape;
use crate::view::{Parts, View, boxed};

/// Along a line, the way it looks is the mean of the line's so many mm behind it and before it: at a walk's pace a square corner
/// takes three seconds.
const REACH: f64 = 2000.0;
/// Between two of the places that are worked out, mm; a long walk has [`MOST`] of them.
const STEP: f64 = 100.0;
const MOST: f64 = 4000.0;
/// Turning by a degree takes as long as walking so many mm: at a walk's pace, 20 degrees a second.
const DEGREE: f64 = 70.0;
/// A second to get going, and one to stop.
const SOFT: f64 = 1.0;

/// Where the eye is on its way.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Station {
    /// How much of the way is behind it, turns on the spot too, and how much of it was walked, mm.
    gone: f64,
    far: f64,
    eye: DVec3,
    /// Degrees from +x that it looks, any number of turns, and above the ground that it stands: a kept view's.
    turn: f64,
    tilt: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Way {
    /// Two at least, each further than the one before.
    stations: Arc<[Station]>,
    look: Stand,
    /// Without its beginning and end, seconds.
    even: f64,
}

/// A solid that the eye goes through, and how far along, mm.
#[derive(Clone, Debug, PartialEq)]
pub struct Met {
    pub part: PartId,
    pub far: f64,
}

impl Way {
    /// The walk of a kept view; `None` where the view stands still, or where what it goes along is gone or has no length.
    pub fn of(book: &Book, view: &EyeDef) -> Option<Self> {
        let Walk { by, pace } = view.walk.as_ref()?;
        let stations = match by {
            Rail::Line { on, line, eye, back } => {
                let (path, at) = book.walked(on, line)?;
                let mut points: Vec<DVec3> = Vec::new();
                for curve in path.curves() {
                    let n = match curve {
                        Curve::Seg(_) => 1,
                        curve => (curve.length() / STEP).ceil().clamp(8.0, 512.0) as usize,
                    };
                    points.extend((0..=n).map(|i| {
                        let p = at(curve.at(i as f64 / n as f64));
                        DVec3::new(p.x, p.y, p.z + eye)
                    }));
                }
                if *back {
                    points.reverse();
                }
                points.dedup_by(|a, b| a.distance(*b) < 1e-6);
                along(&points, &view.stand)
            }
            Rail::Through(eyes) => {
                let stands = eyes.iter().filter_map(|id| book.live_eyes().find(|e| e.id() == *id));
                through(
                    stands
                        .filter_map(|e| View::stood(&e.def.stand).map(|eye| (eye, e.def.stand.turn, e.def.stand.tilt))),
                )
            }
        };
        let long = stations.last()?.gone;
        (stations.len() > 1).then(|| Self { stations: stations.into(), look: view.stand, even: long / (pace * 1000.0) })
    }

    /// How long it takes, seconds.
    pub fn seconds(&self) -> f64 {
        if self.even >= SOFT { self.even + SOFT } else { 2.0 * (self.even * SOFT).sqrt() }
    }

    /// How far it goes, mm.
    pub fn far(&self) -> f64 {
        self.stations.last().map_or(0.0, |s| s.far)
    }

    /// The share of the time in which it gets going, and again in which it stops.
    pub(crate) fn ramp(&self) -> f64 {
        (SOFT / self.seconds()).min(0.5)
    }

    /// Puts the view where it is after this share of the way.
    pub(crate) fn put(&self, view: &mut View, share: f64) {
        let gone = share.clamp(0.0, 1.0) * self.stations.last().map_or(0.0, |s| s.gone);
        let next = self.stations.partition_point(|s| s.gone < gone).clamp(1, self.stations.len() - 1);
        let (a, b) = (self.stations[next - 1], self.stations[next]);
        let t = ((gone - a.gone) / (b.gone - a.gone)).clamp(0.0, 1.0);
        let mix = |a: f64, b: f64| a + (b - a) * t;
        view.walks(a.eye.lerp(b.eye, t), [mix(a.turn, b.turn), mix(a.tilt, b.tilt)], &self.look);
    }

    /// The solids in sight that the eye goes through, each where it first does, in that order.
    pub fn meets(&self, parts: &Parts) -> Vec<Met> {
        let mut met: Vec<Met> = Vec::new();
        for (id, made) in parts.iter().filter_map(|(id, made)| Some((id, made.as_ref().ok()?))) {
            let first = made.seen().filter_map(|stood| {
                let own = stood.at.basis().transpose();
                let line: Vec<DVec3> = self.stations.iter().map(|s| own * (s.eye - stood.at.origin())).collect();
                let (i, t) = first(&made.shape, &line)?;
                let (a, b) = (self.stations[i].far, self.stations[i + 1].far);
                Some(a + (b - a) * t)
            });
            if let Some(far) = first.reduce(f64::min) {
                met.push(Met { part: id.clone(), far });
            }
        }
        ludwig_math::sorted::sort_by(&mut met, |a, b| a.far.total_cmp(&b.far));
        met
    }
}

/// Which piece of a line first goes through a solid's surface, and at what share of that piece.
fn first(shape: &Shape, line: &[DVec3]) -> Option<(usize, f64)> {
    let corners = boxed(shape);
    let (low, high) = (corners.iter().copied().reduce(DVec3::min)?, corners.iter().copied().reduce(DVec3::max)?);
    let apart = |a: DVec3, b: DVec3| a.max(b).cmplt(low).any() || a.min(b).cmpgt(high).any();
    let mesh = &shape.mesh;
    let point = |i: u32| DVec3::from(mesh.positions[i as usize].map(f64::from));
    line.windows(2).enumerate().filter(|(_, ends)| !apart(ends[0], ends[1])).find_map(|(i, ends)| {
        let (from, way) = (ends[0], ends[1] - ends[0]);
        let crossed = |t: &[u32; 3]| {
            let [a, b, c] = t.map(point);
            let normal = (b - a).cross(c - a);
            let across = way.dot(normal);
            let share = (a - from).dot(normal) / across;
            let p = from + way * share - a;
            let on = |u: DVec3, v: DVec3| u.cross(v).dot(normal) >= 0.0;
            // The corners are seen from the point, so each side has it on its left.
            let inside = on(b - a, p) && on(c - b, p + a - b) && on(a - c, p + a - c);
            (across != 0.0 && (0.0..=1.0).contains(&share) && inside).then_some(share)
        };
        mesh.triangles.iter().filter_map(crossed).reduce(f64::min).map(|share| (i, share))
    })
}

/// Of the ways round to an angle, the one nearest to another, degrees.
fn nearest(turn: f64, to: f64) -> f64 {
    to + (turn - to + 180.0).rem_euclid(360.0) - 180.0
}

/// Along the corners of a line, as far as `stand` looks up or down.
fn along(points: &[DVec3], stand: &Stand) -> Vec<Station> {
    if points.len() < 2 {
        return vec![];
    }
    // The way each piece goes, on from the one before; one that goes straight up has none of its own.
    let heads = points.windows(2).map(|p| {
        let way = p[1] - p[0];
        (way.truncate().length() > 1e-6 * way.length()).then(|| atan2(way.y, way.x).to_degrees())
    });
    let mut heads: Vec<Option<f64>> = heads.collect();
    let mut on = heads.iter().flatten().next().copied().unwrap_or(stand.turn + 180.0);
    for head in &mut heads {
        on = head.map_or(on, |head| nearest(head, on));
        *head = Some(on);
    }
    // How long the line is up to each corner, and the sum of its ways up to there.
    let (mut far, mut sum) = (vec![0.0], vec![0.0]);
    for (p, head) in points.windows(2).zip(heads.iter().flatten()) {
        let mm = p[0].distance(p[1]);
        sum.push(sum[sum.len() - 1] + head * mm);
        far.push(far[far.len() - 1] + mm);
    }
    let long = far[far.len() - 1];
    let piece = |at: f64| far.partition_point(|f| *f <= at).clamp(1, far.len() - 1) - 1;
    let summed = |at: f64| {
        let i = piece(at);
        sum[i] + (sum[i + 1] - sum[i]) * (at - far[i]) / (far[i + 1] - far[i])
    };
    let steps = (long / STEP).ceil().clamp(1.0, MOST) as usize;
    let mut places: Vec<f64> = (0..=steps).map(|i| long * i as f64 / steps as f64).chain(far.iter().copied()).collect();
    ludwig_math::sorted::sort_by(&mut places, f64::total_cmp);
    places.dedup_by(|a, b| *a - *b < 1e-6);
    let station = |at: f64| {
        let i = piece(at);
        let eye = points[i].lerp(points[i + 1], (at - far[i]) / (far[i + 1] - far[i]));
        let head = (summed(at + REACH) - summed(at - REACH)) / (2.0 * REACH);
        Station { gone: at, far: at, eye, turn: head + 180.0, tilt: stand.tilt }
    };
    places.into_iter().map(station).collect()
}

/// From view to view, each where its eye stands, how it is turned and tilted: a smooth curve through all of them, its angles
/// too, that does not swing out.
fn through(views: impl Iterator<Item = (DVec3, f64, f64)>) -> Vec<Station> {
    type Knot = [f64; 5];
    let minus = |a: Knot, b: Knot| std::array::from_fn::<f64, 5, _>(|k| a[k] - b[k]);
    let long = |a: Knot| a.iter().map(|x| x * x).sum::<f64>().sqrt();
    let mut knots: Vec<Knot> = Vec::new();
    for (eye, turn, tilt) in views {
        let turn = knots.last().map_or(turn, |last| nearest(turn, last[3] / DEGREE));
        let knot = [eye.x, eye.y, eye.z, turn * DEGREE, tilt * DEGREE];
        if knots.last().is_none_or(|last| long(minus(knot, *last)) > 1e-3) {
            knots.push(knot);
        }
    }
    let [Some(first), Some(last)] = [knots.first().copied(), knots.last().copied()] else { return vec![] };
    let station = |k: Knot, was: Option<&Station>| {
        let eye = DVec3::new(k[0], k[1], k[2]);
        let (turn, tilt) = (k[3] / DEGREE, k[4] / DEGREE);
        let (gone, far) = was.map_or((0.0, 0.0), |was| {
            let walked = eye.distance(was.eye);
            let turned = [turn - was.turn, tilt - was.tilt].map(|d| d * DEGREE);
            (was.gone + long([walked, turned[0], turned[1], 0.0, 0.0]), was.far + walked)
        });
        Station { gone, far, eye, turn, tilt }
    };
    let mut stations = vec![station(first, None)];
    for i in 1..knots.len() {
        let (b, c) = (knots[i - 1], knots[i]);
        // Beyond either end it goes on as it came.
        let beyond = |p: Knot, q: Knot| std::array::from_fn::<f64, 5, _>(|k| 2.0 * p[k] - q[k]);
        let a = if i > 1 { knots[i - 2] } else { beyond(b, c) };
        let d = knots.get(i + 1).copied().unwrap_or_else(|| beyond(c, b));
        // The curve through four points, its time between two going by the root of how far apart they are.
        let t1 = long(minus(b, a)).sqrt();
        let t2 = t1 + long(minus(c, b)).sqrt();
        let t3 = t2 + long(minus(d, c)).sqrt();
        let mix = |a: Knot, b: Knot, from: f64, to: f64, t: f64| {
            let share = (t - from) / (to - from);
            std::array::from_fn::<f64, 5, _>(|k| a[k] + (b[k] - a[k]) * share)
        };
        let n = (long(minus(c, b)) / STEP).ceil().clamp(16.0, 512.0) as usize;
        for j in 1..=n {
            let t = t1 + (t2 - t1) * j as f64 / n as f64;
            let (ab, bc, cd) = (mix(a, b, 0.0, t1, t), mix(b, c, t1, t2, t), mix(c, d, t2, t3, t));
            let at = mix(mix(ab, bc, 0.0, t2, t), mix(bc, cd, t1, t3, t), t1, t2, t);
            let next = station(if j == n { c } else { at }, stations.last());
            stations.push(next);
        }
    }
    debug_assert_eq!(stations.last().map(|s| s.eye), Some(DVec3::new(last[0], last[1], last[2])));
    stations
}
