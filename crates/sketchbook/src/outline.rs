//! From raw samples to a stroke's shape: a smoothed centreline with a radius at each node, and the closed outline
//! the client fills.
//!
//! Smoothing is causal (each node pulls toward the new sample from the previous node), so a node never changes once
//! the next one exists: while drawing, everything before [`Tracer::frozen`] is final and only the tail is redrawn.
//! The live tip runs to the raw pen position, so the line never lags behind the nib.

use crate::V2;
use crate::model::{Line, Medium, Pressure, Sample, Size, Stroke};
use crate::v2::Within;

/// Samples closer than this to the last kept one (screen pixels) are skipped.
const MIN_STEP_PX: f64 = 0.6;
/// The thinnest radius drawn (screen pixels).
const MIN_RADIUS_PX: f64 = 0.15;
/// Nodes over which a stroke without real pressure tapers in and out.
const TAPER_NODES: usize = 5;
/// cos and sin of π/8: caps are drawn in eight steps of 22.5° without trigonometry.
const COS_STEP: f64 = 0.923_879_532_511_286_7;
const SIN_STEP: f64 = 0.382_683_432_365_089_8;

/// How a medium turns input into width. Widths are screen pixels at size [`Size::Medium`].
#[derive(Clone, Copy, Debug)]
pub struct Spec {
    pub width: f64,
    /// How far each node moves toward the new sample (1 = no smoothing).
    pub follow: f64,
    /// Width factor at zero pressure and the added factor at full pressure: `lo + span · p^power`.
    pub lo: f64,
    pub span: f64,
    pub power: f64,
    /// Tilting the pen past 25° widens the line (pencils).
    pub tilt_widens: bool,
    /// Fast strokes thin the line (brush).
    pub speed_thins: bool,
}

impl Spec {
    pub fn of(m: Medium) -> Spec {
        let pencil =
            Spec { width: 3.0, follow: 0.75, lo: 0.3, span: 0.9, power: 1.0, tilt_widens: true, speed_thins: false };
        match m {
            Medium::Graphite => pencil,
            Medium::Ochre | Medium::RedPencil => Spec { width: 2.8, ..pencil },
            Medium::Fineliner => Spec { width: 1.5, follow: 0.5, lo: 0.85, span: 0.3, tilt_widens: false, ..pencil },
            Medium::Brush => Spec {
                width: 11.0,
                follow: 0.4,
                lo: 0.05,
                span: 1.15,
                power: 1.6,
                tilt_widens: false,
                speed_thins: true,
            },
            Medium::BluePen => Spec { width: 1.6, follow: 0.55, lo: 0.6, span: 0.6, tilt_widens: false, ..pencil },
            Medium::Marker => Spec { width: 20.0, follow: 0.5, lo: 0.92, span: 0.08, tilt_widens: false, ..pencil },
        }
    }

    fn factor(&self, p: f64) -> f64 {
        // p^power for the brush's 1.6 without powf: interpolate between p and p² (exact at 0, 1 and power 1 or 2).
        let curved = if self.power == 1.0 { p } else { p + (p * p - p) * (self.power - 1.0) };
        self.lo + self.span * curved
    }
}

/// A centreline node: position and half-width, sheet units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Node {
    pub at: V2,
    pub r: f64,
}

/// Builds a centreline as samples arrive.
#[derive(Clone, Debug)]
pub struct Tracer {
    spec: Spec,
    size: f64,
    scale: f64,
    device: bool,
    nodes: Vec<Node>,
    last: Option<Sample>,
    tip: Option<Sample>,
    pressure: f64,
    speed: f64,
}

impl Tracer {
    pub fn new(medium: Medium, size: Size, pressure: Pressure, scale: f64) -> Self {
        Self {
            spec: Spec::of(medium),
            size: size.factor(),
            scale,
            device: pressure == Pressure::Device,
            nodes: Vec::new(),
            last: None,
            tip: None,
            pressure: 0.5,
            speed: 1.0,
        }
    }

