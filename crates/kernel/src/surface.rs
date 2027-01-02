//! A face's surface with coordinates of its own. A plane's are its own; a cylinder's are the angle times the radius and
//! the height, the cylinder unrolled. There its level arcs and upright edges are straight, so a face on either is a
//! flat region bounded by lines and arcs, seen from outside the solid. A turned one's are the angle and the way along the
//! meridian, where a circle round the axis is level and a meridian upright.

use crate::ball::Lies;
use crate::body::{Body, Course, Face};
use crate::draft::{Cylinder, Rising, Surface};
use crate::oval::{Slant, Wave};
use crate::turned::{RADIAN, half, spoke};
use ludwig_math::area::{Span, loop_area, loop_winding};
use ludwig_math::fitted::Piece;
use ludwig_math::free::Way;
use ludwig_math::interval::Box3;
use ludwig_math::num::atan2;
use ludwig_math::sorted::sort_by;
use ludwig_math::tol::{MAX_TOL, REACH, RESOLUTION, Tol};
use ludwig_math::vec::{Dir3, Point2, Point3, Vec2, Vec3};
use std::f64::consts::TAU;

/// Two directions at a smaller angle than this keep their distance all across model space, within a thousandth of a mm.
pub(crate) const SLANT: f64 = 1e3 * RESOLUTION / REACH;

/// Whether two directions are the same or opposite.
pub(crate) fn parallel(a: Dir3, b: Dir3) -> bool {
    a.vec().cross(b.vec()).length() <= SLANT
}

/// A loop in its surface's coordinates. Edge `i` runs from point `i` to the next; but on a plane one of several cubics has a point for
/// each of them.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Flat {
    pub points: Vec<Point2>,
    pub spans: Vec<Span>,
    /// Whether it comes back to where it started, and not a turn farther round.
    pub closed: bool,
    /// On a cylinder, the edges that are parts of an ellipse or a helix, in order; on a ball or a cone the circles or ellipses that slant to its axis.
    pub waves: Vec<(usize, Wave)>,
}

impl Flat {
    /// Goes on from a point along the spans of one edge.
    pub fn push(&mut self, from: Point2, spans: Vec<(Option<Point2>, Span)>) {
        for (at, span) in spans {
            self.points.push(at.unwrap_or(from));
            self.spans.push(span);
        }
    }

    /// The edge as a wave, if it is one.
    pub fn wave(&self, edge: usize) -> Option<&Wave> {
        self.waves.iter().find(|w| w.0 == edge).map(|w| &w.1)
    }

    /// Each edge from its first point to the next, with its wave.
    pub fn edges(&self) -> impl Iterator<Item = ([Point2; 2], Option<&Wave>)> {
        let next = self.points.iter().cycle().skip(1);
        self.points.iter().zip(next).enumerate().map(|(i, (a, b))| ([*a, *b], self.wave(i)))
    }

    /// The area it goes round, above zero when counter-clockwise. `None` when an arc's ends do not lie on it.
    pub fn area(&self) -> Option<f64> {
        if self.waves.is_empty() {
            let loose = Tol::new(MAX_TOL).expect("the widest tolerance there is");
            return loop_area(&self.points, &self.spans, loose).ok();
        }
        let under = |([a, b], wave): ([Point2; 2], Option<&Wave>)| {
            wave.map_or(0.5 * (a.y + b.y) * (b.x - a.x), |w| w.under(a.x, b.x))
        };
        Some(-self.edges().map(under).sum::<f64>())
    }

    /// How often it goes round a point.
    fn winding(&self, q: Point2) -> i32 {
        if self.waves.is_empty() {
            return loop_winding(&self.points, &self.spans, q);
        }
        self.passes(q.x).filter(|(y, _)| *y > q.y).map(|(_, way)| way).sum()
    }

