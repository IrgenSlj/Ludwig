//! Exact areas and winding of planar loops of lines, arcs and free curves.
//!
//! Floor areas, section areas and facade areas are all areas of closed
//! loops in a plane. By Green's theorem a loop's signed area is the area of
//! its polygon of vertices plus, for each arc, the signed circular segment
//! between chord and arc: `½ r² (θ − sin θ)` for a sweep `θ`, positive
//! counter-clockwise. Both parts are closed-form. The polygon part is summed
//! relative to the first vertex with compensation, so a floor far from the
//! origin keeps its digits; the segment part uses a series where `θ − sin θ`
//! would cancel. First moments follow the same split: a triangle's about its
//! centroid, a segment's about its circle's centre, `|w|² (w.y, −w.x) / 12`
//! for the chord `w`, whatever the radius or sweep.

use crate::free::{Free, Way};
use crate::num::{Sum, atan2, sin};
use crate::predicates::{Orientation, orient2d};
use crate::tol::Tol;
use crate::vec::{Dir2, Point2, Vec2};
use std::f64::consts::TAU;
use std::ops::Add;

/// How a loop goes from one vertex to the next.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Span {
    Line,
    /// A circular arc about `center`, counter-clockwise or clockwise. Equal
    /// ends make a full circle.
    Arc {
        center: Point2,
        ccw: bool,
    },
    /// A piece of an ellipse, or a cubic.
    Free {
        way: Way,
    },
}

impl Span {
    /// The same from the other end.
    pub fn reversed(self) -> Span {
        match self {
            Span::Line => Span::Line,
            Span::Arc { center, ccw } => Span::Arc { center, ccw: !ccw },
            Span::Free { way } => Span::Free { way: way.reversed() },
        }
    }
}

/// Why a loop has no area.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoopError {
    /// Fewer than one vertex, or vertex and span counts differ.
    Shape,
    /// The arc from vertex `index` has ends at different distances from its
    /// centre, beyond the tolerance; or no free curve goes between them so.
    ArcRadius {
        index: usize,
    },
    NonFinite,
}

/// Sweep angle of an arc from `a` to `b` about `c`: in `(0, 2π]` when
/// counter-clockwise, `[-2π, 0)` when clockwise.
pub fn arc_sweep(a: Point2, b: Point2, c: Point2, ccw: bool) -> f64 {
    let (u, v) = (a - c, b - c);
    let theta = atan2(u.cross(v), u.dot(v));
    match (ccw, theta) {
        (true, t) if t <= 0.0 => t + TAU,
        (false, t) if t >= 0.0 => t - TAU,
        (_, t) => t,
    }
}

/// `θ − sin θ`, without cancellation for small `θ`.
pub(crate) fn theta_minus_sin(theta: f64) -> f64 {
    if theta.abs() >= 0.5 {
        return theta - sin(theta);
    }
    // θ³/3! − θ⁵/5! + …; at |θ| < 0.5 the θ¹⁷ term is below 1e-18 relative.
    let t2 = theta * theta;
    let (mut term, mut sum) = (theta * t2 / 6.0, 0.0);
    for k in 1..=7u32 {
        sum += term;
        let n = f64::from(2 * k + 2);
        term *= -t2 / (n * (n + 1.0));
    }
    sum
}

/// Signed area of a closed loop: positive when counter-clockwise. Span `i`
/// joins vertex `i` to vertex `i + 1` (the last returns to the first).
/// Arc ends must agree in radius within `tol`.
pub fn loop_area(vertices: &[Point2], spans: &[Span], tol: Tol) -> Result<f64, LoopError> {
    loop_moments(vertices, spans, tol).map(|m| m.area)
}

/// A region's measures: signed area, first moment `∫ (p − origin) dA` and boundary length.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moments {
    pub origin: Point2,
    pub area: f64,
    pub moment: Vec2,
    pub length: f64,
}

impl Moments {
    /// The centre of the area; `None` when there is none.
    pub fn centroid(&self) -> Option<Point2> {
        (self.area != 0.0).then(|| self.origin + self.moment * (1.0 / self.area))
    }
}

impl Add for Moments {
    type Output = Moments;

