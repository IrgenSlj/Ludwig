//! From raw samples to a stroke's shape: a smoothed centreline with a radius at each node, and the closed outline
//! the client fills.
//!
//! Smoothing is causal (each node pulls toward the new sample from the previous node), so a node never changes once
//! the next one exists: while drawing, everything before [`Tracer::frozen`] is final and only the tail is redrawn.
//! The live tip runs to the raw pen position, so the line never lags behind the nib.
//!
//! Everything is measured in time or length, never in samples, so a pen at 240 Hz and a mouse at 60 Hz draw the
//! same line from the same hand. The time constants give at 60 Hz the per-sample smoothing the pad was tuned with.

use crate::dash::{self, Measure};
use crate::media::{self, Lays, Spec};
use crate::model::{
    EdgeAlignment, EdgeInk, Guide, GuideTurn, Hole, Line, Medium, Path, Pressure, Sample, Size, Stroke,
};
use crate::within::Within;
use crate::{Point2, Vec2};
use ludwig_math::tol::RESOLUTION;
use ludwig_math::vec::Dir2;
use ludwig_math::{angle, num};
use ludwig_plane::curve::Free;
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

/// A centreline node: position and half-width, sheet units, and how hard the hand pressed there, 0 to 1, which only a stick's paint
/// shows by itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Node {
    pub at: Point2,
    pub r: f64,
    pub press: f64,
    /// When the hand was there, ms after it came down, which only a wash and a cloud show; 0 for a line without a hand.
    pub t: f64,
    /// How a can is held askew: towards its upper end, as long as the tangent of the angle. Nothing for what does not show it.
    pub lean: Vec2,
}

impl Node {
    /// A node of a line without a hand.
    pub fn even(at: Point2, r: f64) -> Self {
        Self { at, r, press: EVEN, t: 0.0, lean: Vec2::ZERO }
    }
}

/// How hard a line without a hand is pressed.
pub const EVEN: f64 = 0.5;
/// A hand that writes holds its pen so, degrees from upright: only what is more says that it is held askew.
const WRITES_DEG: f64 = 25.0;

/// How far over a pen is held, beyond how a hand writes.
fn askew(s: &Sample) -> Vec2 {
    let over = (s.tilt_deg - WRITES_DEG).within(0.0, 45.0).to_radians();
    let way = s.toward_deg.to_radians();
    Vec2::new(num::cos(way), num::sin(way)) * (num::sin(over) / num::cos(over))
}

/// Builds a centreline as samples arrive.
#[derive(Clone, Debug)]
pub struct Tracer {
    spec: Spec,
    /// Water has gone on from what a wet brush left: its last touch is one more, and the one before stays.
    wet: bool,
    /// Each touch counts, also where the one before was: a can goes on spraying.
    stays: bool,
    /// Without a pen's own pressure the hand comes down and lifts by degrees.
    points: bool,
    size: f64,
    scale: f64,
    device: bool,
    held: bool,
    stabilization: Option<u32>,
    velocity: Vec2,
    nodes: Vec<Node>,
    last: Option<Sample>,
    tip: Option<Sample>,
    pressure: f64,
    speed: f64,
}

impl Tracer {
    pub fn new(medium: Medium, size: Size, pressure: Pressure, scale: f64) -> Self {
        Self {
            spec: media::of(medium).spec,
            wet: media::of(medium).lays == Lays::Wash,
            stays: media::of(medium).stays(),
            points: media::of(medium).points(),
            size: size.factor(),
            scale,
            device: pressure == Pressure::Device,
            held: false,
            stabilization: None,
            velocity: Vec2::ZERO,
            nodes: Vec::new(),
            last: None,
            tip: None,
            pressure: 0.5,
            speed: 1.0,
        }
    }

    /// Samples on a physical edge, or on a compass's arc, already have their final positions. Pressure still follows the medium.
    pub fn on_edge(mut self, held: bool) -> Self {
        self.held = held;
        self
    }

    pub fn stabilized(mut self, percent: Option<u32>) -> Self {
        self.stabilization = percent;
        self
    }