    /// Where an upright line meets its edges, and 1 for each that goes back there or -1 for each that goes on. Each edge runs
    /// forward or back or upright, so the line meets it once or not at all.
    fn passes(&self, x: f64) -> impl Iterator<Item = (f64, i32)> {
        self.edges().filter(move |([a, b], _)| (a.x <= x) != (b.x <= x)).map(move |([a, b], wave)| {
            let y = wave.map_or_else(|| a.y + (b.y - a.y) * ((x - a.x) / (b.x - a.x)), |w| w.at(x));
            (y, if a.x > b.x { 1 } else { -1 })
        })
    }

    /// How high an upright line meets its edges, in no order.
    pub fn heights(&self, x: f64) -> impl Iterator<Item = f64> {
        self.passes(x).map(|(y, _)| y)
    }
}

impl Cylinder {
    /// How far a point lies from the axis.
    pub(crate) fn out(&self, p: Point3) -> f64 {
        self.axis.to_uv(p).to_vec().length()
    }

    /// The direction of a point from the axis, as an angle from the frame's x.
    pub(crate) fn angle(&self, p: Point3) -> f64 {
        let q = self.axis.to_uv(p);
        atan2(q.y, q.x)
    }

    /// Which way the unrolled face runs: seen from the axis, angles grow to the left.
    pub(crate) fn way(&self) -> f64 {
        if self.hollow { -1.0 } else { 1.0 }
    }

    /// One turn, unrolled.
    pub(crate) fn round(&self) -> f64 {
        TAU * self.radius
    }

    /// A point's place on the unrolled cylinder, in the turn whose middle is nearest to `x`.
    fn unrolled(&self, p: Point3, x: f64) -> Point2 {
        let own = self.angle(p) * self.radius * self.way();
        Point2::new(own + ((x - own) / self.round()).round() * self.round(), self.axis.to_local(p).z)
    }
}

impl Surface {
    /// How far a point lies off the surface, on either side.
    pub(crate) fn off(&self, p: Point3) -> f64 {
        match self {
            Surface::Plane(plane) => plane.signed_distance(p).abs(),
            Surface::Cylinder(c) => (c.out(p) - c.radius).abs(),
            Surface::Turned(t) => t.off(p),
            Surface::Rising(r) => r.within(p).abs(),
        }
    }
}

impl Body {
    /// A face's loops in its surface's coordinates.
    pub(crate) fn flat(&self, face: &Face) -> Vec<Flat> {
        let mut middle = None;
        face.loops
            .iter()
            .map(|l| {
                let mut flat = match &face.surface {
                    Surface::Plane(plane) => self.on_plane(l.clone(), |p| plane.to_uv(p), plane.normal().vec()),
                    Surface::Cylinder(c) => self.on_cylinder(l.clone(), c, middle.unwrap_or(0.0)),
                    Surface::Turned(t) => self.on_turned(l.clone(), &(*t).into()),
                    Surface::Rising(r) => self.on_turned(l.clone(), r),
                };
                // The holes go in the same turn as the outline.
                let own = across(&flat).map_or(0.0, |(a, b)| 0.5 * (a + b));
                if let (Surface::Turned(_), Some(x)) = (&face.surface, middle) {
                    // A circle on a ball is the same in every turn.
                    let by = ((x - own) / (TAU * RADIAN)).round() * TAU * RADIAN;
                    flat.points.iter_mut().for_each(|p| p.x += by);
                }
                middle.get_or_insert(own);
                flat
            })
            .collect()
    }

    fn on_plane(
        &self,
        l: std::ops::Range<usize>,
        uv: impl Fn(Point3) -> Point2,
        normal: ludwig_math::vec::Vec3,
    ) -> Flat {
        let mut flat = Flat { closed: true, ..Flat::default() };
        for c in l {
            let from = uv(self.vertices[self.coedges[c].from].at);
            flat.push(from, on_plane(&self.course(c), self.along(c), normal, &uv));
        }
        flat
    }

