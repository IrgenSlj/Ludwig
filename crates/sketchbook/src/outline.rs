//! From raw samples to a stroke's shape: a smoothed centreline with a radius at each node, and the closed outline
//! the client fills.
//!
//! Smoothing is causal (each node pulls toward the new sample from the previous node), so a node never changes once
//! the next one exists: while drawing, everything before [`Tracer::frozen`] is final and only the tail is redrawn.
//! The live tip runs to the raw pen position, so the line never lags behind the nib.
//!
//! Everything is measured in time or length, never in samples, so a pen at 240 Hz and a mouse at 60 Hz draw the
//! same line from the same hand. The time constants give at 60 Hz the per-sample smoothing the pad was tuned with.

use crate::media::{self, Spec};
use crate::model::{EdgeAlignment, EdgeInk, Guide, Hole, Line, Medium, Path, Pressure, Sample, Size, Stroke};
use crate::within::Within;
use crate::{Point2, Vec2};
use ludwig_math::angle;
use ludwig_math::vec::Dir2;
use ludwig_plane::path::Span;

/// Samples closer than this to the last kept one (screen pixels) are skipped.
const MIN_STEP_PX: f64 = 0.6;
/// The thinnest radius drawn (screen pixels).
const MIN_RADIUS_PX: f64 = 0.15;
/// How long a stroke without real pressure takes to swell in and to taper out (ms), as a pen's pressure would, and the
/// share of its width at the first and last node.
const TAPER_IN_MS: f64 = 66.7;
const TAPER_OUT_MS: f64 = 83.3;
const TAPER_IN_FROM: f64 = 0.2;
const TAPER_OUT_FROM: f64 = 1.0 / 6.0;
/// Time constants (ms) of the simulated pressure and of the brush's speed.
const PRESSURE_MS: f64 = 38.9;
const SPEED_MS: f64 = 50.0;
/// cos and sin of π/8: caps are drawn in eight steps of 22.5° without trigonometry.
const COS_STEP: f64 = 0.923_879_532_511_286_7;
const SIN_STEP: f64 = 0.382_683_432_365_089_8;

/// The share a first-order low-pass with time constant `tau` moves toward a sample `dt` after the last (both ms).
/// This is the backward-Euler step, so a steady ramp trails by exactly `tau` at any sample rate.
fn pull(dt: f64, tau: f64) -> f64 {
    if dt + tau > 0.0 { dt / (dt + tau) } else { 1.0 }
}

/// The share of its width a stroke without real pressure has `dt` ms from its start or end.
fn taper(dt: f64, span: f64, from: f64) -> f64 {
    (from + (1.0 - from) * dt / span).min(1.0)
}

/// A centreline node: position and half-width, sheet units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Node {
    pub at: Point2,
    pub r: f64,
}

/// Builds a centreline as samples arrive.
#[derive(Clone, Debug)]
pub struct Tracer {
    spec: Spec,
    size: f64,
    scale: f64,
    device: bool,
    held: bool,
    nodes: Vec<Node>,
    /// When each node's sample came, ms.
    times: Vec<f64>,
    last: Option<Sample>,
    tip: Option<Sample>,
    pressure: f64,
    speed: f64,
}

impl Tracer {
    pub fn new(medium: Medium, size: Size, pressure: Pressure, scale: f64) -> Self {
        Self {
            spec: media::of(medium).spec,
            size: size.factor(),
            scale,
            device: pressure == Pressure::Device,
            held: false,
            nodes: Vec::new(),
            times: Vec::new(),
            last: None,
            tip: None,
            pressure: 0.5,
            speed: 1.0,
        }
    }

    /// Samples on a physical edge already have their final positions. Pressure still follows the medium.
    pub fn on_edge(mut self, held: bool) -> Self {
        self.held = held;
        self
    }

