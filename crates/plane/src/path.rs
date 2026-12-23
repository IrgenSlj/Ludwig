//! Paths: segments, arcs and free curves end to end, the body of a drawn line or polyline.
//!
//! A path is made from its start and its spans, each span running from where the one before it ends. Every span is
//! checked as a curve then, and a refused one is named by its index. The curves share their ends bit for bit: a
//! span's start is the stored end of the span before it. A path is closed when its last span ends at its start.
//! Its data form, the start and the spans, is what a file keeps, and [`Path::spans`] gives it back unchanged.

use crate::curve::{Arc, Circle, Curve, Free, Refusal, Seg, Way};
use ludwig_math::area;
use ludwig_math::tol::Tol;
use ludwig_math::vec::{Point2, Vec2};
use std::f64::consts::TAU;

/// One piece of a path, from where the path has got to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Span {
    /// A straight segment to `to`.
    Line { to: Point2 },
    /// A circular arc about `center` to `to`, counter-clockwise or clockwise; its radius is the distance from the
    /// centre to where it starts.
    Arc { center: Point2, to: Point2, ccw: bool },
    /// A piece of an ellipse or a cubic to `to`.
    Free { way: Way, to: Point2 },
}

impl Span {
    /// The span a curve with ends is, from where it starts.
    pub fn of(c: &Curve) -> Span {
        match c {
            Curve::Arc(a) => Span::Arc { center: a.center(), to: a.end(), ccw: a.ccw() },
            Curve::Free(f) => Span::Free { way: f.way(), to: f.end() },
            _ => Span::Line { to: ends(c).1 },
        }
    }

    /// Where the span ends.
    pub fn to(&self) -> Point2 {
        match *self {
            Span::Line { to } | Span::Arc { to, .. } | Span::Free { to, .. } => to,
        }
    }
}

/// Why a path cannot be made: the index of the span refused, and why its curve was. A path without a span is
/// refused at span 0 as degenerate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Refused {
    pub span: usize,
    pub why: Refusal,
}

/// Segments, arcs and free curves end to end; at least one.
#[derive(Clone, Debug, PartialEq)]
pub struct Path {
    curves: Vec<Curve>,
    circle: Option<Circle>,
}

/// A path's curve's ends: a path holds no circle.
fn ends(c: &Curve) -> (Point2, Point2) {
    c.ends().expect("a path's curves have ends")
}

impl Path {
    pub fn new(start: Point2, spans: &[Span], tol: Tol) -> Result<Path, Refused> {
        if spans.is_empty() {
            return Err(Refused { span: 0, why: Refusal::Degenerate });
        }
        let mut at = start;
        let mut curves = Vec::with_capacity(spans.len());
        for (span, s) in spans.iter().enumerate() {
            let curve = match *s {
                Span::Line { to } => Seg::new(at, to, tol).map(Curve::Seg),
                Span::Arc { center, to, ccw } => Arc::new(center, at, to, ccw, tol).map(Curve::Arc),
                Span::Free { way, to } => Free::new(at, way, to, tol).map(Curve::Free),
            };
            curves.push(curve.map_err(|why| Refused { span, why })?);
            at = s.to();
        }
        Ok(Path { curves, circle: None })
    }

    /// A full circle, with two semicircles for consumers of the path's spans.
    pub fn from_circle(circle: Circle, tol: Tol) -> Result<Self, Refused> {
        let center = circle.center();
        let across = Vec2::new(circle.radius(), 0.0);
        let (east, west) = (center + across, center - across);
        let mut path = Self::new(
            east,
            &[Span::Arc { center, to: west, ccw: true }, Span::Arc { center, to: east, ccw: true }],
            tol,
        )?;
        path.circle = Some(circle);
        Ok(path)
    }

    /// The authored circle, if any. Paths authored as arcs keep their own span identities.
    pub fn circle(&self) -> Option<Circle> {
        self.circle
    }

    /// The whole ellipse, if the path is one and nothing else: once round from its start.
    pub fn ellipse(&self) -> Option<Free> {
        let Curve::Free(first) = self.curves[0] else { return None };
        let mut sweep = 0.0;
        for c in &self.curves {
            let Curve::Free(f) = c else { return None };
            if f.way() != first.way() {
                return None;
            }
            sweep += f.sweep();
        }
        let start = first.start();
        let round = matches!(first.way(), Way::Ellipse { .. }) && self.closed() && (sweep.abs() - TAU).abs() < 1e-6;
        round.then(|| Free::stored(start, first.way(), start, first.from(), TAU.copysign(sweep)))
    }

    pub fn start(&self) -> Point2 {
        ends(&self.curves[0]).0
    }

    pub fn end(&self) -> Point2 {
        ends(&self.curves[self.curves.len() - 1]).1
    }

    /// Whether the last span ends at the start.
    pub fn closed(&self) -> bool {
        self.start() == self.end()
    }

    /// Whether `p` lies inside, as the path winds round it. `p` must lie farther than rounding from the path; an open
    /// path holds nothing.
    pub fn holds(&self, p: Point2) -> bool {
        let points: Vec<Point2> = self.curves.iter().map(|c| ends(c).0).collect();
        let bow = |c: &Curve| match c {
            Curve::Arc(a) => area::Span::Arc { center: a.center(), ccw: a.ccw() },
            Curve::Free(f) => area::Span::Free { way: f.way() },
            _ => area::Span::Line,
        };
        self.closed() && area::loop_winding(&points, &self.curves.iter().map(bow).collect::<Vec<_>>(), p) != 0
    }

    /// The spans as curves, in order; each starts where the one before it ends.
    pub fn curves(&self) -> &[Curve] {
        &self.curves
    }

    /// The spans the path was made from, after its start.
    pub fn spans(&self) -> impl Iterator<Item = Span> + '_ {
        self.curves.iter().map(Span::of)
    }
}