    fn on_cylinder(&self, l: std::ops::Range<usize>, c: &Cylinder, near: f64) -> Flat {
        let (mut points, mut waves): (Vec<Point2>, _) = (vec![], vec![]);
        let mut x = c.unrolled(self.vertices[self.coedges[l.start].from].at, near).x;
        for i in l.clone() {
            points.push(c.unrolled(self.vertices[self.coedges[i].from].at, x));
            x = points[points.len() - 1].x;
            let (normal, sweep) = match self.course(i) {
                Course::Straight(_) => continue,
                Course::Round(arc) => (arc.circle.frame.z().vec(), arc.sweep),
                Course::Helix(h) => {
                    waves.push((points.len() - 1, Wave::Slant(Slant::climbing(c, &h, points[points.len() - 1]))));
                    (h.axis.z().vec(), h.sweep)
                }
                Course::Fitted(f) => {
                    let drawn = c.drawn(&f);
                    x += drawn.winds() * c.radius * c.way() * if self.along(i) { 1.0 } else { -1.0 };
                    waves.push((points.len() - 1, Wave::Drawn(drawn)));
                    continue;
                }
                Course::Oval(arc) => {
                    let normal = arc.long.cross(arc.short);
                    waves.push((points.len() - 1, Wave::Slant(Slant::new(c, arc.center, normal))));
                    (normal, arc.sweep)
                }
            };
            let up = normal.dot(c.axis.z().vec()) > 0.0;
            x += sweep * c.radius * c.way() * if up == self.along(i) { 1.0 } else { -1.0 };
        }
        let closed = (x - points[0].x).abs() < 0.5 * c.round();
        Flat { spans: vec![Span::Line; points.len()], points, closed, waves }
    }

    /// Where a turned face reaches its axis it has no angle of its own. In these coordinates it is as wide there as elsewhere,
    /// so the loop has two points for it, one either side.
    fn on_turned(&self, l: std::ops::Range<usize>, r: &Rising) -> Flat {
        let (t, round) = (&r.of, TAU * RADIAN);
        let pole = |v: usize| half(&t.axis, self.vertices[v].at).0.x <= self.vertices[v].tol.mm();
        let (mut points, mut waves): (Vec<Point2>, _) = (vec![], vec![]);
        let mut last: Option<(Point2, bool)> = None;
        for i in l.clone() {
            let from = self.coedges[i].from;
            let (q, angle) = r.unwound(self.vertices[from].at);
            let own = RADIAN * if pole(from) { half(&t.axis, self.course(i).middle()).1 } else { angle };
            let start = match last {
                None => Point2::new(own, t.meridian.place(q, 0.0)),
                // The outline keeps the face on its left: along the top it comes back, along the bottom it goes on.
                Some((p, up)) if pole(from) => {
                    let on = |by: f64| by - (by / round).floor() * round;
                    Point2::new(if up { p.x - on(p.x - own) } else { p.x + on(own - p.x) }, p.y)
                }
                Some((p, _)) => Point2::new(own + ((p.x - own) / round).round() * round, t.meridian.place(q, p.y)),
            };
            let step = self.step(i, r);
            points.push(start);
            if let Course::Round(arc) = self.course(i) {
                waves.extend(t.lap(&arc, start.y).map(|w| (points.len() - 1, Wave::Lap(w))));
            }
            if let Course::Fitted(f) = self.course(i) {
                waves.extend(t.drawn(&f).map(|w| (points.len() - 1, Wave::Drawn(w))));
            }
            if let Course::Oval(arc) = self.course(i) {
                waves.extend(t.skew(&arc).map(|w| (points.len() - 1, Wave::Skew(w))));
            }
            if pole(self.coedges[self.coedges[i].next].from) {
                points.push(start + step);
            }
            last = Some((start + step, step.y > 0.0));
        }
        let off = last.map_or(Vec2::ZERO, |(p, _)| p - points[0]);
        let closed =
            off.y.abs() < 0.5 * t.meridian.round() && (off.x.abs() < 0.5 * round || pole(self.coedges[l.start].from));
        Flat { spans: vec![Span::Line; points.len()], points, closed, waves }
    }