    pub fn push(&mut self, s: Sample) {
        self.tip = Some(s);
        let (step, dt) = match self.last {
            Some(l) => (l.at.distance(s.at) / self.scale, (s.t_ms - l.t_ms).max(0.0)),
            None => (0.0, 0.0),
        };
        if !self.held && self.last.is_some() && step < MIN_STEP_PX {
            return;
        }
        let v = step / dt.max(1.0); // screen px per ms
        if self.device {
            self.pressure = s.pressure.within(0.0, 1.0);
        } else {
            // Slow and deliberate reads as pressing harder.
            let target = 0.75 - 0.35 * (v / 3.0).min(1.0);
            self.pressure += (target - self.pressure) * pull(dt, PRESSURE_MS);
        }
        if self.spec.speed_thins {
            self.speed += ((1.2 - v * 0.2).within(0.5, 1.15) - self.speed) * pull(dt, SPEED_MS);
        }
        let at = self
            .nodes
            .last()
            .filter(|_| !self.held)
            .map_or(s.at, |prev| prev.at.lerp(s.at, pull(dt, self.spec.smooth_ms)));
        let mut w = self.spec.width * self.size * self.spec.factor(self.pressure);
        if self.spec.speed_thins {
            w *= self.speed;
        }
        if self.spec.tilt_widens && self.device && s.tilt_deg > 25.0 {
            w *= 1.0 + ((s.tilt_deg - 25.0) / 45.0).min(1.0) * 1.6;
        }
        if !self.device {
            w *= taper(s.t_ms - self.times.first().copied().unwrap_or(s.t_ms), TAPER_IN_MS, TAPER_IN_FROM);
        }
        let r = (w / 2.0).max(MIN_RADIUS_PX) * self.scale;
        self.nodes.push(Node { at, r });
        self.times.push(s.t_ms);
        self.last = Some(s);
    }

    /// Nodes before this index, and their outline, no longer change while drawing.
    pub fn frozen(&self) -> usize {
        self.nodes.len().saturating_sub(2)
    }

    /// The centreline so far, ending at the raw pen position.
    pub fn live(&self) -> Vec<Node> {
        let mut out = self.nodes.clone();
        if let (Some(tip), Some(end)) = (self.tip, self.nodes.last())
            && tip.at != end.at
        {
            out.push(Node { at: tip.at, r: end.r });
        }
        out
    }

    /// The finished centreline; without real pressure the end tapers out.
    pub fn finish(self) -> Vec<Node> {
        let mut out = self.live();
        if !self.device {
            // The raw tip, when it was added, is the newest.
            let tip = self.tip.map(|s| s.t_ms);
            let times = self.times.iter().copied().chain(tip.filter(|_| out.len() > self.nodes.len()));
            let times: Vec<f64> = times.collect();
            let end = times.last().copied().unwrap_or(0.0);
            for (node, t) in out.iter_mut().zip(&times).rev() {
                if end - t >= TAPER_OUT_MS {
                    break;
                }
                node.r = (node.r * taper(end - t, TAPER_OUT_MS, TAPER_OUT_FROM)).max(MIN_RADIUS_PX * self.scale);
            }
        }
        out
    }
}

/// The finished centreline of a stored stroke, before its item's placement.
pub fn trace(medium: Medium, size: Size, stroke: &Stroke) -> Vec<Node> {
    let mut t = Tracer::new(medium, size, stroke.pressure, stroke.scale).on_edge(stroke.edge_ink.is_some());
    for s in &stroke.samples {
        t.push(*s);
    }
    let mut nodes = t.finish();
    align_edge(&mut nodes, stroke.guide, stroke.edge_ink);
    nodes
}

/// Align the ink with the boundary after pressure, speed, tilt and taper determine its width.
pub(crate) fn align_edge(nodes: &mut [Node], guide: Guide, ink: Option<EdgeInk>) {
    let Some(ink) = ink else { return };
    let side = match ink.alignment {
        EdgeAlignment::Outer => 1.0,
        EdgeAlignment::Inner => -1.0,
        EdgeAlignment::Centerline => return,
    };
    let side = if ink.inset { -side } else { side };
    match guide {
        Guide::Ruler { a, b } => {
            let Some(normal) = Dir2::new(a - b).map(Dir2::perp) else { return };
            for n in nodes {
                n.at = n.at + normal * (side * n.r);
            }
        }
        Guide::Compass { centre, radius } if radius.is_finite() && radius > 0.0 => {
            for n in nodes {
                let Some(dir) = Dir2::new(n.at - centre) else { continue };
                if side < 0.0 {
                    n.r = n.r.min(radius);
                }
                n.at = centre + dir * (radius + side * n.r);
            }
        }
        Guide::Template { hole, centre, axis, size } if size.x > 0.0 && size.y > 0.0 => {
            let Some(u) = Dir2::new(axis) else { return };
            let v = u.perp();
            let (a, b) = (size.x / 2.0, size.y / 2.0);
            for n in nodes {
                let d = n.at - centre;
                let (x, y) = (d.dot(u.vec()) / a, d.dot(v.vec()) / b);
                match hole {
                    Hole::Square => {
                        if side < 0.0 {
                            n.r = n.r.min(a.min(b));
                        }
                        let reach = x.abs().max(y.abs());
                        if reach > 0.0 {
                            n.at = centre + u * (x / reach * (a + side * n.r)) + v * (y / reach * (b + side * n.r));
                        }
                    }
                    Hole::Ellipse => {
                        if side < 0.0 {
                            n.r = n.r.min(a.min(b).powi(2) / a.max(b));
                        }
                        if let (Some(radial), Some(normal)) =
                            (Dir2::new(Vec2::new(x, y)), Dir2::new(u * (x / a) + v * (y / b)))
                        {
                            n.at = centre + u * (a * radial.x()) + v * (b * radial.y()) + normal * (side * n.r);
                        }
                    }
                }
            }
        }
        _ => {}
    }
}

