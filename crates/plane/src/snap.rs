//! Snap: the exact point a pick means.
//!
//! Given the cursor, an aperture in model mm (the host converts pixels), the curves with the host's keys and the
//! kinds turned on, [`snap`] returns the best target: the first kind in [`Kind`]'s order that has a target inside the
//! aperture, and of its targets the one nearest the cursor (on a tie, the first found, in the order the curves came).
//! Every target is computed from the curves in closed form, never read from a display, and lies on its curves.
//!
//! A snap keeps its construction ([`On`]): which curves and which of their points. [`On::locate`] finds the point
//! again from the curves, bit for bit while they are unchanged, and follows them when they move. The same
//! construction is how an agent names a point without a cursor: "where A meets B" is `On::Intersection`.
//!
//! Tracking adds [`Guide`]s, the host's lines from the last point and through points the cursor rested on: a point
//! where guides cross each other or a curve ranks after the targets on curves, and a point along a guide after the
//! nearest point of a curve.

use crate::curve::{Curve, Free, Way};
use crate::guide::{Guide, cross, meets};
use crate::hit::{Hit, hits};
use ludwig_math::sorted::sort_by;
use ludwig_math::tol::Tol;
use ludwig_math::vec::{Dir2, Point2, Vec2};

/// What a snap lands on, in priority order: an earlier kind with a target inside the aperture beats any later one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// The start or end of a segment or arc.
    End,
    /// Where two curves cross or touch.
    Intersection,
    /// The point halfway along a segment or arc.
    Middle,
    /// The centre of an arc or circle.
    Centre,
    /// An arc's or circle's point due east, north, west or south of its centre, or an end of an ellipse's axis.
    Quadrant,
    /// The foot of the perpendicular from the last point.
    Perpendicular,
    /// Where a line from the last point touches an arc or circle.
    Tangent,
    /// Where two guides cross, or a guide meets a curve.
    Track,
    /// The point of a curve nearest the cursor.
    Nearest,
    /// The point of a guide nearest the cursor.
    Along,
    /// The nearest node of the grid.
    Grid,
}

impl Kind {
    /// Every kind, in priority order.
    pub const ALL: [Kind; 11] = [
        Kind::End,
        Kind::Intersection,
        Kind::Middle,
        Kind::Centre,
        Kind::Quadrant,
        Kind::Perpendicular,
        Kind::Tangent,
        Kind::Track,
        Kind::Nearest,
        Kind::Along,
        Kind::Grid,
    ];
}

/// A set of kinds: the ones turned on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Kinds(u16);

impl Kinds {
    pub const NONE: Kinds = Kinds(0);
    pub const ALL: Kinds = Kinds((1 << Kind::ALL.len()) - 1);

    /// One kind alone: a one-shot override for the next pick. With no target for it, the host refuses the pick
    /// rather than taking the cursor.
    pub fn only(kind: Kind) -> Kinds {
        Kinds::NONE.with(kind)
    }

    pub fn with(self, kind: Kind) -> Kinds {
        Kinds(self.0 | 1 << kind as u16)
    }

    pub fn without(self, kind: Kind) -> Kinds {
        Kinds(self.0 & !(1 << kind as u16))
    }

    pub fn has(self, kind: Kind) -> bool {
        self.0 & 1 << kind as u16 != 0
    }
}

/// A square grid: nodes at `origin` plus whole steps along x and y.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    pub origin: Point2,
    pub step: f64,
}

impl Grid {
    /// The node at whole steps `i` along x and `j` along y.
    pub fn node(&self, i: i64, j: i64) -> Point2 {
        Point2::new(self.origin.x + i as f64 * self.step, self.origin.y + j as f64 * self.step)
    }
}

/// What the host asks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ask<'g> {
    pub cursor: Point2,
    /// How far from the cursor a target may lie, in model mm.
    pub aperture: f64,
    pub kinds: Kinds,
    /// The last point picked, for perpendicular and tangent.
    pub last: Option<Point2>,
    pub grid: Option<Grid>,
    /// The tracking guides, for track and along.
    pub guides: &'g [Guide],
    /// The tolerance a target is on its curve within.
    pub tol: Tol,
}