    /// How far an edge of a turned face goes in the face's coordinates: round the axis, or along the meridian.
    pub(crate) fn step(&self, coedge: usize, r: &Rising) -> Vec2 {
        let (t, z) = (&r.of, r.of.axis.z());
        match self.course(coedge) {
            Course::Straight([a, b]) => {
                let from = t.meridian.place(r.unwound(a).0, 0.0);
                Vec2::new(0.0, t.meridian.place(r.unwound(b).0, from) - from)
            }
            Course::Round(arc)
                if r.climb == 0.0 && t.lies(arc.circle.frame.origin, arc.circle.frame.z()) == Lies::Wave =>
            {
                let [from, to] = arc.ends().map(|p| half(&t.axis, p).0);
                let from = t.meridian.place(from, 0.0);
                let step = Vec2::new(t.runs(&arc) * RADIAN, t.meridian.place(to, from) - from);
                if self.along(coedge) { step } else { -step }
            }
            Course::Round(arc) => {
                let n = arc.circle.frame.z();
                let ways = |same: bool| if same == self.along(coedge) { arc.sweep } else { -arc.sweep };
                // No circle about the axis lies on a face that rises.
                if r.climb == 0.0 && n.dot(z).abs() > 0.5 {
                    return Vec2::new(ways(n.dot(z) > 0.0) * RADIAN, 0.0);
                }
                let out = spoke(&t.axis, half(&t.axis, arc.middle()).1);
                let ccw = n.vec().dot(out.cross(z.vec())) > 0.0;
                Vec2::new(0.0, ways(ccw == t.meridian.ccw()) * arc.circle.radius)
            }
            Course::Helix(h) => {
                let on = (h.axis.z().dot(z) > 0.0) == self.along(coedge);
                Vec2::new(if on { h.sweep } else { -h.sweep } * RADIAN, 0.0)
            }
            // Of all such faces only a cone has one as an edge.
            Course::Oval(arc) => {
                let [from, to] =
                    [arc.from, arc.from + arc.sweep].map(|a| t.meridian.place(half(&t.axis, arc.at(a)).0, 0.0));
                let step = Vec2::new(t.winds(&arc) * RADIAN, to - from);
                if self.along(coedge) { step } else { -step }
            }
            Course::Fitted(f) => {
                let [from, to] = f.ends().map(|p| t.meridian.place(half(&t.axis, p).0, 0.0));
                let step = Vec2::new(t.drawn(&f).map_or(0.0, |w| w.winds()) * RADIAN, to - from);
                if self.along(coedge) { step } else { -step }
            }
        }
    }

    /// The middle of a turned face.
    pub(crate) fn middle(&self, face: usize) -> Point3 {
        let f = &self.faces[face];
        let flat = self.flat(f);
        let (low, high) = corners(&flat[0]);
        // The middle of its box may lie outside an outline of its own.
        let own = if self.trimmed(f, &flat) { wide_open(&flat, 0.5) } else { None };
        Chart::new(&f.surface, &flat[0]).solid(own.unwrap_or(low.midpoint(high)))
    }

    /// The least and the greatest of `n · p` over a face.
    pub(crate) fn reach(&self, face: &Face, flat: &[Flat], n: Vec3) -> (f64, f64) {
        let mut all: Vec<(f64, f64)> = face.loops.iter().cloned().flatten().map(|c| self.course(c).reach(n)).collect();
        if let Surface::Turned(t) = &face.surface {
            let tops = t.tops(n).into_iter().filter(|p| covers(&face.surface, flat, *p));
            all.extend(tops.map(|p| (p.to_vec().dot(n), p.to_vec().dot(n))));
        }
        if let Surface::Rising(r) = &face.surface {
            let tops = r.tops(n).into_iter().filter(|p| covers(&face.surface, flat, *p));
            all.extend(tops.map(|p| (p.to_vec().dot(n), p.to_vec().dot(n))));
        }
        all.into_iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), (x, y)| (a.min(x), b.max(y)))
    }

    /// The smallest box along the axes that holds a face. A round one reaches farthest at an edge, or where it looks along an
    /// axis.
    pub(crate) fn face_box(&self, face: &Face, flat: &[Flat]) -> Box3 {
        let [x, y, z] = [Dir3::X, Dir3::Y, Dir3::Z].map(|n| self.reach(face, flat, n.vec()));
        Box3 { min: Point3::new(x.0, y.0, z.0), max: Point3::new(x.1, y.1, z.1) }
    }
}