/// Half the width of a straight line in `medium` at `size`, drawn at `scale` sheet units per px.
pub fn line_radius(medium: Medium, size: Size, scale: f64) -> f64 {
    (media::of(medium).nib_px() * size.factor() / 2.0).max(MIN_RADIUS_PX) * scale
}

/// The centreline of a straight line item: its vertices (the first again at the end when closed), each at the
/// medium's width at half pressure, before its item's placement.
pub fn line_nodes(medium: Medium, size: Size, line: &Line) -> Vec<Node> {
    let r = line_radius(medium, size, line.scale);
    let close = line.closed.then(|| line.vertices.first()).flatten();
    line.vertices.iter().chain(close).map(|&at| Node { at, r }).collect()
}

/// The centreline of an exact path: its start, each span's end, and points along each arc no more than 3° apart
/// (K0's turn steps, so no sine), each at the medium's width at half pressure, before its item's placement.
pub fn path_nodes(medium: Medium, size: Size, path: &Path) -> Vec<Node> {
    let r = line_radius(medium, size, path.scale);
    let mut at = path.path.start();
    let mut out = vec![Node { at, r }];
    for span in path.path.spans() {
        if let Span::Arc { center, to, ccw } = span {
            let radius = at.distance(center);
            let radial = |p: Point2| Dir2::new(p - center).expect("an arc's ends are off its centre");
            let along = angle::steps(radial(at), radial(to), ccw);
            out.extend(along.into_iter().map(|d| Node { at: center + d.vec() * radius, r }));
        }
        at = span.to();
        out.push(Node { at, r });
    }
    out
}

fn turn_cw(v: Vec2) -> Vec2 {
    Vec2::new(v.x * COS_STEP + v.y * SIN_STEP, -v.x * SIN_STEP + v.y * COS_STEP)
}

