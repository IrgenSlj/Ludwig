//! Edges rounded with a constant radius, or cut off at the same distance on either side.
//!
//! Between two flat faces the round is part of a cylinder, between faces round one axis part of a ring, and where three
//! rounds meet part of a ball: a ball of that radius rolls along the edge and touches both faces all the way. Where a round ends
//! on a slanting flat face, or meets the next at a sharp corner in the plane that halves it, its edge is part of an ellipse. So
//! nothing is approximated. The body is not cut by another: each edge gives way to a face, and the faces next to it end where it begins.
//! What is not one of these shapes is refused by name, and the body's own checks judge the rest.

use crate::body::{Body, Course};
use crate::draft::{Bend, Cylinder, DraftArc, DraftFace, Meridian, Step, Surface, Turned, Vertex};
use crate::fault::{Fault, Part};
use crate::oval::Turn;
use ludwig_math::curve::{Circle2, Line2, Plane};
use ludwig_math::num::{cos, sin};
use ludwig_math::tol::{MAX_TOL, RESOLUTION, Tol};
use ludwig_math::transform::Frame;
use ludwig_math::vec::{Dir3, Point2, Point3, Vec3};
use std::collections::BTreeMap;
use std::f64::consts::PI;
use std::fmt;

/// What becomes of an edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ease {
    /// A round of this radius, mm.
    Round(f64),
    /// A slope that begins this far from the edge on both sides, mm.
    Cut(f64),
}

/// What a face of the new body comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum From {
    /// The face of the old one with this number.
    Face(usize),
    /// The edge between these two.
    Edge([usize; 2]),
    /// The corner where three edges met.
    Corner(usize),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Eased {
    pub body: Body,
    pub sources: Vec<From>,
}

/// Why an edge cannot be eased.
#[derive(Clone, Debug, PartialEq)]
pub enum Uneased {
    /// The size is not a length, or no edge has this number.
    Size,
    Edge(usize),
    /// This face rises as it turns, and no such body has its edges eased yet.
    Rising {
        face: usize,
    },
    /// These faces go on into each other: there is nothing to round.
    Smooth {
        faces: [usize; 2],
    },
    /// One of these faces bends across the edge.
    Bent {
        faces: [usize; 2],
    },
    /// Here the edge ends at a round face, or almost along a flat one.
    Slanting {
        vertex: usize,
    },
    /// Here it goes on round a corner that its shape does not take.
    Corner {
        vertex: usize,
    },
    /// More than three faces meet here.
    Crowded {
        vertex: usize,
    },
    /// There is no room: the part would be used up.
    Gone(Part),
    /// What comes out is no solid: it runs into something.
    Unsound(Fault),
}

impl fmt::Display for Uneased {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Uneased::Size => write!(f, "the size is not a length"),
            Uneased::Rising { face } => write!(f, "face {face} rises as it turns, and its body cannot be eased yet"),
            Uneased::Edge(edge) => write!(f, "there is no edge {edge}"),
            Uneased::Smooth { faces: [a, b] } => write!(f, "faces {a} and {b} go on into each other without an edge"),
            Uneased::Bent { faces: [a, b] } => write!(f, "face {a} or {b} bends across the edge"),
            Uneased::Slanting { vertex } => {
                write!(f, "the edge ends on a round face, or almost along a flat one (vertex {vertex})")
            }
            Uneased::Corner { vertex } => {
                write!(
                    f,
                    "it cannot turn this corner, where round sides meet or the edges go different ways: round the corner first (vertex {vertex})"
                )
            }
            Uneased::Crowded { vertex } => write!(f, "more than three faces meet in one corner (vertex {vertex})"),
            Uneased::Gone(part) => write!(f, "there is no room: {part} would be used up"),
            Uneased::Unsound(fault) => write!(f, "it runs into another part: {fault}"),
        }
    }
}

/// How an edge is eased where one of its ends is, square across it.
#[derive(Clone, Copy)]
struct Section {
    /// Along the edge, the way its first face has it.
    along: Dir3,
    /// Where the new face begins on each of the edge's two.
    on: [Point3; 2],
    /// The middle of the rolling ball.
    centre: Point3,
}

