//! One solid of a STEP file, in the units and with the precision that its file gives it.

use super::read::{File, Told, Unread};
use super::spline;
use super::text::Value;
use super::whole::{self, Edge, Rough, Use, Whole};
use crate::draft::{Bend, Cylinder, Draft, Meridian, Surface, Turned, Vertex};
use crate::fitted;
use ludwig_math::curve::{Circle2, Line2, Plane};
use ludwig_math::fitted::Fitted;
use ludwig_math::num::{cos, sin};
use ludwig_math::oval::OvalArc;
use ludwig_math::tol::{RESOLUTION, Tol};
use ludwig_math::transform::Frame;
use ludwig_math::vec::{Dir2, Dir3, Point2, Point3, Vec2, Vec3};
use std::collections::BTreeMap;
use std::f64::consts::TAU;

/// What the numbers of a shape stand for.
#[derive(Clone, Copy)]
pub(super) struct Space<'a> {
    pub file: &'a File<'a>,
    /// One unit of length, mm.
    pub mm: f64,
    /// One unit of angle, radians.
    pub radian: f64,
    /// How far off the file says its places may be, mm.
    pub within: f64,
}

/// A solid on its way: each line of the file has one place in it.
pub(super) struct Making<'a> {
    space: Space<'a>,
    rough: Rough,
    /// By the lines they stand on.
    vertices: BTreeMap<usize, usize>,
    edges: BTreeMap<usize, usize>,
}