/// How a snapped point is made from the curves, with the host's keys for them. Where a construction has more than
/// one point (two crossings, two tangents), the parameter picks the one meant: the nearest to it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum On<K> {
    /// `t` is 0 (start) or 1 (end).
    End {
        curve: K,
        t: f64,
    },
    /// `t1` on `a`, `t2` on `b`.
    Intersection {
        a: K,
        b: K,
        t1: f64,
        t2: f64,
    },
    Middle {
        curve: K,
    },
    Centre {
        curve: K,
    },
    /// 0 east, 1 north, 2 west, 3 south of the centre; on an ellipse the ends of its axes, from the long one's.
    Quadrant {
        curve: K,
        quarter: u8,
    },
    Perpendicular {
        curve: K,
        from: Point2,
        t: f64,
    },
    Tangent {
        curve: K,
        from: Point2,
        t: f64,
    },
    /// Two guides' crossing.
    Guides {
        a: Guide,
        b: Guide,
    },
    /// Where a guide meets a curve, at `t` on the curve.
    GuideCurve {
        guide: Guide,
        curve: K,
        t: f64,
    },
    Nearest {
        curve: K,
        t: f64,
    },
    /// `d` along the guide from its point.
    Along {
        guide: Guide,
        d: f64,
    },
    Grid {
        i: i64,
        j: i64,
    },
}

/// A snapped point and how it is made.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Snap<K> {
    pub at: Point2,
    pub on: On<K>,
}

impl<K> Snap<K> {
    pub fn kind(&self) -> Kind {
        self.on.kind()
    }
}

impl<K> On<K> {
    pub fn kind(&self) -> Kind {
        match self {
            On::End { .. } => Kind::End,
            On::Intersection { .. } => Kind::Intersection,
            On::Middle { .. } => Kind::Middle,
            On::Centre { .. } => Kind::Centre,
            On::Quadrant { .. } => Kind::Quadrant,
            On::Perpendicular { .. } => Kind::Perpendicular,
            On::Tangent { .. } => Kind::Tangent,
            On::Guides { .. } | On::GuideCurve { .. } => Kind::Track,
            On::Nearest { .. } => Kind::Nearest,
            On::Along { .. } => Kind::Along,
            On::Grid { .. } => Kind::Grid,
        }
    }
}

impl<K> On<K> {
    /// The same construction with each curve's key mapped: a host keeps its own names for the curves (an item and a
    /// span) and maps them back to the keys it snaps over.
    pub fn map<L>(&self, mut f: impl FnMut(&K) -> L) -> On<L> {
        match self {
            On::End { curve, t } => On::End { curve: f(curve), t: *t },
            On::Intersection { a, b, t1, t2 } => On::Intersection { a: f(a), b: f(b), t1: *t1, t2: *t2 },
            On::Middle { curve } => On::Middle { curve: f(curve) },
            On::Centre { curve } => On::Centre { curve: f(curve) },
            On::Quadrant { curve, quarter } => On::Quadrant { curve: f(curve), quarter: *quarter },
            On::Perpendicular { curve, from, t } => On::Perpendicular { curve: f(curve), from: *from, t: *t },
            On::Tangent { curve, from, t } => On::Tangent { curve: f(curve), from: *from, t: *t },
            On::Guides { a, b } => On::Guides { a: *a, b: *b },
            On::GuideCurve { guide, curve, t } => On::GuideCurve { guide: *guide, curve: f(curve), t: *t },
            On::Nearest { curve, t } => On::Nearest { curve: f(curve), t: *t },
            On::Along { guide, d } => On::Along { guide: *guide, d: *d },
            On::Grid { i, j } => On::Grid { i: *i, j: *j },
        }
    }

    /// The keys of the curves it is made from.
    pub fn curves(&self) -> Vec<&K> {
        match self {
            On::Intersection { a, b, .. } => vec![a, b],
            On::End { curve, .. }
            | On::Middle { curve }
            | On::Centre { curve }
            | On::Quadrant { curve, .. }
            | On::Perpendicular { curve, .. }
            | On::Tangent { curve, .. }
            | On::GuideCurve { curve, .. }
            | On::Nearest { curve, .. } => vec![curve],
            On::Guides { .. } | On::Along { .. } | On::Grid { .. } => Vec::new(),
        }
    }
}