/// An edge to be eased: its coedge in the first face, both faces, and its ends in that coedge's order.
struct Edge {
    coedge: usize,
    faces: [usize; 2],
    ends: [usize; 2],
    at: [Section; 2],
    /// Whether the solid is inside the corner the faces make: then some of it goes, and otherwise it is filled.
    convex: bool,
    surface: Surface,
}

/// The parts of the new body as they come.
struct Making<'a> {
    body: &'a Body,
    vertices: Vec<Vertex>,
    arcs: Vec<DraftArc>,
    /// Where each old vertex went, by the face that asks.
    moved: BTreeMap<(usize, usize), usize>,
    /// The arcs across the new faces, by their ends, the lower first.
    across: BTreeMap<[usize; 2], usize>,
}

fn slope(a: Vec3, b: Vec3) -> f64 {
    a.cross(b).length()
}

impl Body {
    /// The body with these edges eased, each by its place among [`Body::joints`].
    pub fn with_edges_eased(&self, edges: &[usize], ease: Ease) -> Result<Eased, Uneased> {
        let (Ease::Round(size) | Ease::Cut(size)) = ease;
        if !(size.is_finite() && size > RESOLUTION) {
            return Err(Uneased::Size);
        }
        if let Some(face) = self.rising() {
            return Err(Uneased::Rising { face });
        }
        // The coedge that stands for each joint, in the same order.
        let firsts: Vec<usize> = (0..self.coedges.len())
            .filter(|c| self.coedges[*c].from < self.coedges[self.coedges[*c].twin].from)
            .collect();
        let mut by_coedge: BTreeMap<usize, usize> = BTreeMap::new();
        let mut eased: Vec<Edge> = vec![];
        for e in edges {
            let c = *firsts.get(*e).ok_or(Uneased::Edge(*e))?;
            if !by_coedge.contains_key(&c) {
                by_coedge.extend([(c, eased.len()), (self.coedges[c].twin, eased.len())]);
                eased.push(self.edge(c, ease)?);
            }
        }
        let mut making = Making {
            body: self,
            vertices: self.vertices.clone(),
            arcs: vec![],
            moved: BTreeMap::new(),
            across: BTreeMap::new(),
        };
        let mut corners: BTreeMap<usize, Corner> = BTreeMap::new();
        let touched: std::collections::BTreeSet<usize> = eased.iter().flat_map(|e| e.ends).collect();
        for v in touched {
            let corner = making.corner(v, &eased, &by_coedge, ease)?;
            corners.insert(v, corner);
        }
        making.finish(&eased, &by_coedge, &corners, ease)
    }

    fn edge(&self, c: usize, ease: Ease) -> Result<Edge, Uneased> {
        let (it, twin) = (&self.coedges[c], &self.coedges[self.coedges[c].twin]);
        let (faces, ends) = ([it.face, twin.face], [it.from, twin.from]);
        let straight = it.arc.is_none();
        // Along an ellipse the two faces keep changing how they stand to each other.
        let circle = if let Course::Round(arc) = self.course(c) { Some(arc.circle.frame) } else { None };
        let section = |v: usize| {
            let p = self.vertices[v].at;
            let along = match it.arc {
                None => self.vertices[ends[1]].at - self.vertices[ends[0]].at,
                Some(_) => {
                    let circle = circle.as_ref().ok_or(Uneased::Bent { faces })?;
                    let on = circle.z().vec().cross(p - circle.origin);
                    if self.along(c) { on } else { -on }
                }
            };
            let along = Dir3::new(along).ok_or(Uneased::Gone(Part::Edge(ends)))?;
            section(p, along, faces.map(|f| self.faces[f].surface.out(p).1), ease).ok_or(Uneased::Smooth { faces })
        };
        let at = [section(ends[0])?, section(ends[1])?];
        // Across the edge both faces have to be straight.
        let flat = |f: usize| match self.faces[f].surface {
            Surface::Plane(_) => true,
            Surface::Cylinder(_) => !straight,
            Surface::Turned(t) => !straight && matches!(t.meridian, Meridian::Line(_)),
            Surface::Rising(_) => false,
        };
        if !faces.iter().all(|f| flat(*f)) {
            return Err(Uneased::Bent { faces });
        }
        let ([(first, convex), (second, _)], p) = (at, self.vertices[ends[0]].at);
        let fronts = faces.map(|f| self.faces[f].surface.out(p).1);
        let surface = match it.arc {
            None => first.straight(fronts, convex, ease),
            Some(_) => circle.and_then(|c| first.turned(&c, p, fronts, convex, ease)),
        };
        let surface = surface.ok_or(Uneased::Bent { faces })?;
        Ok(Edge { coedge: c, faces, ends, at: [first, second], convex, surface })
    }