impl Space<'_> {
    pub fn length(&self, told: Told, i: usize) -> Result<f64, Unread> {
        Ok(told.length(i)? * self.mm)
    }

    pub fn point(&self, id: usize) -> Result<Point3, Unread> {
        Ok(Point3::ORIGIN + self.file.three(self.file.of(id, "CARTESIAN_POINT")?, 1)? * self.mm)
    }

    fn dir(&self, id: usize) -> Result<Dir3, Unread> {
        let told = self.file.of(id, "DIRECTION")?;
        Dir3::new(self.file.three(told, 1)?).ok_or(told.wanted("a direction"))
    }

    pub fn frame(&self, id: usize) -> Result<Frame, Unread> {
        let told = self.file.of(id, "AXIS2_PLACEMENT_3D")?;
        // Either way may be left out: then it is the world's.
        let way =
            |i: usize| told.values.get(i).filter(|v| **v != Value::Nothing).map(|_| self.dir(told.to(i)?)).transpose();
        Ok(Frame::new(self.point(told.to(1)?)?, way(2)?.unwrap_or(Dir3::Z), way(3)?))
    }

    /// `same`: whether the face looks the way the surface does, which for a round one is away from its axis or centre.
    /// `on`: places that lie on it.
    fn surface(&self, id: usize, same: bool, on: &[Point3]) -> Result<Surface, Unread> {
        let (kind, told) = self.file.kind(id)?;
        let axis = || self.frame(told.to(1)?);
        let turned = |axis: Frame, meridian: Meridian| Surface::Turned(Turned { axis, meridian });
        let arc = |wide: f64, y: f64, radius: f64, ccw: bool| Meridian::Arc {
            circle: Circle2 { center: Point2::new(wide, y), radius },
            ccw,
        };
        Ok(match kind {
            "PLANE" => {
                let at = axis()?;
                let frame = if same { at } else { Frame::new(at.origin, -at.z(), Some(at.x())) };
                Surface::Plane(Plane { frame })
            }
            "CYLINDRICAL_SURFACE" => {
                Surface::Cylinder(Cylinder { axis: axis()?, radius: self.length(told, 2)?, hollow: !same })
            }
            "CONICAL_SURFACE" => {
                let slope = told.length(3)? * self.radian;
                // It widens along its axis, and a meridian has the solid on its left.
                let way = Vec2::new(sin(slope), cos(slope)) * if same { 1.0 } else { -1.0 };
                let dir = Dir2::new(way).ok_or(told.wanted("a slope"))?;
                let origin = Point2::new(told.number(2)? * self.mm, 0.0);
                turned(axis()?, Meridian::Line(Line2 { origin, dir }))
            }
            "SPHERICAL_SURFACE" => turned(axis()?, arc(0.0, 0.0, self.length(told, 2)?, same)),
            "TOROIDAL_SURFACE" => turned(axis()?, arc(self.length(told, 2)?, 0.0, self.length(told, 3)?, same)),
            "DEGENERATE_TOROIDAL_SURFACE" if told.yes(4)? => {
                turned(axis()?, arc(self.length(told, 2)?, 0.0, self.length(told, 3)?, same))
            }
            "SURFACE_OF_REVOLUTION" => self.revolved(told, same, on)?,
            _ => return Err(self.file.unknown(id)),
        })
    }

    /// A circle or a part of one, turned about a line in its plane. The middle of a part says on which side of the line it is, and
    /// for a whole one the places that lie on the surface do.
    fn revolved(&self, told: Told, same: bool, on: &[Point3]) -> Result<Surface, Unread> {
        let file = self.file;
        let (kind, curve) = file.kind(told.to(1)?)?;
        let circle = match kind {
            "CIRCLE" => curve,
            "TRIMMED_CURVE" => file.of(curve.to(1)?, "CIRCLE")?,
            _ => return Err(file.unknown(curve.id)),
        };
        let (at, radius) = (self.frame(circle.to(1)?)?, self.length(circle, 2)?);
        let line = file.of(told.to(2)?, "AXIS1_PLACEMENT")?;
        let (foot, z) = (self.point(line.to(1)?)?, self.dir(line.to(2)?)?);
        let beside = curve.wanted("a curve in one plane with its axis");
        let aside = |p: Point3| {
            let out = p - foot;
            out - z * out.dot(z.vec())
        };
        let turned = |x: Vec3| {
            let axis = Frame::new(foot, z, Some(Dir3::new(x)?));
            let center = axis.to_local(at.origin);
            let lies = center.y.abs() <= self.within && at.z().dot(axis.y()).abs() >= 1.0 - 1e-12;
            // Outward it looks where the circle goes round from the way out to the way up.
            let ccw = same == (at.z().dot(axis.y()) < 0.0);
            let circle = Circle2 { center: Point2::new(center.x, center.z), radius };
            lies.then_some(Turned { axis, meridian: Meridian::Arc { circle, ccw } })
        };
        if kind == "TRIMMED_CURVE" {
            let middle = at.at_uv(Point2::ORIGIN + self.middle(curve)? * radius);
            return turned(aside(middle)).map(Surface::Turned).ok_or(beside);
        }
        let out = aside(at.origin);
        // A ball has its middle on the axis: there both sides are one.
        let out = if out.length() > self.within { out } else { at.z().vec().cross(z.vec()) };
        let (one, other) = (turned(out), turned(-out));
        let far = |t: &Turned| on.iter().map(|p| t.off(*p)).fold(0.0, f64::max);
        match (one, other) {
            (Some(one), Some(other)) => Ok(Surface::Turned(if far(&other) < far(&one) { other } else { one })),
            _ => Err(beside),
        }
    }

    /// The way from a circle's centre to the middle of its trimmed part.
    fn middle(&self, part: Told) -> Result<Vec2, Unread> {
        let end = |i: usize| match part.list(i)? {
            [Value::Told("PARAMETER_VALUE", own)] => {
                Told { id: part.id, values: own }.number(0).map(|a| a * self.radian)
            }
            _ => Err(part.wanted("ends told by their angles")),
        };
        if !part.yes(4)? {
            return Err(part.wanted("a curve that runs its circle's way"));
        }
        let (from, to) = (end(2)?, end(3)?);
        let half = 0.5 * (from + if to > from { to } else { to + TAU });
        Ok(Vec2::new(cos(half), sin(half)))
    }
}