    pub fn push(&mut self, s: Sample) {
        self.tip = Some(s);
        let (step, dt) = match self.last {
            Some(l) => (l.at.dist(s.at) / self.scale, (s.t_ms - l.t_ms).max(1.0)),
            None => (0.0, 1.0),
        };
        if self.last.is_some() && step < MIN_STEP_PX {
            return;
        }
        let v = step / dt; // screen px per ms
        self.pressure = if self.device {
            s.pressure.within(0.0, 1.0)
        } else {
            // Slow and deliberate reads as pressing harder.
            let target = 0.75 - 0.35 * (v / 3.0).min(1.0);
            self.pressure * 0.7 + target * 0.3
        };
        if self.spec.speed_thins {
            self.speed = self.speed * 0.75 + (1.2 - v * 0.2).within(0.5, 1.15) * 0.25;
        }
        let at = match self.nodes.last() {
            Some(prev) => prev.at.lerp(s.at, self.spec.follow),
            None => s.at,
        };
        let mut w = self.spec.width * self.size * self.spec.factor(self.pressure);
        if self.spec.speed_thins {
            w *= self.speed;
        }
        if self.spec.tilt_widens && self.device && s.tilt_deg > 25.0 {
            w *= 1.0 + ((s.tilt_deg - 25.0) / 45.0).min(1.0) * 1.6;
        }
        if !self.device {
            w *= ((self.nodes.len() + 1) as f64 / TAPER_NODES as f64).min(1.0);
        }
        let r = (w / 2.0).max(MIN_RADIUS_PX) * self.scale;
        self.nodes.push(Node { at, r });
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

    /// The finished centreline; without real pressure the last nodes taper out.
    pub fn finish(self) -> Vec<Node> {
        let mut out = self.live();
        if !self.device {
            let n = out.len();
            for (i, node) in out.iter_mut().rev().take(TAPER_NODES).enumerate() {
                node.r = (node.r * (i + 1) as f64 / (TAPER_NODES + 1) as f64).max(MIN_RADIUS_PX * self.scale);
            }
            debug_assert_eq!(out.len(), n);
        }
        out
    }
}

/// The finished centreline of a stored stroke, before its item's placement.
pub fn trace(medium: Medium, size: Size, stroke: &Stroke) -> Vec<Node> {
    let mut t = Tracer::new(medium, size, stroke.pressure, stroke.scale);
    for s in &stroke.samples {
        t.push(*s);
    }
    t.finish()
}

/// The centreline of a straight line item: its vertices (the first again at the end when closed), each at the
/// medium's width at half pressure, before its item's placement.
pub fn line_nodes(medium: Medium, size: Size, line: &Line) -> Vec<Node> {
    let spec = Spec::of(medium);
    let r = (spec.width * size.factor() * spec.factor(0.5) / 2.0).max(MIN_RADIUS_PX) * line.scale;
    let close = line.closed.then(|| line.vertices.first()).flatten();
    line.vertices.iter().chain(close).map(|&at| Node { at, r }).collect()
}

fn turn_cw(v: V2) -> V2 {
    V2::new(v.x * COS_STEP + v.y * SIN_STEP, -v.x * SIN_STEP + v.y * COS_STEP)
}

/// The closed outline around a centreline: left side, round end cap, right side back, round start cap. Fill it with
/// the non-zero rule (sharp turns make the inner side overlap itself).
pub fn outline(nodes: &[Node]) -> Vec<V2> {
    let n = nodes.len();
    if n == 0 {
        return Vec::new();
    }
    if n == 1 {
        let Node { at, r } = nodes[0];
        let mut u = V2::new(0.0, r);
        return (0..16)
            .map(|_| {
                let p = at.plus(u);
                u = turn_cw(u);
                p
            })
            .collect();
    }
    let mut normals = Vec::with_capacity(n);
    let mut last = V2::new(0.0, 1.0);
    for i in 0..n {
        let d = nodes[(i + 1).min(n - 1)].at.minus(nodes[i.saturating_sub(1)].at);
        let len = d.len();
        if len > 0.0 {
            last = d.scale(1.0 / len).perp();
        }
        normals.push(last);
    }
    let mut out = Vec::with_capacity(2 * n + 16);
    out.extend(nodes.iter().zip(&normals).map(|(k, m)| k.at.plus(m.scale(k.r))));
    // End cap: from the left offset, clockwise through the forward direction to the right offset.
    let mut u = normals[n - 1].scale(nodes[n - 1].r);
    for _ in 0..7 {
        u = turn_cw(u);
        out.push(nodes[n - 1].at.plus(u));
    }
    out.extend(nodes.iter().zip(&normals).rev().map(|(k, m)| k.at.minus(m.scale(k.r))));
    let mut u = normals[0].scale(-nodes[0].r);
    for _ in 0..7 {
        u = turn_cw(u);
        out.push(nodes[0].at.plus(u));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(n: usize, pressure: Pressure) -> Stroke {
        let samples = (0..n)
            .map(|i| Sample { at: V2::new(i as f64 * 4.0, 0.0), pressure: 0.5, tilt_deg: 0.0, t_ms: i as f64 * 8.0 })
            .collect();
        Stroke { pressure, scale: 1.0, samples, guide: Default::default() }
    }

    #[test]
    fn straight_pen_line_is_a_capsule() {
        let nodes = trace(Medium::Fineliner, Size::Medium, &line(30, Pressure::Device));
        let r = Spec::of(Medium::Fineliner).factor(0.5) * 1.5 / 2.0;
        assert!(nodes.iter().all(|k| (k.r - r).abs() < 1e-12));
        let (a, b) = (nodes[0].at, nodes[nodes.len() - 1].at);
        for p in outline(&nodes) {
            let t = (p.minus(a).dot(b.minus(a)) / b.minus(a).dot(b.minus(a))).within(0.0, 1.0);
            assert!((p.dist(a.lerp(b, t)) - r).abs() < 1e-9, "{p:?}");
        }
    }

    #[test]
    fn line_reaches_the_pen_and_tapers_without_pressure() {
        let s = line(30, Pressure::Simulated);
        let nodes = trace(Medium::Graphite, Size::Medium, &s);
        assert_eq!(nodes.last().unwrap().at, s.samples.last().unwrap().at);
        let mid = nodes[nodes.len() / 2].r;
        assert!(nodes[0].r < mid / 2.0 && nodes.last().unwrap().r < mid / 2.0);
    }

    #[test]
    fn frozen_nodes_do_not_change() {
        let s = line(40, Pressure::Device);
        let mut t = Tracer::new(Medium::Brush, Size::Bold, Pressure::Device, 1.0);
        let mut seen: Vec<Node> = Vec::new();
        for x in s.samples {
            t.push(x);
            let live = t.live();
            assert_eq!(&live[..t.frozen().min(seen.len())], &seen[..t.frozen().min(seen.len())]);
            seen = live;
        }
    }

    #[test]
    fn dot_is_a_disc() {
        let nodes = trace(Medium::Marker, Size::Medium, &line(1, Pressure::Device));
        assert_eq!(nodes.len(), 1);
        assert_eq!(outline(&nodes).len(), 16);
    }
}