    /// The point on three planes, or `None` when two of them hardly slant to each other.
    fn meeting(planes: [Plane; 3]) -> Option<Point3> {
        let [a, b, c] = planes.map(|p| p.normal().vec());
        let det = a.dot(b.cross(c));
        // From a point near them all, so that nothing is lost far from the origin.
        let o = planes[0].origin();
        let [i, j, k] = planes.map(|p| -p.signed_distance(o));
        (det.abs() > 1e-6).then(|| o + (b.cross(c) * i + c.cross(a) * j + a.cross(b) * k) * (1.0 / det))
    }
}

/// The ease across an edge at `p`, and whether the edge stands out. `None` when the faces go on into each other.
fn section(p: Point3, along: Dir3, fronts: [Vec3; 2], ease: Ease) -> Option<(Section, bool)> {
    // Away from the edge in each face.
    let into = [fronts[0].cross(along.vec()), along.vec().cross(fronts[1])];
    let (sin, cos) = (slope(into[0], into[1]), into[0].dot(into[1]));
    if sin < 1e-6 {
        return None;
    }
    let convex = into[1].dot(fronts[0]) < 0.0;
    let (far, deep) = match ease {
        Ease::Round(r) => (r * (1.0 + cos) / sin, if convex { -r } else { r }),
        Ease::Cut(d) => (d, 0.0),
    };
    let on = into.map(|i| p + i * far);
    Some((Section { along, on, centre: on[0] + fronts[0] * deep }, convex))
}

impl Section {
    /// The new face along a straight edge.
    fn straight(&self, fronts: [Vec3; 2], convex: bool, ease: Ease) -> Option<Surface> {
        Some(match ease {
            Ease::Round(radius) => {
                Surface::Cylinder(Cylinder { axis: Frame::new(self.centre, self.along, None), radius, hollow: !convex })
            }
            Ease::Cut(_) => {
                let n = (self.on[1] - self.on[0]).cross(self.along.vec());
                let out = n.dot(fronts[0] + fronts[1]) >= 0.0;
                Surface::Plane(Plane::new(self.on[0], Dir3::new(if out { n } else { -n })?))
            }
        })
    }

    /// The new face round the axis of a round edge through `p`.
    fn turned(&self, axis: &Frame, p: Point3, fronts: [Vec3; 2], convex: bool, ease: Ease) -> Option<Surface> {
        let out = Dir3::new(p - axis.origin)?;
        let half = |q: Point3| Point2::new((q - axis.origin).dot(out.vec()), (q - axis.origin).dot(axis.z().vec()));
        if let Ease::Round(radius) = ease {
            let c = half(self.centre);
            let center = if c.x.abs() <= RESOLUTION { Point2::new(0.0, c.y) } else { c };
            let meridian = Meridian::Arc { circle: Circle2 { center, radius }, ccw: convex };
            return Some(Surface::Turned(Turned { axis: *axis, meridian }));
        }
        let [a, b] = self.on.map(half);
        let line = Meridian::Line(Line2::through(a, b)?);
        let (n, front) = (fronts[0] + fronts[1], line.front(a));
        let same = front.x * n.dot(out.vec()) + front.y * n.dot(axis.z().vec()) > 0.0;
        let front = if same { front } else { -front };
        Some(if front.x.abs() < 1e-9 {
            Surface::Plane(Plane::new(self.on[0], if front.y > 0.0 { axis.z() } else { -axis.z() }))
        } else if front.y.abs() < 1e-9 {
            Surface::Cylinder(Cylinder { axis: *axis, radius: a.x, hollow: front.x < 0.0 })
        } else {
            Surface::Turned(Turned { axis: *axis, meridian: if same { line } else { line.back() } })
        })
    }
}