/// An edge in a plane's coordinates, by whether it is followed the way it is stored: its spans, and where each begins but the first.
fn on_plane(edge: &Course, along: bool, normal: Vec3, uv: impl Fn(Point3) -> Point2) -> Vec<(Option<Point2>, Span)> {
    let span = match edge {
        Course::Fitted(f) => {
            let f = if along { f.clone() } else { f.reversed() };
            let piece = |(i, p): (usize, Piece)| {
                let [from, a, b, _] = p.map(&uv);
                ((i > 0).then_some(from), Span::Free { way: Way::Cubic { a, b } })
            };
            return f.pieces().enumerate().map(piece).collect();
        }
        Course::Straight(_) => Span::Line,
        Course::Round(arc) => {
            let frame = &arc.circle.frame;
            Span::Arc { center: uv(frame.origin), ccw: (frame.z().vec().dot(normal) > 0.0) == along }
        }
        Course::Oval(arc) => {
            let way = arc.way(uv(arc.center), |v| uv(arc.center + v) - uv(arc.center));
            Span::Free { way: if along { way } else { way.reversed() } }
        }
        Course::Helix(_) => unreachable!("no flat face has one, and no drawing asks for it yet"),
    };
    vec![(None, span)]
}

/// The least and the greatest x of a loop's points.
pub(crate) fn across(l: &Flat) -> Option<(f64, f64)> {
    l.points.iter().fold(None, |r, p| Some(r.map_or((p.x, p.x), |(a, b): (f64, f64)| (a.min(p.x), b.max(p.x)))))
}

/// The corners of the box round a loop's points, and round where a ball's edges are highest and lowest.
pub(crate) fn corners(l: &Flat) -> (Point2, Point2) {
    let first = l.points.first().copied().unwrap_or(Point2::ORIGIN);
    let crests = l.edges().flat_map(|([a, b], wave)| {
        let lap = if let Some(Wave::Lap(w)) = wave { Some(w) } else { None };
        lap.into_iter().flat_map(move |w| w.crests(a.x, b.x).map(move |y| Point2::new(a.x, y)))
    });
    l.points.iter().copied().chain(crests).fold((first, first), |(a, b), p| {
        (Point2::new(a.x.min(p.x), a.y.min(p.y)), Point2::new(b.x.max(p.x), b.y.max(p.y)))
    })
}

/// The widest of some stretches.
pub(crate) fn widest(all: impl Iterator<Item = [f64; 2]>) -> Option<[f64; 2]> {
    all.max_by(|a, b| (a[1] - a[0]).total_cmp(&(b[1] - b[0])))
}

/// A point well inside a region whose edges each run one way, on an upright line between two corners: that share of the way along
/// the widest stretch, and as much up it.
pub(crate) fn wide_open(flat: &[Flat], share: f64) -> Option<Point2> {
    let middle = |[a, b]: [f64; 2]| a + share * (b - a);
    let mut stops: Vec<f64> = flat.iter().flat_map(|l| l.points.iter().map(|p| p.x)).collect();
    sort_by(&mut stops, f64::total_cmp);
    let x = middle(widest(stops.windows(2).map(|w| [w[0], w[1]]))?);
    let mut cross: Vec<f64> = flat.iter().flat_map(|l| l.heights(x)).collect();
    sort_by(&mut cross, f64::total_cmp);
    Some(Point2::new(x, middle(widest(cross.chunks_exact(2).map(|w| [w[0], w[1]]))?)))
}