    fn position(&mut self, s: Sample, dt: f64) -> Point2 {
        let Some(prev) = self.nodes.last() else { return s.at };
        match self.stabilization {
            _ if self.held => s.at,
            None => prev.at.lerp(s.at, pull(dt, self.spec.smooth_ms)),
            Some(0) => s.at,
            Some(percent) => {
                if let Some(last) = self.last
                    && dt > 0.0
                {
                    let velocity = (s.at - last.at) * (1.0 / (dt * self.scale));
                    self.velocity = self.velocity + (velocity - self.velocity) * pull(dt, 24.0);
                }
                // At a slow stroke the filter settles the tremor. Speed shifts its response toward the pen.
                let strength = f64::from(percent) / 100.0;
                let tau = 64.0 * strength / (1.0 + 4.0 * self.velocity.length());
                let at = prev.at.lerp(s.at, pull(dt, tau));
                let trail = s.at - at;
                let distance = trail.length();
                let max = 6.0 * strength * self.scale;
                if distance > max { s.at - trail * (max / distance) } else { at }
            }
        }
    }

    pub fn push(&mut self, s: Sample) {
        self.tip = Some(s);
        let (step, dt) = match self.last {
            Some(l) => (l.at.distance(s.at) / self.scale, (s.t_ms - l.t_ms).max(0.0)),
            None => (0.0, 0.0),
        };
        let counts = self.held || self.stays || self.stabilization.is_some();
        if !counts && self.last.is_some() && step < MIN_STEP_PX {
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
        let at = self.position(s, dt);
        let mut press = self.pressure;
        if self.points && !self.device {
            press *= taper(s.t_ms - self.nodes.first().map_or(s.t_ms, |n| n.t), TAPER_IN_MS, TAPER_IN_FROM);
        }
        let mut w = self.spec.width * self.size * self.spec.factor(press);
        if self.spec.speed_thins {
            w *= self.speed;
        }
        if self.spec.tilt_widens && self.device && s.tilt_deg > WRITES_DEG {
            w *= 1.0 + ((s.tilt_deg - WRITES_DEG) / 45.0).min(1.0) * 1.6;
        }
        if !self.device && self.spec.tapers {
            w *= taper(s.t_ms - self.nodes.first().map_or(s.t_ms, |n| n.t), TAPER_IN_MS, TAPER_IN_FROM);
        }
        let r = (w / 2.0).max(MIN_RADIUS_PX) * self.scale;
        let lean = if self.stays && self.device { askew(&s) } else { Vec2::ZERO };
        self.nodes.push(Node { at, r, press, t: s.t_ms, lean });
        self.last = Some(s);
    }

    /// Nodes before this index, and their outline, no longer change while drawing.
    pub fn frozen(&self) -> usize {
        self.nodes.len().saturating_sub(2)
    }

    /// The centreline so far. The assisted preview can trail behind the pointer, and so does a stick, by less than its own width: what it left
    /// does not change, so its paint only goes on.
    pub fn live(&self) -> Vec<Node> {
        self.with_tip(self.stabilization.is_none() && self.spec.tapers)
    }

    fn with_tip(&self, reach: bool) -> Vec<Node> {
        let mut out = self.nodes.clone();
        if reach
            && let (Some(tip), Some(end)) = (self.tip, self.nodes.last())
            && tip.at != end.at
        {
            out.push(Node { at: tip.at, t: tip.t_ms, ..*end });
        }
        out
    }

    /// The finished centreline; without real pressure the end tapers out.
    pub fn finish(self) -> Vec<Node> {
        let mut out = self.with_tip(self.wet || self.stabilization.is_none());
        if self.stabilization.is_some()
            && !self.wet
            && let (Some(tip), Some(end)) = (self.tip, out.last_mut())
        {
            end.at = tip.at;
        }
        if !self.device && self.points {
            let end = out.last().map_or(0.0, |n| n.t);
            for node in out.iter_mut().rev().take_while(|n| end - n.t < TAPER_OUT_MS) {
                // As wide as the hair spreads under that hand.
                let press = node.press * taper(end - node.t, TAPER_OUT_MS, TAPER_OUT_FROM);
                (node.r, node.press) = (node.r * self.spec.factor(press) / self.spec.factor(node.press), press);
            }
        }
        if !self.device && self.spec.tapers {
            let end = out.last().map_or(0.0, |n| n.t);
            for node in out.iter_mut().rev() {
                if end - node.t >= TAPER_OUT_MS {
                    break;
                }
                node.r = (node.r * taper(end - node.t, TAPER_OUT_MS, TAPER_OUT_FROM)).max(MIN_RADIUS_PX * self.scale);
            }
        }
        out
    }
}

/// A stretch of a longer centreline, with what its dashes need to go on where the stretch before it ends.
#[derive(Clone, Debug, PartialEq)]
pub struct Kept {
    pub nodes: Vec<Node>,
    /// How much of the line comes before it.
    pub before: f64,
    pub whole: Measure,
}

/// The stretches `kept` of a centreline, in their order along it ([`Stroke::kept`]).
pub fn stretches(nodes: &[Node], kept: &[[f64; 2]]) -> Vec<Kept> {
    let whole = Measure::of(nodes);
    let (mut node, mut length) = (0, 0.0);
    let each = kept.iter().map(|&k| {
        let own: Vec<Node> = stretch(nodes, k).into_iter().map(|(_, n)| n).collect();
        while node < (k[0] as usize).min(nodes.len().saturating_sub(1)) {
            length += nodes[node].at.distance(nodes[node + 1].at);
            node += 1;
        }
        let before = own.first().map_or(0.0, |n| length + nodes[node].at.distance(n.at));
        Kept { nodes: own, before, whole }
    });
    each.collect()
}

/// The stretches to paint a line of `count` nodes in that goes round corners: `kept`, or all of it, divided at each corner,
/// so that its ink has the sides of one edge at a time and two edges meet in a point.
pub fn edgewise(kept: &[[f64; 2]], turns: &[GuideTurn], count: usize) -> Vec<[f64; 2]> {
    let whole = [[0.0, count.saturating_sub(1) as f64]];
    let mut out = Vec::new();
    for &[mut from, to] in if kept.is_empty() { &whole[..] } else { kept } {
        for at in turns.iter().map(|t| f64::from(t.from)).filter(|&at| at < to) {
            if at > from {
                out.push([from, at]);
                from = at;
            }
        }
        out.push([from, to]);
    }
    out
}

/// A centreline from one place on it to another, each node with its place. Places are counted in nodes: 2.5 is halfway
/// from the third to the fourth. Two stretches that share a place have the same node there, to the bit.
pub fn stretch(nodes: &[Node], [from, to]: [f64; 2]) -> Vec<(f64, Node)> {
    let Some(last) = nodes.len().checked_sub(1) else { return Vec::new() };
    let to = to.min(last as f64);
    let from = from.min(to);
    let at = |place: f64| {
        let i = place as usize;
        let t = place - i as f64;
        (place, if t > 0.0 { dash::lerp(&nodes[i], &nodes[i + 1], t) } else { nodes[i] })
    };
    let inner = (from as usize + 1..=last).map(|i| i as f64).take_while(|&i| i < to);
    let end = (to > from).then_some(to);
    std::iter::once(from).chain(inner).chain(end).map(at).collect()
}

/// The finished centreline of a stored stroke, all of it, before its item's placement.
pub fn trace(medium: Medium, size: Size, stroke: &Stroke) -> Vec<Node> {
    // What went round a centre has every point on the arc already: smoothed, it would cut across.
    let held = stroke.edge_ink.is_some() || matches!(stroke.guide, Guide::Compass { .. });
    let mut t = Tracer::new(medium, size, stroke.pressure, stroke.scale).on_edge(held).stabilized(stroke.stabilization);
    for s in &stroke.samples {
        t.push(*s);
    }
    let mut nodes = t.finish();
    align_edges(&mut nodes, stroke.guide, &stroke.turns, stroke.edge_ink);
    nodes
}

/// Align the ink with the edges it went along, one after the other; at each corner the two meet in a mitre.
pub fn align_edges(nodes: &mut [Node], guide: Guide, turns: &[GuideTurn], ink: Option<EdgeInk>) {
    let raw = if turns.is_empty() { Vec::new() } else { nodes.to_vec() };
    let (mut from, mut along) = (0, guide);
    for turn in turns {
        let to = (turn.from as usize).min(raw.len()).max(from);
        align_edge(&mut nodes[from..to], along, ink);
        (from, along) = (to, turn.guide);
    }
    align_edge(&mut nodes[from..], along, ink);
    let aligned = if turns.is_empty() { Vec::new() } else { nodes.to_vec() };
    let mut before = guide;
    for turn in turns {
        let i = turn.from as usize;
        if let Some(corner) = raw.get(i) {
            let [a, b] = [before, turn.guide].map(|g| {
                let mut one = [*corner];
                align_edge(&mut one, g, ink);
                one[0]
            });
            let at = mitre(corner.at, a.at, b.at);
            nodes[i] = Node { at, r: a.r.min(b.r), ..*corner };
            // Inside a corner the ink of one edge ends at the mitre, or it would come out at the other edge.
            let past = |n: &Node, was: &Node| {
                let on = corner.at - was.at;
                on.dot(on) == 0.0 || (at - n.at).dot(on) < 0.0
            };
            for k in (0..i).rev().take_while(|&k| past(&aligned[k], &raw[k])) {
                nodes[k].at = at;
            }
            for k in (i + 1..raw.len()).take_while(|&k| past(&aligned[k], &raw[k])) {
                nodes[k].at = at;
            }
        }
        before = turn.guide;
    }
}

/// Where two lines beside a corner meet, `a` and `b` being the corner's own places beside its two edges.
fn mitre(corner: Point2, a: Point2, b: Point2) -> Point2 {
    let (u, v) = (a - corner, b - corner);
    let long = u.length() * v.length();
    let open = long + u.dot(v);
    if open > long * 1e-6 { corner + (u + v) * (long / open) } else { a }
}

/// Align the ink with the boundary after pressure, speed, tilt and taper determine its width.
pub fn align_edge(nodes: &mut [Node], guide: Guide, ink: Option<EdgeInk>) {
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
    line.vertices.iter().chain(close).map(|&at| Node::even(at, r)).collect()
}

/// Samples a path for the sketch hatch's polygon rings. Display and picking use the analytic spans.
pub fn path_points(path: &Path) -> Vec<Point2> {
    points(&path.path)
}

/// The same of the curve alone.
pub fn points(path: &ludwig_plane::path::Path) -> Vec<Point2> {
    let mut at = path.start();
    let mut out = vec![at];
    for span in path.spans() {
        if let Span::Arc { center, to, ccw } = span {
            let radius = at.distance(center);
            let radial = |p: Point2| Dir2::new(p - center).expect("an arc's ends are off its centre");
            let along = angle::steps(radial(at), radial(to), ccw);
            out.extend(along.into_iter().map(|d| center + d.vec() * radius));
        } else if let Span::Free { way, to } = span {
            // At most one point to a degree.
            out.extend(Free::through(at, way, to).chords(RESOLUTION));
        }
        at = span.to();
        out.push(at);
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
        let Node { at, r, .. } = nodes[0];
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

    fn drawn(pressure: Pressure, samples: Vec<Sample>) -> Stroke {
        Stroke {
            pressure,
            scale: 1.0,
            samples,
            guide: Default::default(),
            turns: Vec::new(),
            edge_ink: None,
            stabilization: None,
            began: None,
            kept: Vec::new(),
        }
    }

    fn line(n: usize, pressure: Pressure) -> Stroke {
        let samples = (0..n)
            .map(|i| Sample {
                at: Point2::new(i as f64 * 4.0, 0.0),
                pressure: 0.5,
                tilt_deg: 0.0,
                toward_deg: 0.0,
                t_ms: i as f64 * 8.0,
            })
            .collect();
        drawn(pressure, samples)
    }

    #[test]
    fn stabilization_reduces_tremor_across_event_rates_and_keeps_raw_input() {
        for rate in [60.0, 120.0, 240.0] {
            let samples: Vec<_> = (0..=rate as usize)
                .map(|i| {
                    let t = i as f64 / rate;
                    let tremor = (std::f64::consts::TAU * 7.0 * t).sin() * 0.85;
                    Sample {
                        at: Point2::new(45.0 * t, tremor),
                        pressure: 0.5,
                        tilt_deg: 0.0,
                        t_ms: t * 1000.0,
                        toward_deg: 0.0,
                    }
                })
                .collect();
            let measure = |strength| {
                let mut tracer =
                    Tracer::new(Medium::Pencil, Size::default(), Pressure::Device, 1.0).stabilized(Some(strength));
                for s in &samples {
                    tracer.push(*s);
                }
                let live = tracer.live();
                let nodes = tracer.finish();
                assert_eq!(nodes.len(), samples.len());
                assert_eq!(nodes.first().unwrap().at, samples.first().unwrap().at);
                assert_eq!(nodes.last().unwrap().at, samples.last().unwrap().at);
                let mut squares = 0.0;
                let mut count = 0;
                for (n, s) in live.iter().zip(&samples) {
                    assert!(n.at.distance(s.at) <= 6.0 * f64::from(strength) / 100.0 + 1e-12);
                    if strength == 0 {
                        assert_eq!(n.at, s.at);
                    }
                    if s.t_ms > 200.0 {
                        squares += n.at.y * n.at.y;
                        count += 1;
                    }
                }
                (squares / f64::from(count)).sqrt()
            };
            let (raw, light, strong) = (measure(0), measure(25), measure(100));
            assert!(light < raw && strong < 0.55 * raw && strong < light);
            eprintln!("{rate} Hz, raw {raw:.3} px RMS, 25% {light:.3}, 100% {strong:.3}");
        }
    }

    #[test]
    fn fast_motion_and_a_corner_stay_within_the_assisted_lag_bound() {
        let mut tracer = Tracer::new(Medium::Pencil, Size::default(), Pressure::Device, 1.0).stabilized(Some(100));
        for i in 0..=16 {
            let progress = f64::from(i) * 10.0;
            let at = Point2::new(progress.min(80.0), (progress - 80.0).max(0.0));
            tracer.push(Sample { at, pressure: 0.5, tilt_deg: 0.0, t_ms: f64::from(i) * 8.0, toward_deg: 0.0 });
            assert!(tracer.live().last().unwrap().at.distance(at) <= 6.0 + 1e-12);
        }
        let nodes = tracer.finish();
        assert_eq!(nodes.last().unwrap().at, Point2::new(80.0, 80.0));
        assert!(nodes.iter().all(|n| n.at.x <= 80.0 + 1e-12 && n.at.y >= 0.0));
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

    /// Its width says how hard it was pressed, so the paint is as wide as the stroke says.
    #[test]
    fn soft_hair_comes_down_and_lifts_by_degrees_without_pressure() {
        let spec = media::of(Medium::Hair).spec;
        let ends = |pressure| {
            let nodes = trace(Medium::Hair, Size::MEDIUM, &line(30, pressure));
            for n in &nodes {
                assert!((2.0 * n.r - spec.width * spec.factor(n.press)).abs() < 1e-9, "{n:?}");
            }
            [0, nodes.len() / 2, nodes.len() - 1].map(|i| nodes[i].press)
        };
        let [first, middle, last] = ends(Pressure::Simulated);
        assert!(first * 3.0 < middle && last * 3.0 < middle, "{first} {middle} {last}");
        // A pen says it itself.
        let given = line(30, Pressure::Device).samples;
        let [first, _, last] = ends(Pressure::Device);
        assert_eq!([first, last], [given[0].pressure, given[29].pressure]);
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
                    toward_deg: 0.0,
                    t_ms: 1000.0 * t,
                }
            })
            .collect();
        drawn(pressure, samples)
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