/// What stands where a vertex was.
#[derive(Clone, Copy)]
enum Corner {
    /// The one edge eased here ends on this face, along the line across it. A round ends in this plane if it is not square to it.
    End(usize, Option<Plane>),
    /// One new face goes on into the next. Two rounds that turn a sharp corner meet in this plane.
    On(Option<Plane>),
    /// Three slopes meet in this new vertex.
    Tip(usize),
    /// Three rounds leave part of a ball round this point.
    Ball(Point3, bool),
}

impl Edge {
    /// The arc across the new face at one end of the edge: its middle and its shape.
    fn end(&self, v: usize, corner: Corner) -> (Point3, Bend) {
        match (corner, &self.surface) {
            (Corner::Ball(at, _), _) => (at, Bend::Circle),
            (Corner::End(_, Some(plane)) | Corner::On(Some(plane)), Surface::Cylinder(c)) => {
                Turn::cut(c, &plane).map_or((c.axis.origin, Bend::Circle), |t| (t.center, t.bend))
            }
            _ => (self.at[usize::from(self.ends[1] == v)].centre, Bend::Circle),
        }
    }
}

/// The axis for a piece of a ball between these three ways: square to its middle, so that the poles lie outside, and as far as
/// may be from the great circles its edges run on.
fn clear([a, b, c]: [Vec3; 3]) -> Option<Dir3> {
    let level = Frame::new(Point3::ORIGIN, Dir3::new(a + b + c)?, None);
    let edges = [(a, b), (b, c), (c, a)].map(|(p, q)| Dir3::new(p.cross(q)));
    let [Some(d), Some(e), Some(f)] = edges else { return None };
    let ways = (0..12).filter_map(|i| {
        let turn = f64::from(i) * PI / 12.0;
        Dir3::new(level.x() * cos(turn) + level.y() * sin(turn))
    });
    let near = |way: &Dir3| [d, e, f].iter().fold(1.0, |least: f64, n| least.min(way.dot(*n).abs()));
    ways.max_by(|p, q| near(p).total_cmp(&near(q)))
}