impl<K: Copy> On<K> {
    /// The point this construction makes from the curves as they are now (`find` gives a key's curve); `None` when a
    /// curve is gone or no longer has such a point.
    pub fn locate<'a>(&self, find: impl Fn(K) -> Option<&'a Curve>, grid: Option<&Grid>, tol: Tol) -> Option<Point2> {
        let pick = |c: Vec<(f64, Point2)>, t: f64| {
            c.into_iter().min_by(|p, q| (p.0 - t).abs().total_cmp(&(q.0 - t).abs())).map(|(_, p)| p)
        };
        match *self {
            On::End { curve, t } => find(curve)?.ends().map(|(s, e)| if t < 0.5 { s } else { e }),
            On::Intersection { a, b, t1, .. } => pick(crossings(find(a)?, find(b)?, tol), t1),
            On::Middle { curve } => middle(find(curve)?),
            On::Centre { curve } => centre(find(curve)?),
            On::Quadrant { curve, quarter } => {
                quadrants(find(curve)?, tol).into_iter().find(|q| q.0 == quarter).map(|q| q.1)
            }
            On::Perpendicular { curve, from, t } => pick(feet(find(curve)?, from, tol), t),
            On::Tangent { curve, from, t } => pick(tangents(find(curve)?, from, tol), t),
            On::Guides { a, b } => cross(&a, &b, tol),
            On::GuideCurve { guide, curve, t } => pick(meets(&guide, find(curve)?, tol), t),
            On::Nearest { curve, t } => Some(find(curve)?.at(t)),
            On::Along { guide, d } => Some(guide.at(d)),
            On::Grid { i, j } => grid.map(|g| g.node(i, j)),
        }
    }
}