/// A face's coordinates, for its points and edges: a round one's in the turn its outline lies in.
pub(crate) struct Chart<'a> {
    surface: &'a Surface,
    middle: Point2,
}

impl<'a> Chart<'a> {
    pub fn new(surface: &'a Surface, outline: &Flat) -> Chart<'a> {
        let (low, high) = corners(outline);
        Chart { surface, middle: low.midpoint(high) }
    }

    pub fn flat(&self, p: Point3) -> Point2 {
        match self.surface {
            Surface::Plane(plane) => plane.to_uv(p),
            Surface::Cylinder(c) => c.unrolled(p, self.middle.x),
            Surface::Turned(_) | Surface::Rising(_) => {
                let r = self.surface.patch().expect("one of the two");
                let ((q, angle), round) = (r.unwound(p), TAU * RADIAN);
                let own = angle * RADIAN;
                let turns = ((self.middle.x - own) / round).round();
                Point2::new(own + turns * round, r.of.meridian.place(q, self.middle.y))
            }
        }
    }

    /// Whether a point is a tip of the surface, on the axis itself.
    pub fn tip(&self, p: Point3, tol: f64) -> bool {
        matches!(self.surface, Surface::Turned(t) if half(&t.axis, p).0.x <= tol)
    }

    /// The point of the surface at these coordinates.
    pub fn solid(&self, q: Point2) -> Point3 {
        match self.surface {
            Surface::Plane(plane) => plane.at_uv(q),
            Surface::Cylinder(c) => rolled(c, q),
            Surface::Turned(t) => t.at(q.x / RADIAN, q.y),
            Surface::Rising(r) => r.at(q.x / RADIAN, q.y),
        }
    }

    /// An edge on the surface, by whether it is followed the way it is stored.
    pub fn spans(&self, edge: &Course, along: bool) -> Vec<(Option<Point2>, Span)> {
        match self.surface {
            Surface::Plane(plane) => on_plane(edge, along, plane.normal().vec(), |p| plane.to_uv(p)),
            Surface::Cylinder(_) | Surface::Turned(_) | Surface::Rising(_) => vec![(None, Span::Line)],
        }
    }

    /// A part of an ellipse or a helix on an unrolled cylinder, of a circle on a ball, or of an ellipse on a cone.
    pub fn wave(&self, edge: &Course) -> Option<Wave> {
        match (self.surface, edge) {
            (Surface::Cylinder(c), Course::Oval(arc)) => {
                Some(Wave::Slant(Slant::new(c, arc.center, arc.long.cross(arc.short))))
            }
            (Surface::Cylinder(c), Course::Helix(h)) => Some(Wave::Slant(Slant::climbing(c, h, self.flat(h.middle())))),
            (Surface::Turned(t), Course::Round(arc)) => t.lap(arc, self.middle.y).map(Wave::Lap),
            (Surface::Turned(t), Course::Oval(arc)) => t.skew(arc).map(Wave::Skew),
            (Surface::Cylinder(c), Course::Fitted(f)) => Some(Wave::Drawn(c.drawn(f))),
            (Surface::Turned(t), Course::Fitted(f)) => t.drawn(f).map(Wave::Drawn),
            _ => None,
        }
    }
}

/// Whether a point of a face's surface lies within its outline and in no hole, by its flat loops.
pub(crate) fn covers(surface: &Surface, flat: &[Flat], p: Point3) -> bool {
    holds(flat, Chart::new(surface, &flat[0]).flat(p))
}

pub(crate) fn holds(flat: &[Flat], q: Point2) -> bool {
    flat.iter().map(|l| l.winding(q)).sum::<i32>() != 0
}

/// A point of the unrolled cylinder, in space.
pub(crate) fn rolled(c: &Cylinder, q: Point2) -> Point3 {
    let angle = q.x / c.radius * c.way();
    let out = Vec2::new(ludwig_math::num::cos(angle), ludwig_math::num::sin(angle)) * c.radius;
    c.axis.to_world(Point3::new(out.x, out.y, q.y))
}