impl Making<'_> {
    fn vertex(&mut self, old: usize, at: Point3, faces: &[usize]) -> usize {
        self.vertices.push(Vertex { at, tol: self.vertices[old].tol });
        let new = self.vertices.len() - 1;
        for f in faces {
            self.moved.insert((old, *f), new);
        }
        new
    }

    /// Settles what becomes of one end of the eased edges.
    fn corner(
        &mut self,
        v: usize,
        eased: &[Edge],
        by_coedge: &BTreeMap<usize, usize>,
        ease: Ease,
    ) -> Result<Corner, Uneased> {
        let body = self.body;
        let round: Vec<usize> = (0..body.coedges.len()).filter(|c| body.coedges[*c].from == v).collect();
        let [_, _, _] = round[..] else { return Err(Uneased::Crowded { vertex: v }) };
        // The eased edges here: the edge, its end at this vertex, and where it begins on each of its faces.
        let here: Vec<(&Edge, Section)> = round
            .iter()
            .filter_map(|c| by_coedge.get(c))
            .map(|e| (&eased[*e], eased[*e].at[usize::from(eased[*e].ends[1] == v)]))
            .collect();
        let faces: Vec<usize> = round.iter().map(|c| body.coedges[*c].face).collect();
        let plane = |f: usize| body.faces[f].surface.plane();
        let planes = || faces.iter().map(|f| plane(*f)).collect::<Option<Vec<Plane>>>();
        let sloped = matches!(ease, Ease::Cut(_));
        let on = |(e, s): &(&Edge, Section), f: usize| s.on[usize::from(e.faces[1] == f)];
        let near = |p: Point3, q: Point3| p.distance(q) <= 10.0 * RESOLUTION;
        // The line where an eased edge begins on face `f`, cut by another plane.
        let run = |edge: &(&Edge, Section), f: usize, by: Plane| {
            let (p, t) = (on(edge, f), edge.1.along);
            let steep = by.normal().dot(t);
            (steep.abs() > 1e-6).then(|| p + t * (-by.signed_distance(p) / steep))
        };
        // The plane square to `f` along the line where an edge begins on it.
        let beside = |edge: &(&Edge, Section), f: usize| {
            Some(Plane::new(on(edge, f), Dir3::new(plane(f)?.normal().vec().cross(edge.1.along.vec()))?))
        };
        match &here[..] {
            [edge] => {
                let last = *faces.iter().find(|f| !edge.0.faces.contains(f)).ok_or(Uneased::Crowded { vertex: v })?;
                let ends = plane(last).ok_or(Uneased::Slanting { vertex: v })?;
                let square = slope(ends.normal().vec(), edge.1.along.vec()) <= 1e-9;
                for f in edge.0.faces {
                    let at = if square {
                        on(edge, f)
                    } else {
                        planes().and_then(|_| run(edge, f, ends)).ok_or(Uneased::Slanting { vertex: v })?
                    };
                    self.vertex(v, at, &[f]);
                }
                Ok(Corner::End(last, (!square && !sloped).then_some(ends)))
            }
            [first, second] => {
                let corner = Uneased::Corner { vertex: v };
                let both = first.0.faces.into_iter().find(|f| second.0.faces.contains(f));
                let both = both.ok_or(corner.clone())?;
                let other = |e: &(&Edge, Section)| e.0.faces[usize::from(e.0.faces[0] == both)];
                let (b, c) = (other(first), other(second));
                let smooth = near(on(first, both), on(second, both)) && near(on(first, b), on(second, c));
                let (at, down) = if smooth {
                    (Some(on(first, both)), Some(on(first, b)))
                } else if planes().is_some() {
                    let at = beside(second, both).and_then(|by| run(first, both, by));
                    let down = [plane(c).and_then(|p| run(first, b, p)), plane(b).and_then(|p| run(second, c, p))];
                    let [Some(p), Some(q)] = down else { return Err(corner) };
                    (at, near(p, q).then_some(p))
                } else {
                    (None, None)
                };
                let (at, down) = (at.ok_or(corner.clone())?, down.ok_or(corner.clone())?);
                // The two cylinders are equal and touch the face they share, so the plane they cross in is square to it.
                let halves = if smooth || sloped {
                    None
                } else {
                    let across = plane(both).and_then(|p| Dir3::new(p.normal().vec().cross(down - at)));
                    Some(Plane::new(at, across.ok_or(corner)?))
                };
                self.vertex(v, at, &[both]);
                self.vertex(v, down, &[b, c]);
                Ok(Corner::On(halves))
            }
            _ => {
                let corner = Uneased::Corner { vertex: v };
                let flat = planes().ok_or(corner.clone())?;
                let convex = here[0].0.convex;
                if here.iter().any(|e| e.0.convex != convex) {
                    return Err(corner);
                }
                if let Ease::Round(r) = ease {
                    let n: Vec<Vec3> = flat.iter().map(|p| p.normal().vec()).collect();
                    let out = if convex { r } else { -r };
                    // As far inside each of the three as the ball is wide.
                    let inside = |i: usize| Plane::new(body.vertices[v].at - n[i] * out, flat[i].normal());
                    let centre = Body::meeting([0, 1, 2].map(inside)).ok_or(corner)?;
                    for (f, n) in faces.iter().zip(n) {
                        self.vertex(v, centre + n * out, &[*f]);
                    }
                    return Ok(Corner::Ball(centre, convex));
                }
                for f in &faces {
                    let two: Vec<_> = here.iter().filter(|e| e.0.faces.contains(f)).collect();
                    let [first, second] = two[..] else { return Err(corner) };
                    let at = beside(second, *f).and_then(|by| run(first, *f, by)).ok_or(corner.clone())?;
                    self.vertex(v, at, &[*f]);
                }
                let slopes: Option<Vec<Plane>> = here.iter().map(|e| e.0.surface.plane()).collect();
                let slopes: [Plane; 3] = slopes.and_then(|s| s.try_into().ok()).ok_or(corner.clone())?;
                let tip = Body::meeting(slopes).ok_or(corner)?;
                Ok(Corner::Tip(self.vertex(v, tip, &[])))
            }
        }
    }

    fn place(&self, v: usize, face: usize) -> usize {
        self.moved.get(&(v, face)).copied().unwrap_or(v)
    }

    /// The arc across a new face between two of its vertices, the short way: round this point, or this way round.
    fn across(&mut self, a: usize, b: usize, center: Point3, bend: Bend) -> Option<usize> {
        let key = [a.min(b), a.max(b)];
        if let Some(arc) = self.across.get(&key) {
            return Some(*arc);
        }
        let axis = Dir3::new((self.vertices[a].at - center).cross(self.vertices[b].at - center))?;
        self.arcs.push(DraftArc { center, axis, ends: [a, b], bend });
        self.across.insert(key, self.arcs.len() - 1);
        Some(self.arcs.len() - 1)
    }

    fn finish(
        mut self,
        eased: &[Edge],
        by_coedge: &BTreeMap<usize, usize>,
        corners: &BTreeMap<usize, Corner>,
        ease: Ease,
    ) -> Result<Eased, Uneased> {
        let body = self.body;
        let rounded = matches!(ease, Ease::Round(_));
        // Where each use of an edge runs now.
        let mut arcs: BTreeMap<(usize, usize), usize> = BTreeMap::new();
        for (c, it) in body.coedges.iter().enumerate() {
            let to = body.coedges[it.next].from;
            let other = body.coedges[it.twin].face;
            let part = it.arc.map_or(Part::Edge([it.from.min(to), it.from.max(to)]), Part::Arc);
            // An edge that stays ends where the face that is eased beside it does.
            let stop = |v: usize| match corners.get(&v) {
                Some(Corner::End(last, _)) if *last == it.face => self.place(v, other),
                _ => self.place(v, it.face),
            };
            let (a, b) = (stop(it.from), stop(to));
            let eased = by_coedge.contains_key(&c);
            let [p, q] = [a, b].map(|v| self.vertices[v].at);
            let Some(arc) = it.arc else {
                let was = body.vertices[to].at - body.vertices[it.from].at;
                if (q - p).dot(was) <= RESOLUTION * was.length() {
                    return Err(Uneased::Gone(part));
                }
                continue;
            };
            let old = &body.arcs[arc];
            let turn = Turn::of(&old.curve, true);
            let key = if eased { (arc, it.face) } else { (arc, usize::MAX) };
            if arcs.contains_key(&key) {
                continue;
            }
            let ends = if old.ends[0] == it.from { [a, b] } else { [b, a] };
            let mut center = turn.center;
            if eased {
                center = center + turn.axis * (p - center).dot(turn.axis.vec());
                let was = body.vertices[it.from].at - turn.center;
                if (p - center).dot(was) <= RESOLUTION * was.length() {
                    return Err(Uneased::Gone(part));
                }
            } else {
                // Shorter at either end, and never past the other.
                let angle = |v: usize| old.curve.place(self.vertices[v].at);
                if (a, b) != (it.from, to) && angle(ends[0]) >= angle(ends[1]) {
                    return Err(Uneased::Gone(part));
                }
            }
            self.arcs.push(DraftArc { center, axis: turn.axis, ends, bend: turn.bend });
            arcs.insert(key, self.arcs.len() - 1);
        }
        let bow = |c: usize| {
            let it = &body.coedges[c];
            it.arc.map(|a| arcs[&if by_coedge.contains_key(&c) { (a, it.face) } else { (a, usize::MAX) }])
        };
        let (mut faces, mut sources) = (vec![], vec![]);
        for (f, face) in body.faces.iter().enumerate() {
            let mut loops = vec![];
            for l in &face.loops {
                let mut steps = vec![];
                for c in l.clone() {
                    let (it, before) = (&body.coedges[c], if c == l.start { l.end - 1 } else { c - 1 });
                    let mut from = self.place(it.from, f);
                    if matches!(corners.get(&it.from), Some(Corner::End(last, _)) if *last == f) {
                        let sides = [before, c].map(|c| body.coedges[body.coedges[c].twin].face);
                        let ends = sides.map(|side| self.place(it.from, side));
                        let edge = eased.iter().find(|e| e.ends.contains(&it.from) && e.faces.contains(&sides[0]));
                        let (at, bend) = edge.expect("one edge is eased here").end(it.from, corners[&it.from]);
                        let arc = if rounded { self.across(ends[0], ends[1], at, bend) } else { None };
                        steps.push(Step { from: ends[0], arc });
                        from = ends[1];
                    }
                    steps.push(Step { from, arc: bow(c) });
                }
                loops.push(steps);
            }
            faces.push(DraftFace { surface: face.surface, loops });
            sources.push(From::Face(f));
        }
        for e in eased {
            let ([a, b], [v, w]) = (e.faces, e.ends);
            let [av, aw, bv, bw] = [(v, a), (w, a), (v, b), (w, b)].map(|(v, f)| self.place(v, f));
            let mut steps = vec![Step { from: aw, arc: bow(e.coedge) }];
            for (v, from, to, along) in [(v, av, bv, bow(body.coedges[e.coedge].twin)), (w, bw, aw, None)] {
                let (at, bend) = e.end(v, corners[&v]);
                let arc = if rounded { self.across(from, to, at, bend) } else { None };
                steps.push(Step { from, arc });
                if let Corner::Tip(tip) = corners[&v] {
                    steps.push(Step { from: tip, arc: None });
                }
                if from == av {
                    steps.push(Step { from: bv, arc: along });
                }
            }
            faces.push(DraftFace { surface: e.surface, loops: vec![steps] });
            sources.push(From::Edge(e.faces));
        }
        for (v, corner) in corners {
            let Corner::Ball(at, convex) = *corner else { continue };
            faces.push(self.ball(*v, at, convex)?);
            sources.push(From::Corner(*v));
        }
        self.sound(faces, sources)
    }

    /// The piece of a ball at a corner where three rounded edges meet.
    fn ball(&mut self, v: usize, at: Point3, convex: bool) -> Result<DraftFace, Uneased> {
        let out = self.body.coedges.iter().filter(|c| c.from == v);
        let mut pairs: Vec<[usize; 2]> =
            out.map(|c| [self.body.coedges[c.twin].face, c.face].map(|f| self.place(v, f))).collect();
        let mut steps = vec![];
        let mut from = pairs[0][0];
        while let Some(i) = pairs.iter().position(|p| p[0] == from) {
            let [a, b] = pairs.swap_remove(i);
            steps.push(Step { from: a, arc: self.across(a, b, at, Bend::Circle) });
            from = b;
        }
        let ways: Vec<Vec3> = steps.iter().map(|s| self.vertices[s.from].at - at).collect();
        let [a, b, c] = ways[..] else { return Err(Uneased::Corner { vertex: v }) };
        let radius = a.length();
        // Between three square rounds it is a patch from one corner to the edge across from it.
        let square = [(a, b), (b, c), (c, a)].iter().all(|(p, q)| p.dot(*q).abs() <= 1e-9 * radius * radius);
        let (up, out) = if square { (Dir3::new(a), Dir3::new(b)) } else { (clear([a, b, c]), Dir3::new(a + b + c)) };
        let meridian = Meridian::Arc { circle: Circle2 { center: Point2::ORIGIN, radius }, ccw: convex };
        let axis = Frame::new(at, up.ok_or(Uneased::Size)?, out);
        Ok(DraftFace { surface: Surface::Turned(Turned { axis, meridian }), loops: vec![steps] })
    }

    /// Drops the vertices nobody uses, gives each the tolerance it needs, and has the body checked.
    fn sound(mut self, mut faces: Vec<DraftFace>, sources: Vec<From>) -> Result<Eased, Uneased> {
        let mut number: Vec<Option<usize>> = vec![None; self.vertices.len()];
        let mut vertices: Vec<Vertex> = vec![];
        for f in &mut faces {
            for step in f.loops.iter_mut().flatten() {
                let new = *number[step.from].get_or_insert_with(|| {
                    vertices.push(self.vertices[step.from]);
                    vertices.len() - 1
                });
                let off = f.surface.off(vertices[new].at) + 0.01 * RESOLUTION;
                let tol = off.max(vertices[new].tol.mm()).min(MAX_TOL);
                vertices[new].tol = Tol::new(tol).ok_or(Uneased::Size)?;
                step.from = new;
            }
        }
        for a in &mut self.arcs {
            a.ends = a.ends.map(|v| number[v].unwrap_or(usize::MAX));
        }
        let draft = crate::draft::Draft { vertices, arcs: self.arcs, faces };
        let body = Body::new(draft).map_err(|f| Uneased::Unsound(f.into_iter().next().unwrap_or(Fault::Empty)))?;
        Ok(Eased { body, sources })
    }
}
