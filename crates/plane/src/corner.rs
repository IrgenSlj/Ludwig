//! Fillet and chamfer the corner selected by two finite line or arc picks.

mod offset;

use crate::curve::{Arc, Curve, Refusal, Seg, in_space};
use crate::cut;
use crate::hit::{Hit, hits};
use ludwig_math::tol::{EXTENT, Tol};
use ludwig_math::vec::{Dir2, Point2};
use offset::Offsets;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pick {
    pub curve: Curve,
    /// Witness on the side to keep. It is projected onto the span.
    pub near: Point2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    InvalidValue,
    InvalidPick,
    NoCorner,
    Ambiguous,
    Overlap,
    SetbackTooLong,
    NoFillet,
    Refused(Refusal),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Side {
    pub contact: Point2,
    /// Remaining portion, directed from contact toward the kept end. `None` if consumed.
    pub kept: Option<Curve>,
    /// Whether the original span's start is the kept end.
    pub keeps_start: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Corner {
    pub sides: [Side; 2],
    /// From the first contact to the second. A sharp corner has no bridge.
    pub bridge: Option<Curve>,
    /// Applied fillet radius. Zero for a sharp corner or a chamfer.
    pub radius: f64,
}

#[derive(Clone, Copy)]
struct Edge {
    curve: Curve,
    at: f64,
    keeps_start: bool,
}

impl Edge {
    fn end(self) -> Point2 {
        self.curve.at(if self.keeps_start { 0.0 } else { 1.0 })
    }

    fn direction(self, t: f64) -> Dir2 {
        let d = self.curve.tangent(t);
        if self.keeps_start { -d } else { d }
    }

    fn forward(self, t: f64) -> f64 {
        self.curve.between(self.at, t) * if self.keeps_start { -1.0 } else { 1.0 }
    }

    fn retain(self, mut contact: Point2, tol: Tol) -> Result<Side, Fault> {
        let end = self.end();
        let kept = if end.distance(contact) <= tol.mm() {
            contact = end;
            None
        } else {
            Some(
                match self.curve {
                    Curve::Seg(_) => Seg::new(contact, end, tol).map(Curve::Seg),
                    Curve::Arc(arc) => {
                        Arc::new(arc.center(), contact, end, arc.ccw() != self.keeps_start, tol).map(Curve::Arc)
                    }
                    Curve::Free(free) => {
                        let (t, _) = free.nearest(contact);
                        let kept = if self.keeps_start {
                            free.piece([0.0, t], end, contact).reversed()
                        } else {
                            free.piece([t, 1.0], contact, end)
                        };
                        Ok(kept.into())
                    }
                    Curve::Circle(_) => unreachable!("a corner uses finite spans"),
                }
                .map_err(Fault::Refused)?,
            )
        };
        Ok(Side { contact, kept, keeps_start: self.keeps_start })
    }
}

/// A straight bridge, with each setback measured in mm along its picked side from the intersection.
pub fn chamfer(picks: [Pick; 2], setbacks: [f64; 2], tol: Tol) -> Result<Corner, Fault> {
    if setbacks.iter().any(|d| !d.is_finite() || *d < 0.0) {
        return Err(Fault::InvalidValue);
    }
    ordered(picks, setbacks, |picks, setbacks| {
        let (at, edges) = corner(picks, tol)?;
        let contact = |edge: Edge, distance| {
            let sign = if edge.keeps_start { -1.0 } else { 1.0 };
            let available = edge.forward(if edge.keeps_start { 0.0 } else { 1.0 });
            if distance > available + tol.mm() {
                return Err(Fault::SetbackTooLong);
            }
            edge.retain(
                if distance == 0.0 { at } else { edge.curve.at(edge.curve.onward(edge.at, sign * distance)) },
                tol,
            )
        };
        let sides = [contact(edges[0], setbacks[0])?, contact(edges[1], setbacks[1])?];
        let bridge = if setbacks == [0.0; 2] {
            None
        } else {
            Some(Seg::new(sides[0].contact, sides[1].contact, tol).map(Curve::Seg).map_err(Fault::Refused)?)
        };
        Ok(Corner { sides, bridge, radius: 0.0 })
    })
}

/// A tangent bridge in the picked wedge. An oversized radius stops at the last feasible
/// radius of the local branch, and zero keeps a sharp intersection.
pub fn fillet(picks: [Pick; 2], radius: f64, tol: Tol) -> Result<Corner, Fault> {
    if !radius.is_finite() || radius < 0.0 {
        return Err(Fault::InvalidValue);
    }
    if radius == 0.0 {
        return chamfer(picks, [0.0; 2], tol);
    }
    ordered(picks, [(); 2], |picks, _| {
        let (at, edges) = corner(picks, tol)?;
        if edges.iter().any(|e| matches!(e.curve, Curve::Free(_))) {
            return Err(Fault::NoFillet);
        }
        let [a, b] = edges.map(|e| e.direction(e.at));
        let turn = a.vec().cross(b.vec());
        let offsets = Offsets::new(at, edges, turn, tol)?;
        let ceiling = radius.min(2.0 * EXTENT * std::f64::consts::SQRT_2);
        let mut hi = ceiling;
        // A branch changes feasibility only at a contact crossing a side end or at an offset singularity.
        // Work from the sharp corner so a different solution on the same pair of carriers cannot take over.
        let mut last = 0.0;
        for next in offsets.limits().into_iter().take_while(|r| *r < ceiling).chain(std::iter::once(ceiling)) {
            if next > last && offsets.contacts(last + (next - last) * 0.5, tol).is_none() {
                hi = last;
                break;
            }
            last = next;
        }
        let build = |r| bridge(edges, &offsets, r, turn < 0.0, tol);
        if let Ok(result) = build(hi) {
            return Ok(result);
        }
        // Model-space limits can also clip the connector. Keep the resolved lower side of the bracket.
        let mut low = 0.0;
        let mut best = None;
        for _ in 0..64 {
            let middle = low + (hi - low) * 0.5;
            if middle == low || middle == hi {
                break;
            }
            match build(middle) {
                Ok(result) => {
                    low = middle;
                    best = Some(result);
                }
                Err(Fault::Refused(Refusal::Degenerate)) if middle <= tol.mm() => low = middle,
                Err(_) => hi = middle,
            }
        }
        best.ok_or(Fault::NoFillet)
    })
}

fn bridge(edges: [Edge; 2], offsets: &Offsets, radius: f64, ccw: bool, tol: Tol) -> Result<Corner, Fault> {
    let (center, [a, b]) = offsets.contacts(radius, tol).ok_or(Fault::NoFillet)?;
    let sides = [edges[0].retain(a, tol)?, edges[1].retain(b, tol)?];
    let [a, b] = sides.map(|side| side.contact);
    if [a, b].iter().any(|&p| (p.distance(center) - radius).abs() > tol.mm()) {
        return Err(Fault::NoFillet);
    }
    let arc = Arc::new(center, a, b, ccw, tol).map_err(Fault::Refused)?;
    Ok(Corner { sides, bridge: Some(arc.into()), radius })
}

fn ordered<T: Copy>(
    mut picks: [Pick; 2],
    mut values: [T; 2],
    solve: impl FnOnce([Pick; 2], [T; 2]) -> Result<Corner, Fault>,
) -> Result<Corner, Fault> {
    let key = |p: Pick| [p.near, p.curve.at(0.0), p.curve.at(1.0), p.curve.at(0.5)];
    let reverse = key(picks[0])
        .into_iter()
        .zip(key(picks[1]))
        .map(|(a, b)| a.x.total_cmp(&b.x).then_with(|| a.y.total_cmp(&b.y)))
        .find(|order| !order.is_eq())
        .is_some_and(|order| order.is_gt());
    if reverse {
        picks.swap(0, 1);
        values.swap(0, 1);
    }
    let mut result = solve(picks, values)?;
    if reverse {
        result.sides.swap(0, 1);
        result.bridge = result.bridge.map(|c| c.reversed());
    }
    Ok(result)
}

fn corner(picks: [Pick; 2], tol: Tol) -> Result<(Point2, [Edge; 2]), Fault> {
    let [a, b] = picks.map(|p| p.curve);
    if picks.iter().any(|p| p.curve.ends().is_none() || !in_space(p.near)) {
        return Err(Fault::InvalidPick);
    }
    let [a, b] = if hits(&a, &b, tol).is_empty() { cut::meeting([a, b], tol).ok_or(Fault::NoCorner)? } else { [a, b] };
    let [Some((u, _)), Some((v, _))] = [a.nearest(picks[0].near), b.nearest(picks[1].near)] else {
        return Err(Fault::InvalidPick);
    };
    let mut nearest = None;
    let mut distance = f64::INFINITY;
    let mut runner_up = f64::INFINITY;
    for hit in hits(&a, &b, tol) {
        let (at, ta, tb) = match hit {
            Hit::Cross { at, t1, t2 } | Hit::Touch { at, t1, t2 } => (at, t1, t2),
            Hit::Overlap { .. } => return Err(Fault::Overlap),
        };
        let score = (ta - u).abs() * a.length() + (tb - v).abs() * b.length();
        if score < distance {
            runner_up = distance;
            distance = score;
            nearest = Some((at, ta, tb));
        } else {
            runner_up = runner_up.min(score);
        }
    }
    let (at, ta, tb) = nearest.ok_or(Fault::NoCorner)?;
    if runner_up - distance <= tol.mm() {
        return Err(Fault::Ambiguous);
    }
    let edge = |curve: Curve, at: f64, pick: f64| {
        if (at - pick).abs() * curve.length() <= tol.mm() {
            return Err(Fault::InvalidPick);
        }
        Ok(Edge { curve, at, keeps_start: pick < at })
    };
    Ok((at, [edge(a, ta, u)?, edge(b, tb, v)?]))
}