/// The best target for the cursor, or `None` when no kind turned on has one inside the aperture.
pub fn snap<'a, K: Copy + 'a>(ask: &Ask, curves: impl IntoIterator<Item = (K, &'a Curve)>) -> Option<Snap<K>> {
    let all: Vec<(K, &Curve)> = curves.into_iter().collect();
    let p = ask.cursor;
    // A target on a curve is within the aperture only if the curve is.
    let near: Vec<(K, &Curve)> = all.iter().copied().filter(|(_, c)| within(c, p, ask.aperture)).collect();
    let guides: Vec<&Guide> = ask.guides.iter().filter(|g| g.distance(p) <= ask.aperture).collect();
    for kind in Kind::ALL.into_iter().filter(|&k| ask.kinds.has(k)) {
        let mut best: Option<(f64, Snap<K>)> = None;
        let mut offer = |at: Point2, on: On<K>| {
            let d = at.distance(p);
            if d <= ask.aperture && best.as_ref().is_none_or(|b| d < b.0) {
                best = Some((d, Snap { at, on }));
            }
        };
        match kind {
            Kind::End => {
                for &(k, c) in &near {
                    if let Some((s, e)) = c.ends() {
                        offer(s, On::End { curve: k, t: 0.0 });
                        offer(e, On::End { curve: k, t: 1.0 });
                    }
                }
            }
            Kind::Intersection => {
                if let Some(hit) = intersection(ask, &near) {
                    return Some(hit);
                }
            }
            Kind::Middle => near.iter().for_each(|&(k, c)| {
                middle(c).into_iter().for_each(|m| offer(m, On::Middle { curve: k }));
            }),
            // A centre lies off its curve, so every curve is asked.
            Kind::Centre => all.iter().for_each(|&(k, c)| {
                centre(c).into_iter().for_each(|m| offer(m, On::Centre { curve: k }));
            }),
            Kind::Quadrant => near.iter().for_each(|&(k, c)| {
                quadrants(c, ask.tol).into_iter().for_each(|(quarter, q)| offer(q, On::Quadrant { curve: k, quarter }));
            }),
            Kind::Perpendicular | Kind::Tangent => {
                let Some(from) = ask.last else { continue };
                let square = kind == Kind::Perpendicular;
                for &(k, c) in &near {
                    let found = if square { feet(c, from, ask.tol) } else { tangents(c, from, ask.tol) };
                    for (t, at) in found {
                        let curve = k;
                        offer(
                            at,
                            if square { On::Perpendicular { curve, from, t } } else { On::Tangent { curve, from, t } },
                        );
                    }
                }
            }
            Kind::Track => {
                for (i, &a) in guides.iter().enumerate() {
                    for &b in &guides[i + 1..] {
                        if let Some(at) = cross(a, b, ask.tol) {
                            offer(at, On::Guides { a: *a, b: *b });
                        }
                    }
                    for &(k, c) in &near {
                        for (t, at) in meets(a, c, ask.tol) {
                            offer(at, On::GuideCurve { guide: *a, curve: k, t });
                        }
                    }
                }
            }
            Kind::Nearest => near.iter().for_each(|&(k, c)| {
                if let Some((t, at)) = c.nearest(p) {
                    offer(at, On::Nearest { curve: k, t });
                }
            }),
            Kind::Along => guides.iter().for_each(|g| {
                let d = g.along(p);
                offer(g.at(d), On::Along { guide: **g, d });
            }),
            Kind::Grid => {
                if let Some(g) = ask.grid.filter(|g| g.step > 0.0) {
                    let (i, j) = (((p.x - g.origin.x) / g.step).round(), ((p.y - g.origin.y) / g.step).round());
                    let (i, j) = (i as i64, j as i64);
                    offer(g.node(i, j), On::Grid { i, j });
                }
            }
        }
        if let Some((_, s)) = best {
            return Some(s);
        }
    }
    None
}

fn intersection<K: Copy>(ask: &Ask, near: &[(K, &Curve)]) -> Option<Snap<K>> {
    let mut bounds: Vec<_> = near.iter().enumerate().map(|(i, (_, c))| (i, c.bbox())).collect();
    // Sweep along the axis where the candidates have shorter extents.
    // Parallel lines close to the cursor need only a few pair checks.
    let spread = bounds.iter().fold([0.0, 0.0], |[x, y], (_, b)| [x + (b.max.x - b.min.x), y + (b.max.y - b.min.y)]);
    let axis = |p: Point2| if spread[0] <= spread[1] { p.x } else { p.y };
    sort_by(&mut bounds, |(_, a), (_, b)| axis(a.min).total_cmp(&axis(b.min)));
    let mut best: Option<(f64, [usize; 2], Snap<K>)> = None;
    for (pos, &(i, a)) in bounds.iter().enumerate() {
        let last = axis(a.max) + ask.tol.mm();
        for &(j, b) in &bounds[pos + 1..] {
            if axis(b.min) > last {
                break;
            }
            // Preserve the input pair order, both for hit parameters and for equal-distance snaps.
            let pair = [i.min(j), i.max(j)];
            let [(a, ca), (b, cb)] = pair.map(|k| near[k]);
            for h in hits(ca, cb, ask.tol) {
                if let Hit::Cross { at, t1, t2 } | Hit::Touch { at, t1, t2 } = h {
                    let d = at.distance(ask.cursor);
                    if d <= ask.aperture && best.as_ref().is_none_or(|s| (d, pair) < (s.0, s.1)) {
                        best = Some((d, pair, Snap { at, on: On::Intersection { a, b, t1, t2 } }));
                    }
                }
            }
        }
    }
    best.map(|(_, _, hit)| hit)
}

/// Whether the curve passes within `aperture` of `p`. An arc lies on its circle, and a free curve in its hull:
/// the distance to those rules most curves out before the exact test.
fn within(c: &Curve, p: Point2, aperture: f64) -> bool {
    if let Some((m, r)) = circle(c)
        && (p.distance(m) - r).abs() > aperture
    {
        return false;
    }
    if let Curve::Free(f) = c {
        let hull = f.hull();
        let off = |p: f64, low: f64, high: f64| (low - p).max(p - high) > aperture;
        if off(p.x, hull.min.x, hull.max.x) || off(p.y, hull.min.y, hull.max.y) {
            return false;
        }
    }
    match c.nearest(p) {
        Some((_, q)) => q.distance(p) <= aperture,
        None => circle(c).is_some_and(|(_, r)| r <= aperture), // from the centre, every point is a radius away
    }
}

fn middle(c: &Curve) -> Option<Point2> {
    c.ends().map(|_| match c {
        Curve::Free(f) => f.at(f.along(0.5 * f.length())),
        c => c.at(0.5),
    })
}

fn centre(c: &Curve) -> Option<Point2> {
    match c {
        Curve::Seg(_) => None,
        Curve::Arc(a) => Some(a.center()),
        Curve::Circle(a) => Some(a.center()),
        Curve::Free(f) => axes(f).map(|(center, _)| center),
    }
}

/// An ellipse's centre, and from there the ends of its axes, counter-clockwise from the long one's.
fn axes(free: &Free) -> Option<(Point2, [Vec2; 4])> {
    let Way::Ellipse { center, long, ratio, .. } = free.way() else { return None };
    let short = long.perp() * ratio;
    Some((center, [long, short, -long, -short]))
}

fn circle(c: &Curve) -> Option<(Point2, f64)> {
    match c {
        Curve::Seg(_) | Curve::Free(_) => None,
        Curve::Arc(a) => Some((a.center(), a.radius())),
        Curve::Circle(a) => Some((a.center(), a.radius())),
    }
}

/// The quadrant points on the curve, each with its quarter; exact, as one coordinate is the centre's.
fn quadrants(c: &Curve, tol: Tol) -> Vec<(u8, Point2)> {
    if let Curve::Free(f) = c {
        let ends = axes(f).into_iter().flat_map(|(center, arms)| arms.map(|arm| center + arm));
        return (0..4u8).zip(ends).filter(|&(_, q)| c.point_on(q, tol).is_some()).collect();
    }
    let Some((m, r)) = circle(c) else { return Vec::new() };
    let all = [(m.x + r, m.y), (m.x, m.y + r), (m.x - r, m.y), (m.x, m.y - r)];
    (0..4u8).zip(all).map(|(q, (x, y))| (q, Point2::new(x, y))).filter(|&(_, q)| c.point_on(q, tol).is_some()).collect()
}

/// The crossing and touching points of two curves, with their parameters on the first.
fn crossings(a: &Curve, b: &Curve, tol: Tol) -> Vec<(f64, Point2)> {
    hits(a, b, tol)
        .into_iter()
        .filter_map(|h| match h {
            Hit::Cross { at, t1, .. } | Hit::Touch { at, t1, .. } => Some((t1, at)),
            Hit::Overlap { .. } => None,
        })
        .collect()
}

/// The points of the curve where the line from `from` meets it at a right angle: on a segment the foot of the
/// perpendicular, inside the segment; on an arc or circle the two points on the line through the centre.
fn feet(c: &Curve, from: Point2, tol: Tol) -> Vec<(f64, Point2)> {
    let found = match c {
        Curve::Seg(s) => {
            let ab = s.b() - s.a();
            vec![s.a() + ab * ((from - s.a()).dot(ab) / ab.length_squared())]
        }
        Curve::Free(f) => return placed(f, f.square_from(from)),
        _ => {
            let Some((m, r)) = circle(c) else { return Vec::new() };
            let Some(u) = Dir2::new(from - m) else { return Vec::new() };
            vec![m + u.vec() * r, m - u.vec() * r]
        }
    };
    on_curve(c, found, tol)
}

/// The points where a line from `from`, outside the circle, touches an arc or circle. With `d` from the centre to
/// `from`, they are the centre plus `d·r²/|d|²` and plus or minus `d⊥·r·√(|d|² − r²)/|d|²`: no angle is needed.
fn tangents(c: &Curve, from: Point2, tol: Tol) -> Vec<(f64, Point2)> {
    if let Curve::Free(f) = c {
        // A line from a point of the curve touches it there, which says nothing.
        let mut found = placed(f, f.touched_from(from));
        found.retain(|(_, at)| at.distance(from) > tol.mm());
        return found;
    }
    let Some((m, r)) = circle(c) else { return Vec::new() };
    let d = from - m;
    let dd = d.length_squared();
    if d.length() - r <= tol.mm() {
        return Vec::new();
    }
    let (along, across) = (d * (r * r / dd), d.perp() * (r * (dd - r * r).sqrt() / dd));
    on_curve(c, vec![m + along + across, m + along - across], tol)
}

fn placed(free: &Free, places: Vec<f64>) -> Vec<(f64, Point2)> {
    places.into_iter().map(|t| (t, free.at(t))).collect()
}

/// The points that lie on the curve, each with its parameter there.
fn on_curve(c: &Curve, points: Vec<Point2>, tol: Tol) -> Vec<(f64, Point2)> {
    points.into_iter().filter_map(|p| c.point_on(p, tol).map(|t| (t, p))).collect()
}