    /// Two regions together, about the first's origin: a face is its boundary's loop plus its holes'.
    fn add(self, o: Moments) -> Moments {
        let moment = self.moment + o.moment + (o.origin - self.origin) * o.area;
        Moments { origin: self.origin, area: self.area + o.area, moment, length: self.length + o.length }
    }
}

/// A closed loop's measures about its first vertex, signed as in [`loop_area`].
pub fn loop_moments(vertices: &[Point2], spans: &[Span], tol: Tol) -> Result<Moments, LoopError> {
    let n = vertices.len();
    if n == 0 || spans.len() != n {
        return Err(LoopError::Shape);
    }
    if vertices.iter().any(|p| !p.x.is_finite() || !p.y.is_finite()) {
        return Err(LoopError::NonFinite);
    }
    let o = vertices[0];
    let (mut polygon, mut segments, mut length) = (Sum::default(), Sum::default(), Sum::default());
    let (mut mx, mut my) = (Sum::default(), Sum::default());
    for (i, span) in spans.iter().enumerate() {
        let (a, b) = (vertices[i] - o, vertices[(i + 1) % n] - o);
        // The triangle (o, a, b): twice its area, its centroid `(a + b) / 3`.
        let twice = a.cross(b);
        polygon.add(twice);
        mx.add(twice * (a.x + b.x) / 6.0);
        my.add(twice * (a.y + b.y) / 6.0);
        match *span {
            Span::Line => length.add((b - a).length()),
            Span::Arc { center, ccw } => {
                if !center.x.is_finite() || !center.y.is_finite() {
                    return Err(LoopError::NonFinite);
                }
                let c = center - o;
                let (ra, rb) = (vertices[i].distance(center), vertices[(i + 1) % n].distance(center));
                if (ra - rb).abs() > tol.mm() {
                    return Err(LoopError::ArcRadius { index: i });
                }
                let r = 0.5 * (ra + rb);
                let theta = arc_sweep(vertices[i], vertices[(i + 1) % n], center, ccw);
                let segment = 0.5 * r * r * theta_minus_sin(theta);
                segments.add(segment);
                length.add(r * theta.abs());
                let w = b - a;
                let about_centre = w.length_squared() / 12.0;
                mx.add(segment * c.x + about_centre * w.y);
                my.add(segment * c.y - about_centre * w.x);
            }
            Span::Free { way } => {
                let ends = [vertices[i], vertices[(i + 1) % n]];
                // However near its ends are, it has an area.
                if !ends.into_iter().all(|p| way.off(p) <= tol.mm()) {
                    return Err(LoopError::ArcRadius { index: i });
                }
                let curve = Free::through(ends[0], way, ends[1]);
                let (cap, moment) = curve.cap();
                segments.add(cap);
                length.add(curve.length());
                mx.add(cap * a.x + moment.x);
                my.add(cap * a.y + moment.y);
            }
        }
    }
    let area = 0.5 * polygon.value() + segments.value();
    Ok(Moments { origin: o, area, moment: Vec2::new(mx.value(), my.value()), length: length.value() })
}

/// Signed area of a polygon: positive when counter-clockwise.
pub fn polygon_area(vertices: &[Point2]) -> f64 {
    let Some(&o) = vertices.first() else { return 0.0 };
    let mut s = Sum::default();
    for (i, &a) in vertices.iter().enumerate() {
        let b = vertices[(i + 1) % vertices.len()];
        s.add((a - o).cross(b - o));
    }
    0.5 * s.value()
}

/// Whether `p` is inside rings filled even-odd (holes need no orientation), by the ray-crossing rule in floating
/// point: a point within rounding of an edge may fall either side. Use [`winding`] where that matters.
pub fn even_odd<'a>(rings: impl IntoIterator<Item = &'a [Point2]>, p: Point2) -> bool {
    let mut odd = false;
    for ring in rings {
        for (i, a) in ring.iter().enumerate() {
            let b = ring[(i + 1) % ring.len()];
            if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
                odd = !odd;
            }
        }
    }
    odd
}