/// The closed outline around a centreline: left side, round end cap, right side back, round start cap. Hatch it with
/// the non-zero rule (sharp turns make the inner side overlap itself).
pub fn outline(nodes: &[Node]) -> Vec<Point2> {
    let n = nodes.len();
    if n == 0 {
        return Vec::new();
    }
    if n == 1 {
        let Node { at, r } = nodes[0];
        let mut u = Vec2::new(0.0, r);
        return (0..16)
            .map(|_| {
                let p = at + u;
                u = turn_cw(u);
                p
            })
            .collect();
    }
    let mut normals = Vec::with_capacity(n);
    let mut last = Vec2::new(0.0, 1.0);
    for i in 0..n {
        let d = nodes[(i + 1).min(n - 1)].at - nodes[i.saturating_sub(1)].at;
        let len = d.length();
        if len > 0.0 {
            last = (d * (1.0 / len)).perp();
        }
        normals.push(last);
    }
    let mut out = Vec::with_capacity(2 * n + 16);
    out.extend(nodes.iter().zip(&normals).map(|(k, &m)| k.at + m * k.r));
    // End cap: from the left offset, clockwise through the forward direction to the right offset.
    let mut u = normals[n - 1] * nodes[n - 1].r;
    for _ in 0..7 {
        u = turn_cw(u);
        out.push(nodes[n - 1].at + u);
    }
    out.extend(nodes.iter().zip(&normals).rev().map(|(k, &m)| k.at - m * k.r));
    let mut u = normals[0] * (-nodes[0].r);
    for _ in 0..7 {
        u = turn_cw(u);
        out.push(nodes[0].at + u);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(n: usize, pressure: Pressure) -> Stroke {
        let samples = (0..n)
            .map(|i| Sample {
                at: Point2::new(i as f64 * 4.0, 0.0),
                pressure: 0.5,
                tilt_deg: 0.0,
                t_ms: i as f64 * 8.0,
            })
            .collect();
        Stroke { pressure, scale: 1.0, samples, guide: Default::default(), edge_ink: None }
    }

    #[test]
    fn straight_pen_line_is_a_capsule() {
        let nodes = trace(Medium::TechnicalPen, Size::MEDIUM, &line(30, Pressure::Device));
        let r = media::of(Medium::TechnicalPen).spec.factor(0.5) * 1.5 / 2.0;
        assert!(nodes.iter().all(|k| (k.r - r).abs() < 1e-12));
        let (a, b) = (nodes[0].at, nodes[nodes.len() - 1].at);
        for p in outline(&nodes) {
            let t = ((p - a).dot(b - a) / (b - a).dot(b - a)).within(0.0, 1.0);
            assert!((p.distance(a.lerp(b, t)) - r).abs() < 1e-9, "{p:?}");
        }
    }

    #[test]
    fn line_reaches_the_pen_and_tapers_without_pressure() {
        let s = line(30, Pressure::Simulated);
        let nodes = trace(Medium::Pencil, Size::MEDIUM, &s);
        assert_eq!(nodes.last().unwrap().at, s.samples.last().unwrap().at);
        let mid = nodes[nodes.len() / 2].r;
        assert!(nodes[0].r < mid / 2.0 && nodes.last().unwrap().r < mid / 2.0);
    }

    #[test]
    fn frozen_nodes_do_not_change() {
        for pressure in [Pressure::Device, Pressure::Simulated] {
            let s = line(40, pressure);
            let mut t = Tracer::new(Medium::Brush, Size::BOLD, pressure, 1.0);
            let mut seen: Vec<Node> = Vec::new();
            for x in s.samples {
                t.push(x);
                let live = t.live();
                assert_eq!(&live[..t.frozen().min(seen.len())], &seen[..t.frozen().min(seen.len())]);
                seen = live;
            }
        }
    }

    /// Half a second of a hand speeding up along a curve, pressing harder, sampled `rate` times a second.
    fn hand(rate: f64, pressure: Pressure) -> Stroke {
        let samples = (0..=(rate / 2.0) as usize)
            .map(|k| {
                let t = k as f64 / rate;
                Sample {
                    at: Point2::new(400.0 * t, 1500.0 * t * t),
                    pressure: 0.3 + t,
                    tilt_deg: 0.0,
                    t_ms: 1000.0 * t,
                }
            })
            .collect();
        Stroke { pressure, scale: 1.0, samples, guide: Default::default(), edge_ink: None }
    }

    /// The farthest a node of `a` lies off the centreline `b`, and how far its radius is from `b`'s there.
    fn apart(a: &[Node], b: &[Node]) -> (f64, f64) {
        let near = |n: &Node| {
            let on = |w: &[Node]| {
                let ab = w[1].at - w[0].at;
                let t = ((n.at - w[0].at).dot(ab) / ab.dot(ab).max(f64::MIN_POSITIVE)).within(0.0, 1.0);
                (n.at.distance(w[0].at.lerp(w[1].at, t)), w[0].r + (w[1].r - w[0].r) * t)
            };
            b.windows(2).map(on).fold((f64::MAX, 0.0), |m, x| if x.0 < m.0 { x } else { m })
        };
        a.iter().map(|n| (near(n).0, (n.r - near(n).1).abs())).fold((0.0, 0.0), |m, x| (m.0.max(x.0), m.1.max(x.1)))
    }

    /// The same hand on a 60 Hz mouse and a 240 Hz pen draws the same line. Smoothing, pressure and taper by sample
    /// count put the brush 1.1 px off its path and the marker 6 px off its width here.
    #[test]
    fn the_line_does_not_depend_on_the_event_rate() {
        for pressure in [Pressure::Device, Pressure::Simulated] {
            for m in Medium::ALL {
                let slow = trace(m, Size::MEDIUM, &hand(60.0, pressure));
                for rate in [120.0, 240.0] {
                    let (path, r) = apart(&trace(m, Size::MEDIUM, &hand(rate, pressure)), &slow);
                    assert!(path < 0.5 && r < 0.5, "{m:?} {pressure:?} at {rate} Hz: path {path}, radius {r}");
                }
            }
        }
    }

    #[test]
    fn dot_is_a_disc() {
        let nodes = trace(Medium::Marker, Size::MEDIUM, &line(1, Pressure::Device));
        assert_eq!(nodes.len(), 1);
        assert_eq!(outline(&nodes).len(), 16);
    }
}