impl<'a> Making<'a> {
    pub fn new(space: Space<'a>) -> Making<'a> {
        let mut rough = Rough::default();
        rough.within = space.within;
        Making { space, rough, vertices: BTreeMap::new(), edges: BTreeMap::new() }
    }

    /// The solids as a body wants them, and what each face is called.
    pub fn done(self) -> Result<(Draft, Vec<String>), Unread> {
        let (mut draft, names) = self.rough.settled()?;
        loosened(&mut draft, self.space.within);
        Ok((draft, names))
    }

    pub fn solid(&mut self, id: usize) -> Result<(), Unread> {
        let file = self.space.file;
        let (kind, told) = file.kind(id)?;
        if !matches!(kind, "MANIFOLD_SOLID_BREP" | "BREP_WITH_VOIDS") {
            return Err(file.unknown(id));
        }
        self.shell(told.to(1)?, true)?;
        if kind == "BREP_WITH_VOIDS" {
            for void in told.all(2)? {
                let turned = file.of(void, "ORIENTED_CLOSED_SHELL")?;
                self.shell(turned.to(2)?, turned.yes(3)?)?;
            }
        }
        Ok(())
    }

    /// `out`: whether its faces look the way they say; a void's may be told as those of the solid that would fill it.
    fn shell(&mut self, id: usize, out: bool) -> Result<(), Unread> {
        let file = self.space.file;
        for face in file.of(id, "CLOSED_SHELL")?.all(1)? {
            let (kind, told) = file.kind(face)?;
            if !matches!(kind, "ADVANCED_FACE" | "FACE_SURFACE") {
                return Err(file.unknown(face));
            }
            let (mut loops, mut outlines) = (vec![], 0);
            for bound in told.all(1)? {
                let (kind, bound) = file.kind(bound)?;
                let mut ring = self.ring(bound.to(1)?)?;
                if bound.yes(2)? != out {
                    ring = ring.into_iter().rev().map(|(e, forward)| (e, !forward)).collect();
                }
                match kind {
                    _ if ring.is_empty() => {}
                    "FACE_OUTER_BOUND" => {
                        loops.insert(0, ring);
                        outlines += 1;
                    }
                    "FACE_BOUND" => loops.push(ring),
                    _ => return Err(file.unknown(bound.id)),
                }
            }
            let on: Vec<Point3> = loops.iter().flatten().flat_map(|u| self.rough.along(u.0)).collect();
            let surface = self.space.surface(told.to(2)?, told.yes(3)? == out, &on)?;
            let name = told.text(0).to_owned();
            self.rough.faces.push(Whole { id: face, name, surface, loops, outlined: outlines == 1 });
        }
        Ok(())
    }

    /// A loop: each edge starts where the one before it ends. A point alone, as at the tip of a cone, has no edges.
    fn ring(&mut self, id: usize) -> Result<Vec<Use>, Unread> {
        let file = self.space.file;
        let (kind, told) = file.kind(id)?;
        match kind {
            "EDGE_LOOP" => {}
            "VERTEX_LOOP" => return Ok(vec![]),
            _ => return Err(file.unknown(id)),
        }
        let mut ring: Vec<(Use, [usize; 2])> = vec![];
        for turned in told.all(1)? {
            let turned = file.of(turned, "ORIENTED_EDGE")?;
            let edge = self.edge(turned.to(3)?)?;
            let ([a, b], forward) = (self.rough.edges[edge].ends, turned.yes(4)?);
            ring.push(((edge, forward), if forward { [a, b] } else { [b, a] }));
        }
        let joined = ring.iter().zip(ring.iter().cycle().skip(1)).all(|(a, b)| a.1[1] == b.1[0]);
        if joined { Ok(ring.into_iter().map(|r| r.0).collect()) } else { Err(told.wanted("edges that join up")) }
    }

    fn vertex(&mut self, id: usize) -> Result<usize, Unread> {
        if let Some(v) = self.vertices.get(&id) {
            return Ok(*v);
        }
        let at = self.space.point(self.space.file.of(id, "VERTEX_POINT")?.to(1)?)?;
        self.rough.vertices.push(Vertex { at, tol: Tol::RESOLUTION });
        self.vertices.insert(id, self.rough.vertices.len() - 1);
        Ok(self.rough.vertices.len() - 1)
    }

    fn edge(&mut self, id: usize) -> Result<usize, Unread> {
        if let Some(edge) = self.edges.get(&id) {
            return Ok(*edge);
        }
        let (space, file) = (self.space, self.space.file);
        let told = file.of(id, "EDGE_CURVE")?;
        let ends = [self.vertex(told.to(1)?)?, self.vertex(told.to(2)?)?];
        let along = told.yes(4)?;
        let mut curve = told.to(3)?;
        // A curve told with its places on the two faces: the one in space counts.
        if let ("SURFACE_CURVE" | "SEAM_CURVE" | "INTERSECTION_CURVE", own) = file.kind(curve)? {
            curve = own.to(1)?;
        }
        let line = curve;
        let (kind, curve) = file.kind(line)?;
        let frame = || space.frame(curve.to(1)?);
        let places = ends.map(|v| self.rough.at(v));
        let open = |f: Option<Fitted>| f.ok_or(told.wanted("two ends on its curve"));
        let fitted = match kind {
            "HYPERBOLA" => {
                let wide = [space.length(curve, 2)?, space.length(curve, 3)?];
                Some(open(spline::hyperbola(&frame()?, wide, places))?)
            }
            "PARABOLA" => Some(open(spline::parabola(&frame()?, space.length(curve, 2)?, places))?),
            // One that is several things at once starts with the word for an end.
            "B_SPLINE_CURVE_WITH_KNOTS" | "B_SPLINE_CURVE" | "BOUNDED_CURVE" => {
                let whole = spline::spline(&space, line)?;
                Some(open(trimmed(&if along { whole } else { whole.reversed() }, places, space.within))?)
            }
            _ => None,
        };
        if let Some(f) = fitted {
            return Ok(self.keep(id, Edge { ends, curve: whole::fitted(f) }));
        }
        let bent = match kind {
            "LINE" if ends[0] == ends[1] => return Err(told.wanted("two ends")),
            "LINE" => None,
            "CIRCLE" => Some((frame()?, Bend::Circle)),
            "ELLIPSE" => {
                let (at, [x, y]) = (frame()?, [space.length(curve, 2)?, space.length(curve, 3)?]);
                let (long, short) = if x >= y { (at.x() * x, y) } else { (at.y() * y, x) };
                Some((at, Bend::Oval { long, short }))
            }
            _ => return Err(file.unknown(curve.id)),
        };
        let curve = bent.map(|(at, bend)| (at.origin, if along { at.z() } else { -at.z() }, bend));
        Ok(self.keep(id, Edge { ends, curve }))
    }

    fn keep(&mut self, id: usize, edge: Edge) -> usize {
        self.rough.edges.push(edge);
        self.edges.insert(id, self.rough.edges.len() - 1);
        self.rough.edges.len() - 1
    }
}

/// The part of a curve from one place to another; its own ends count as they are where they lie that near. All of it where the two
/// places are one.
fn trimmed(f: &Fitted, [a, b]: [Point3; 2], within: f64) -> Option<Fitted> {
    let [start, end] = f.ends();
    let mut points = f.points().to_vec();
    if start.distance(end) <= within
        && let Some(last) = points.last_mut()
    {
        *last = start;
    }
    let f = Fitted::new(points)?;
    let at = |p: Point3, end: Point3, own: f64| if p.distance(end) <= within { own } else { f.nearest(p) };
    let (from, to) = (at(a, start, 0.0), at(b, end, f.whole()));
    if from == 0.0 && to == f.whole() { Some(f) } else { f.part([from, to]) }
}

/// Each corner gets what it lies off its faces and edges, up to what the file says of itself. More is for the check to name.
fn loosened(draft: &mut Draft, most: f64) {
    let mut off = vec![0.0f64; draft.vertices.len()];
    for face in &draft.faces {
        for step in face.loops.iter().flatten() {
            off[step.from] = off[step.from].max(face.surface.off(draft.vertices[step.from].at));
            // A curve that others fitted keeps to the face as well as the file says, and its ends answer for it.
            if let Some(arc) = step.arc
                && let Bend::Fitted(f) = &draft.arcs[arc].bend
            {
                let by = fitted::off(f, &face.surface);
                draft.arcs[arc].ends.iter().for_each(|v| off[*v] = off[*v].max(by));
            }
        }
    }
    for arc in &draft.arcs {
        let [p, q] = arc.ends.map(|v| draft.vertices[v].at);
        let by = |at: Point3| match &arc.bend {
            Bend::Oval { long, short } => {
                let (long, short) = (*long, *short);
                let short = arc.axis.vec().cross(long) * (short / long.length());
                OvalArc { center: arc.center, long, short, from: 0.0, sweep: TAU }.distance(at)
            }
            Bend::Fitted(f) => f.distance(at),
            // Its ends say how wide a circle is, so it is their difference that counts.
            _ => {
                let high = (at - arc.center).dot(arc.axis.vec()).abs();
                high.max(0.5 * (p.distance(arc.center) - q.distance(arc.center)).abs())
            }
        };
        for (v, at) in arc.ends.into_iter().zip([p, q]) {
            off[v] = off[v].max(by(at));
        }
    }
    for (v, off) in draft.vertices.iter_mut().zip(off) {
        v.tol = Tol::new((1.01 * off).min(most).max(RESOLUTION)).unwrap_or_default();
    }
}