/// Winding number of a polygon around `p`, exactly, or `None` when `p` lies
/// exactly on the boundary. Non-zero means inside.
pub fn winding(vertices: &[Point2], p: Point2) -> Option<i32> {
    let mut w = 0;
    for (i, &a) in vertices.iter().enumerate() {
        let b = vertices[(i + 1) % vertices.len()];
        let turn = orient2d(a, b, p);
        if turn == Orientation::Zero
            && p.x >= a.x.min(b.x)
            && p.x <= a.x.max(b.x)
            && p.y >= a.y.min(b.y)
            && p.y <= a.y.max(b.y)
        {
            return None;
        }
        if a.y <= p.y {
            if b.y > p.y && turn == Orientation::Positive {
                w += 1;
            }
        } else if b.y <= p.y && turn == Orientation::Negative {
            w -= 1;
        }
    }
    Some(w)
}

/// Winding number of a loop of lines and arcs around `p`: non-zero means inside. Spans are as in [`loop_area`]; a
/// loop of the wrong shape winds 0. Counted along the ray from `p` towards +x in floating point, an arc in pieces
/// between its circle's top and bottom, so `p` must lie farther than rounding from the loop.
pub fn loop_winding(vertices: &[Point2], spans: &[Span], p: Point2) -> i32 {
    let n = vertices.len();
    if n == 0 || spans.len() != n {
        return 0;
    }
    let mut w = 0;
    for (i, span) in spans.iter().enumerate() {
        let (a, b) = (vertices[i], vertices[(i + 1) % n]);
        match *span {
            Span::Line => w += crossing(a, b, p, |y| a.x + (y - a.y) * (b.x - a.x) / (b.y - a.y)),
            Span::Arc { center: c, ccw } => {
                let r = 0.5 * (a.distance(c) + b.distance(c));
                let mut from = a;
                for to in turns(a, b, c, r, ccw).into_iter().flatten().chain([b]) {
                    // Between turns the arc keeps to one half: the right one rising counter-clockwise or falling
                    // clockwise.
                    let right = (to.y > from.y) == ccw;
                    w += crossing(from, to, p, |y| {
                        let s = (r * r - (y - c.y) * (y - c.y)).max(0.0).sqrt();
                        if right { c.x + s } else { c.x - s }
                    });
                    from = to;
                }
            }
            Span::Free { way } => {
                // Beside its box the curve crosses the ray as its ends do, or not at all.
                let hull = way.hull(a, b);
                if p.y < hull.min.y || p.y > hull.max.y || p.x > hull.max.x {
                    continue;
                }
                if p.x < hull.min.x {
                    w += crossing(a, b, p, |_| f64::INFINITY);
                    continue;
                }
                let curve = Free::through(a, way, b);
                let mut from = (0.0, a);
                for t in curve.turns(Vec2::new(0.0, 1.0)).skip(1) {
                    let to = (t, curve.at(t));
                    w += crossing(from.1, to.1, p, |y| curve.level(Vec2::new(0.0, 1.0), y, from.0, t).x);
                    from = to;
                }
            }
        }
    }
    w
}

/// Where a loop of lines and arcs crosses the line `{p : p·n = c}` for `n = d.perp()`, as positions `p·d`, appended
/// to `out` unsorted. Half-open as [`loop_winding`]: a piece counts where one end lies at or before `c` across the
/// line and the other beyond, so a vertex on the line counts once and a tangent touch twice or not at all. A line's
/// crossing is its lerp at `(c − p·n) / (q·n − p·n)`; an arc's is on its circle, between the turns across the line.
/// A loop of the wrong shape crosses nothing.
pub fn loop_crossings(vertices: &[Point2], spans: &[Span], d: Dir2, c: f64, out: &mut Vec<f64>) {
    let n = vertices.len();
    if n == 0 || spans.len() != n {
        return;
    }
    let (dv, nv) = (d.vec(), d.perp().vec());
    let frame = |p: Point2| Point2::new(p.to_vec().dot(dv), p.to_vec().dot(nv));
    for (i, span) in spans.iter().enumerate() {
        let (a, b) = (vertices[i], vertices[(i + 1) % n]);
        match *span {
            Span::Line => {
                let (na, nb) = (a.to_vec().dot(nv), b.to_vec().dot(nv));
                if (na <= c) != (nb <= c) {
                    out.push(a.lerp(b, (c - na) / (nb - na)).to_vec().dot(dv));
                }
            }
            Span::Arc { center, ccw } => {
                let r = 0.5 * (a.distance(center) + b.distance(center));
                let (fa, fb, fc) = (frame(a), frame(b), frame(center));
                let mut from = fa;
                for to in turns(fa, fb, fc, r, ccw).into_iter().flatten().chain([fb]) {
                    if (from.y <= c) != (to.y <= c) {
                        let s = (r * r - (c - fc.y) * (c - fc.y)).max(0.0).sqrt();
                        // As in `loop_winding`: rising counter-clockwise or falling clockwise is the right half.
                        out.push(if (to.y > from.y) == ccw { fc.x + s } else { fc.x - s });
                    }
                    from = to;
                }
            }
            Span::Free { way } => {
                let curve = Free::through(a, way, b);
                let mut from = (0.0, a);
                for t in curve.turns(nv).skip(1) {
                    let to = (t, curve.at(t));
                    if (from.1.to_vec().dot(nv) <= c) != (to.1.to_vec().dot(nv) <= c) {
                        out.push(curve.level(nv, c, from.0, t).to_vec().dot(dv));
                    }
                    from = to;
                }
            }
        }
    }
}

/// The least and greatest `p·n` over a loop of lines and arcs, `n = d.perp()`: its vertices and the turns its arcs
/// pass across the line direction. `None` for a loop of the wrong shape.
pub fn loop_extent(vertices: &[Point2], spans: &[Span], d: Dir2) -> Option<(f64, f64)> {
    let n = vertices.len();
    if n == 0 || spans.len() != n {
        return None;
    }
    let (dv, nv) = (d.vec(), d.perp().vec());
    let frame = |p: Point2| Point2::new(p.to_vec().dot(dv), p.to_vec().dot(nv));
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    let mut see = |v: f64| {
        lo = lo.min(v);
        hi = hi.max(v);
    };
    for (i, span) in spans.iter().enumerate() {
        let a = vertices[i];
        see(a.to_vec().dot(nv));
        let b = vertices[(i + 1) % n];
        match *span {
            Span::Line => {}
            Span::Arc { center, ccw } => {
                let r = 0.5 * (a.distance(center) + b.distance(center));
                turns(frame(a), frame(b), frame(center), r, ccw).into_iter().flatten().for_each(|t| see(t.y));
            }
            Span::Free { way } => {
                let curve = Free::through(a, way, b);
                curve.turns(nv).for_each(|t| see(curve.at(t).to_vec().dot(nv)));
            }
        }
    }
    Some((lo, hi))
}

/// +1 where a piece monotone in y from `a` to `b` crosses the ray from `p` rising, −1 falling: an end counts on the
/// piece that leaves upwards from it or arrives downwards at it, so a vertex on the ray counts once.
fn crossing(a: Point2, b: Point2, p: Point2, x_at: impl Fn(f64) -> f64) -> i32 {
    if a.y <= p.y && b.y > p.y && x_at(p.y) > p.x {
        1
    } else if b.y <= p.y && a.y > p.y && x_at(p.y) > p.x {
        -1
    } else {
        0
    }
}

/// The circle's top and bottom that the arc from `a` to `b` passes, in the order of travel. An arc whose ends are
/// equal is the whole circle. One that starts or ends a rounding beside a turn may count it or not: what lies between is nothing.
fn turns(a: Point2, b: Point2, c: Point2, r: f64, ccw: bool) -> [Option<Point2>; 2] {
    let (top, bottom) = (Point2::new(c.x, c.y + r), Point2::new(c.x, c.y - r));
    // Each half belongs to the turn the arc leaves by, so a point on a turn is where the next half starts.
    let rises = |p: Point2| if p.x == c.x { p.y < c.y } else { (p.x > c.x) == ccw };
    let (from, to) = (rises(a), rises(b));
    let [first, second] = if from { [top, bottom] } else { [bottom, top] };
    // In one half the arc only rises or only falls to `b`, or it goes all the way round. Ends near each other may be
    // equally high to rounding, so there the angle tells.
    let turn = if ccw { Orientation::Negative } else { Orientation::Positive };
    let near = (a - c).dot(b - c) > 0.0;
    let round = from == to && (a == b || if near { orient2d(c, a, b) == turn } else { (b.y > a.y) != from });
    [(from != to || round).then_some(first), round.then_some(second)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    const T: Tol = Tol::RESOLUTION;

    /// The fixture's outer profile: 1200 × 1450 with an R1275 arch.
    fn fixture_outer() -> (Vec<Point2>, Vec<Span>) {
        let v = vec![
            Point2::new(0.0, 0.0),
            Point2::new(1200.0, 0.0),
            Point2::new(1200.0, 1450.0),
            Point2::new(0.0, 1450.0),
        ];
        let arch = Span::Arc { center: Point2::new(600.0, 325.0), ccw: true };
        (v, vec![Span::Line, Span::Line, arch, Span::Line])
    }

    #[test]
    fn fixture_outer_area_matches_the_oracle() {
        let (v, s) = fixture_outer();
        let area = loop_area(&v, &s, T).unwrap();
        assert!((area - 1_861_486.878_491).abs() < 1e-6, "{area}");
    }

    #[test]
    fn fixture_net_area_matches_the_oracle() {
        let (v, s) = fixture_outer();
        let opening = [
            Point2::new(110.0, 200.0),
            Point2::new(1090.0, 200.0),
            Point2::new(1090.0, 1380.0),
            Point2::new(110.0, 1380.0),
        ];
        let net = loop_area(&v, &s, T).unwrap() - polygon_area(&opening);
        assert!((net - 705_086.878_491).abs() < 1e-6, "{net}");
    }

    #[test]
    fn reversed_loop_negates_area() {
        // The same outline clockwise: the arch now runs from (0, 1450) to (1200, 1450).
        let v =
            [Point2::new(0.0, 0.0), Point2::new(0.0, 1450.0), Point2::new(1200.0, 1450.0), Point2::new(1200.0, 0.0)];
        let s = [Span::Line, Span::Arc { center: Point2::new(600.0, 325.0), ccw: false }, Span::Line, Span::Line];
        let area = loop_area(&v, &s, T).unwrap();
        assert!((area + 1_861_486.878_491).abs() < 1e-6, "{area}");
    }

    #[test]
    fn full_circle_and_far_from_origin() {
        let p = Point2::new(5_000_000.0, 5_000_000.0);
        let c = Point2::new(5_000_000.0, 4_999_000.0);
        let disc = loop_area(&[p], &[Span::Arc { center: c, ccw: true }], T).unwrap();
        assert!((disc - std::f64::consts::PI * 1e6).abs() < 1e-6, "{disc}");
        let far: Vec<_> = [(0.0, 0.0), (3000.0, 0.0), (3000.0, 2000.0), (0.0, 2000.0)]
            .iter()
            .map(|&(x, y)| Point2::new(x + 9_999_000.0, y - 9_999_000.0))
            .collect();
        assert_eq!(polygon_area(&far), 6_000_000.0);
    }

    #[test]
    fn small_sweeps_do_not_cancel() {
        let x: f64 = 1e-4;
        let exact = x * x * x / 6.0 - x.powi(5) / 120.0;
        assert!((theta_minus_sin(x) - exact).abs() <= 1e-30);
        assert!((theta_minus_sin(0.6) - (0.6 - sin(0.6))).abs() < 1e-16);
    }

    #[test]
    fn bad_loops_are_refused() {
        let v = [Point2::new(0.0, 0.0), Point2::new(10.0, 0.0)];
        assert_eq!(loop_area(&v, &[Span::Line], T), Err(LoopError::Shape));
        let off = Span::Arc { center: Point2::new(5.0, 1.0), ccw: true };
        assert_eq!(
            loop_area(&v, &[Span::Line, Span::Arc { center: Point2::new(3.0, 0.0), ccw: true }], T),
            Err(LoopError::ArcRadius { index: 1 })
        );
        assert!(loop_area(&v, &[Span::Line, off], T).is_ok());
        assert_eq!(loop_area(&[Point2::new(f64::NAN, 0.0)], &[Span::Line], T), Err(LoopError::NonFinite));
    }

    #[test]
    fn winding_is_exact() {
        let sq = [Point2::new(0.0, 0.0), Point2::new(1.0, 0.0), Point2::new(1.0, 1.0), Point2::new(0.0, 1.0)];
        assert_eq!(winding(&sq, Point2::new(0.5, 0.5)), Some(1));
        assert_eq!(winding(&sq, Point2::new(1.5, 0.5)), Some(0));
        assert_eq!(winding(&sq, Point2::new(1.0, 0.25)), None);
        assert_eq!(winding(&sq, Point2::new(1f64.next_up(), 0.25)), Some(0));
        assert_eq!(winding(&sq, Point2::new(1f64.next_down(), 0.25)), Some(1));
        let cw: Vec<_> = sq.iter().rev().copied().collect();
        assert_eq!(winding(&cw, Point2::new(0.5, 0.5)), Some(-1));
    }

    /// Slices of a disc whose arcs start and end on the circle's top, bottom and sides, or a rounding beside them.
    #[test]
    fn an_arc_from_beside_its_top_goes_its_own_way() {
        let r = 5.91;
        let part = [0.0, 1e-32, -1e-32, 1e-15, -1e-15, 1e-12, -1e-12];
        let beside: Vec<Vec2> = part.iter().flat_map(|x| part.map(|y| Vec2::new(*x, y))).collect();
        let sides = [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)].map(|(x, y)| Vec2::new(x, y) * r);
        for c in [Point2::ORIGIN, Point2::new(5.860_102_763_766_314, -4.691_788_147_894_5)] {
            for (from, quarters) in (0..4).flat_map(|f| (1..4).map(move |q| (f, q))) {
                for (i, j) in beside.iter().flat_map(|i| beside.iter().map(move |j| (*i, *j))) {
                    let loops = [c + sides[from] + i, c + sides[(from + quarters) % 4] + j, c];
                    for k in 0..16 {
                        let angle = (f64::from(k) + 0.5) * PI / 8.0;
                        let q = Vec2::new(crate::num::cos(angle), crate::num::sin(angle));
                        // The quarter of the circle the point is in, counted from the one the arc starts with.
                        let within = (k as usize / 4 + 4 - from) % 4 < quarters;
                        for (ccw, want) in [(true, i32::from(within)), (false, -i32::from(!within))] {
                            let spans = [Span::Arc { center: c, ccw }, Span::Line, Span::Line];
                            let got = [0.3, 0.9].map(|part| loop_winding(&loops, &spans, c + q * (part * r)));
                            assert_eq!(got, [want; 2], "{c:?} {from} {quarters} {i:?} {j:?} {angle} {ccw}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn loops_of_arcs_wind_round_what_they_hold() {
        let (v, s) = fixture_outer();
        // Under the arch above the walls, beside it, and on the rays through its vertices.
        for (x, y, w) in [(600.0, 1550.0, 1), (1250.0, 1500.0, 0), (10.0, 1450.0, 1), (-5.0, 0.0, 0)] {
            assert_eq!(loop_winding(&v, &s, Point2::new(x, y)), w, "({x}, {y})");
        }
        assert_eq!(loop_winding(&v, &s, Point2::new(600.0, 1599.0)), 1);
        assert_eq!(loop_winding(&v, &s, Point2::new(600.0, 1601.0)), 0);
        let cw: Vec<_> = [(0.0, 0.0), (0.0, 1450.0), (1200.0, 1450.0), (1200.0, 0.0)]
            .iter()
            .map(|&(x, y)| Point2::new(x, y))
            .collect();
        let arch = Span::Arc { center: Point2::new(600.0, 325.0), ccw: false };
        assert_eq!(loop_winding(&cw, &[Span::Line, arch, Span::Line, Span::Line], Point2::new(600.0, 1550.0)), -1);
        // A whole circle from each of its turns and from a side, the ray through its top, bottom and centre.
        let c = Point2::new(3.0, -2.0);
        for start in [(3.0, 3.0), (3.0, -7.0), (8.0, -2.0), (-2.0, -2.0)] {
            let at = [Point2::new(start.0, start.1)];
            for (ccw, w) in [(true, 1), (false, -1)] {
                let disc = [Span::Arc { center: c, ccw }];
                assert_eq!(loop_winding(&at, &disc, c), w, "{start:?} {ccw}");
                for y in [3.0, -7.0, -2.0, 2.9] {
                    assert_eq!(loop_winding(&at, &disc, Point2::new(-10.0, y)), 0, "{start:?} {ccw} {y}");
                }
            }
        }
        // Two half discs make one disc.
        let halves = [Point2::new(8.0, -2.0), Point2::new(-2.0, -2.0)];
        let ccw = Span::Arc { center: c, ccw: true };
        assert_eq!(loop_winding(&halves, &[ccw, ccw], Point2::new(3.0, -6.0)), 1);
        assert_eq!(loop_winding(&halves, &[ccw, ccw], Point2::new(3.0, 2.9)), 1);
        assert_eq!(loop_winding(&halves, &[Span::Line, ccw], Point2::new(3.0, 2.9)), 0);
        assert_eq!(loop_winding(&halves, &[Span::Line, ccw], Point2::new(3.0, -6.0)), 1);
    }

    #[test]
    fn moments_give_centroid_and_length() {
        // The fixture's outer profile: centred on x = 600 by symmetry, y and length from the closed forms.
        let (v, s) = fixture_outer();
        let m = loop_moments(&v, &s, T).unwrap();
        let c = m.centroid().unwrap();
        assert!((c.x - 600.0).abs() < 1e-9 && (c.y - 776.252_173_574_729_5).abs() < 1e-9, "{c:?}");
        assert!((m.length - 5_349.391_181_947_007).abs() < 1e-9, "{}", m.length);
        // With the opening as a clockwise hole: the frame's net measures.
        let opening =
            [(110.0, 200.0), (110.0, 1380.0), (1090.0, 1380.0), (1090.0, 200.0)].map(|(x, y)| Point2::new(x, y));
        let net = m + loop_moments(&opening, &[Span::Line; 4], T).unwrap();
        let c = net.centroid().unwrap();
        assert!((net.area - 705_086.878_491_217).abs() < 1e-6, "{}", net.area);
        assert!((c.x - 600.0).abs() < 1e-9 && (c.y - 753.704_616_723_008_8).abs() < 1e-9, "{c:?}");
        assert!((net.length - 9_669.391_181_947_007).abs() < 1e-9);
    }

    #[test]
    fn a_half_disc_has_its_centroid_at_4r_over_3pi_anywhere() {
        let r = 1000.0;
        let below = 4.0 * r / (3.0 * std::f64::consts::PI);
        for o in [Point2::ORIGIN, Point2::new(8.5e6, -8.5e6)] {
            let v = [o + Vec2::new(r, 0.0), o + Vec2::new(-r, 0.0)];
            let ccw = [Span::Arc { center: o, ccw: true }, Span::Line];
            let m = loop_moments(&v, &ccw, T).unwrap();
            let c = m.centroid().unwrap() - o;
            assert!(c.x.abs() < 1e-9 && (c.y - 424.413_181_578_387_6).abs() < 1e-9, "{c:?}");
            assert!((c.y - below).abs() < 1e-9 && (m.length - (std::f64::consts::PI + 2.0) * r).abs() < 1e-9);
            // Run the other way: the same centre, the area negative.
            let back = [v[1], v[0]];
            let cw = [Span::Arc { center: o, ccw: false }, Span::Line];
            let w = loop_moments(&back, &cw, T).unwrap();
            assert!((w.area + m.area).abs() < 1e-6 && (w.centroid().unwrap() - o - c).length() < 1e-9);
        }
        // A whole circle, one vertex and one arc: centred on its centre.
        let m = loop_moments(&[Point2::new(7.0, 3.0)], &[Span::Arc { center: Point2::new(5.0, 3.0), ccw: true }], T)
            .unwrap();
        assert_eq!(m.centroid(), Some(Point2::new(5.0, 3.0)));
        assert!((m.area - 4.0 * std::f64::consts::PI).abs() < 1e-12);
    }
}
