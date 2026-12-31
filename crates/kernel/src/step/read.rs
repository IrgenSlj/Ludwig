//! A STEP file back as bodies: what [`step()`](super::step()) writes comes back as it was. A line of a kind it does not know is
//! refused by its number, and every body passes the same check as one of our own.

use super::text::{Line, Value, lines};
use crate::body::Body;
use crate::draft::{Bend, Cylinder, Draft, DraftArc, DraftFace, Meridian, Step, Surface, Turned, Vertex};
use crate::fault::Fault;
use ludwig_math::curve::{Circle2, Line2, Plane};
use ludwig_math::num::{cos, sin};
use ludwig_math::oval::OvalArc;
use ludwig_math::tol::{RESOLUTION, Tol};
use ludwig_math::transform::{Frame, Transform};
use ludwig_math::vec::{Dir2, Dir3, Point2, Point3, Vec2, Vec3};
use std::collections::BTreeMap;
use std::f64::consts::TAU;
use std::fmt;

/// One part of a file, as [`Exported`](super::Exported) wrote it.
#[derive(Clone, Debug, PartialEq)]
pub struct Imported {
    pub name: String,
    pub body: Body,
    /// What each face is called; one without a name has an empty one.
    pub faces: Vec<String>,
    /// Where it stands; at least once.
    pub places: Vec<Transform>,
}

/// Why a file is not read, by the number of the line.
#[derive(Clone, Debug, PartialEq)]
pub enum Unread {
    /// It breaks off or is no such file here: a line of the text, from 1.
    Text { line: usize },
    /// Two lines have this number.
    Twice { id: usize },
    /// The line is missing, or it does not have what is asked of it.
    Wanted { id: usize, what: &'static str },
    /// The line is of a kind that is not read.
    Unknown { id: usize, kind: String },
    /// The part is no sound solid.
    Unsound { part: String, faults: Vec<Fault> },
}

impl fmt::Display for Unread {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Unread::Text { line } => write!(f, "line {line} of the text is not as a STEP file has it"),
            Unread::Twice { id } => write!(f, "#{id} is there twice"),
            Unread::Wanted { id, what } => write!(f, "#{id} should be or have {what}"),
            Unread::Unknown { id, kind } => write!(f, "#{id} is of the kind {kind}, which is not read yet"),
            Unread::Unsound { part, faults } => {
                write!(f, "{part} is no sound solid")?;
                faults.first().map_or(Ok(()), |fault| write!(f, ": {fault}"))
            }
        }
    }
}

/// Places in places in places: a part in more is a file that goes round in a ring, or one made to be endless.
const NESTED: usize = 32;
const PLACES: usize = 100_000;

/// One part of a line: its number and its values.
#[derive(Clone, Copy)]
struct Told<'a> {
    id: usize,
    values: &'a [Value<'a>],
}

impl<'a> Told<'a> {
    fn wanted(self, what: &'static str) -> Unread {
        Unread::Wanted { id: self.id, what }
    }

    fn to(self, i: usize) -> Result<usize, Unread> {
        if let Some(Value::Line(to)) = self.values.get(i) { Ok(*to) } else { Err(self.wanted("another line")) }
    }

    fn number(self, i: usize) -> Result<f64, Unread> {
        match self.values.get(i) {
            Some(Value::Number(x)) => Ok(*x),
            Some(Value::Told(_, own)) => match own.as_slice() {
                [Value::Number(x)] => Ok(*x),
                _ => Err(self.wanted("a number")),
            },
            _ => Err(self.wanted("a number")),
        }
    }

    fn length(self, i: usize) -> Result<f64, Unread> {
        Some(self.number(i)?).filter(|x| *x > 0.0).ok_or(self.wanted("a length"))
    }

    fn text(self, i: usize) -> &'a str {
        if let Some(Value::Text(t)) = self.values.get(i) { t } else { "" }
    }

    fn yes(self, i: usize) -> Result<bool, Unread> {
        match self.values.get(i) {
            Some(Value::Word("T")) => Ok(true),
            Some(Value::Word("F")) => Ok(false),
            _ => Err(self.wanted("yes or no")),
        }
    }

    fn list(self, i: usize) -> Result<&'a [Value<'a>], Unread> {
        if let Some(Value::List(all)) = self.values.get(i) { Ok(all) } else { Err(self.wanted("a list")) }
    }

    /// A list of other lines.
    fn all(self, i: usize) -> Result<Vec<usize>, Unread> {
        let one = |v: &Value| if let Value::Line(to) = v { Ok(*to) } else { Err(self.wanted("other lines")) };
        self.list(i)?.iter().map(one).collect()
    }
}

struct File<'a> {
    lines: Vec<Line<'a>>,
}

/// One edge as the file has it: the vertices it runs between, and its curve if it is not straight.
#[derive(Clone, Copy)]
struct Edge {
    ends: [usize; 2],
    arc: Option<usize>,
}

/// A solid on its way: each line of the file has one place in it.
#[derive(Default)]
struct Making {
    draft: Draft,
    names: Vec<String>,
    /// By the lines they stand on.
    vertices: BTreeMap<usize, usize>,
    edges: BTreeMap<usize, Edge>,
}

/// The parts of a file.
pub fn read_step(text: &str) -> Result<Vec<Imported>, Unread> {
    let file = File { lines: lines(text)? };
    let stands = file.stands()?;
    let mut parts = vec![];
    for (shape, definition) in file.shapes()? {
        let solids = file.solids(shape)?;
        if solids.is_empty() {
            continue;
        }
        let name = file.name(definition)?;
        let mut making = Making::default();
        for solid in solids {
            file.solid(solid, &mut making)?;
        }
        let Making { mut draft, names, .. } = making;
        loosened(&mut draft, file.precision(shape)?);
        let body = Body::new(draft).map_err(|faults| Unread::Unsound { part: name.clone(), faults })?;
        let places = file.places(shape, &stands, 0)?;
        parts.push(Imported { name, body, faces: names, places });
    }
    Ok(parts)
}

/// Each corner gets what it lies off its faces and edges, up to what the file says of itself. More is for the check to name.
fn loosened(draft: &mut Draft, most: f64) {
    let mut off = vec![0.0f64; draft.vertices.len()];
    for face in &draft.faces {
        for v in face.loops.iter().flatten().map(|s| s.from) {
            off[v] = off[v].max(face.surface.off(draft.vertices[v].at));
        }
    }
    for arc in &draft.arcs {
        let [p, q] = arc.ends.map(|v| draft.vertices[v].at);
        let by = |at: Point3| match arc.bend {
            Bend::Oval { long, short } => {
                let short = arc.axis.vec().cross(long) * (short / long.length());
                OvalArc { center: arc.center, long, short, from: 0.0, sweep: TAU }.distance(at)
            }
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

impl File<'_> {
    fn line(&self, id: usize) -> Result<&Line<'_>, Unread> {
        let at = self.lines.binary_search_by_key(&id, |l| l.id);
        at.map(|i| &self.lines[i]).map_err(|_| Unread::Wanted { id, what: "a line of the file" })
    }

    /// What a line says of itself as this kind.
    fn of(&self, id: usize, kind: &'static str) -> Result<Told<'_>, Unread> {
        self.line(id)?.told(kind).ok_or(Unread::Wanted { id, what: kind })
    }

    /// Every line of this kind.
    fn every(&self, kind: &'static str) -> impl Iterator<Item = Told<'_>> {
        self.lines.iter().filter_map(move |l| l.told(kind))
    }

    /// A line's kind, where only some are known.
    fn kind(&self, id: usize) -> Result<(&str, Told<'_>), Unread> {
        let line = self.line(id)?;
        let (kind, values) = line.parts.first().ok_or(Unread::Wanted { id, what: "a kind" })?;
        Ok((kind, Told { id, values }))
    }

    fn unknown(&self, id: usize) -> Unread {
        let kind = |l: &Line| l.parts.iter().map(|p| p.0).collect::<Vec<_>>().join(" ");
        Unread::Unknown { id, kind: self.line(id).map(kind).unwrap_or_default() }
    }

    fn three(&self, told: Told, i: usize) -> Result<Vec3, Unread> {
        let one = |v: &Value| if let Value::Number(x) = v { Some(*x) } else { None };
        let all: Option<Vec<f64>> = told.list(i)?.iter().map(one).collect();
        match all.as_deref() {
            Some([x, y, z]) => Ok(Vec3::new(*x, *y, *z)),
            _ => Err(told.wanted("three numbers")),
        }
    }

    fn point(&self, id: usize) -> Result<Point3, Unread> {
        Ok(Point3::ORIGIN + self.three(self.of(id, "CARTESIAN_POINT")?, 1)?)
    }

    fn dir(&self, id: usize) -> Result<Dir3, Unread> {
        let told = self.of(id, "DIRECTION")?;
        Dir3::new(self.three(told, 1)?).ok_or(told.wanted("a direction"))
    }

    fn frame(&self, id: usize) -> Result<Frame, Unread> {
        let told = self.of(id, "AXIS2_PLACEMENT_3D")?;
        // Either way may be left out: then it is the world's.
        let way =
            |i: usize| told.values.get(i).filter(|v| **v != Value::Nothing).map(|_| self.dir(told.to(i)?)).transpose();
        Ok(Frame::new(self.point(told.to(1)?)?, way(2)?.unwrap_or(Dir3::Z), way(3)?))
    }

    /// Each shape and the definition of the product that has it.
    fn shapes(&self) -> Result<Vec<(usize, usize)>, Unread> {
        self.every("SHAPE_DEFINITION_REPRESENTATION")
            .map(|told| Ok((told.to(1)?, self.of(told.to(0)?, "PRODUCT_DEFINITION_SHAPE")?.to(2)?)))
            .collect()
    }

    fn name(&self, definition: usize) -> Result<String, Unread> {
        let form = self.of(definition, "PRODUCT_DEFINITION")?.to(2)?;
        let product = self.of(form, "PRODUCT_DEFINITION_FORMATION")?.to(2)?;
        let told = self.of(product, "PRODUCT")?;
        let own = Some(told.text(1)).filter(|t| !t.is_empty());
        Ok(own.unwrap_or(told.text(0)).to_owned())
    }

    /// The solids of a shape. A shape without any only gathers others.
    fn solids(&self, shape: usize) -> Result<Vec<usize>, Unread> {
        let (kind, told) = self.kind(shape)?;
        match kind {
            "ADVANCED_BREP_SHAPE_REPRESENTATION" => {
                let mut all = told.all(1)?;
                all.retain(|i| self.of(*i, "AXIS2_PLACEMENT_3D").is_err());
                Ok(all)
            }
            "SHAPE_REPRESENTATION" => Ok(vec![]),
            _ => Err(self.unknown(shape)),
        }
    }

    /// How far off the file says its places may be, in mm. What is told in another unit is not read.
    fn precision(&self, shape: usize) -> Result<f64, Unread> {
        let space = self.kind(shape)?.1.to(2)?;
        for unit in self.of(space, "GLOBAL_UNIT_ASSIGNED_CONTEXT")?.all(0)? {
            let of = |name: &'static str| self.of(unit, "SI_UNIT").ok().filter(|_| self.of(unit, name).is_ok());
            let is = |told: Told, scale: Value, name: &str| told.values == [scale, Value::Word(name)];
            let length = of("LENGTH_UNIT").is_some_and(|t| is(t, Value::Word("MILLI"), "METRE"));
            let angle = of("PLANE_ANGLE_UNIT").is_some_and(|t| is(t, Value::Nothing, "RADIAN"));
            if !(length || angle || of("SOLID_ANGLE_UNIT").is_some()) {
                return Err(self.unknown(unit));
            }
        }
        let Ok(within) = self.of(space, "GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT") else { return Ok(RESOLUTION) };
        let all = within.all(0)?;
        all.first().map_or(Ok(RESOLUTION), |id| self.of(*id, "UNCERTAINTY_MEASURE_WITH_UNIT")?.length(0))
    }

    fn solid(&self, id: usize, making: &mut Making) -> Result<(), Unread> {
        let (kind, told) = self.kind(id)?;
        if !matches!(kind, "MANIFOLD_SOLID_BREP" | "BREP_WITH_VOIDS") {
            return Err(self.unknown(id));
        }
        self.shell(told.to(1)?, making)?;
        if kind == "BREP_WITH_VOIDS" {
            for void in told.all(2)? {
                let turned = self.of(void, "ORIENTED_CLOSED_SHELL")?;
                if !turned.yes(3)? {
                    return Err(turned.wanted("faces that look out of the solid"));
                }
                self.shell(turned.to(2)?, making)?;
            }
        }
        Ok(())
    }

    fn shell(&self, id: usize, making: &mut Making) -> Result<(), Unread> {
        for face in self.of(id, "CLOSED_SHELL")?.all(1)? {
            let told = self.of(face, "ADVANCED_FACE")?;
            let surface = self.surface(told.to(2)?, told.yes(3)?)?;
            let (mut loops, mut outlines) = (vec![], 0);
            for bound in told.all(1)? {
                let (kind, bound) = self.kind(bound)?;
                if !bound.yes(2)? {
                    return Err(bound.wanted("a loop that runs its face's way"));
                }
                let ring = self.ring(bound.to(1)?, making)?;
                match kind {
                    "FACE_OUTER_BOUND" => {
                        loops.insert(0, ring);
                        outlines += 1;
                    }
                    "FACE_BOUND" => loops.push(ring),
                    _ => return Err(self.unknown(bound.id)),
                }
            }
            if outlines != 1 {
                return Err(told.wanted("one outline"));
            }
            making.draft.faces.push(DraftFace { surface, loops });
            making.names.push(told.text(0).to_owned());
        }
        Ok(())
    }

    /// A loop: each edge starts where the one before it ends.
    fn ring(&self, id: usize, making: &mut Making) -> Result<Vec<Step>, Unread> {
        let told = self.of(id, "EDGE_LOOP")?;
        let mut ring: Vec<(Step, usize)> = vec![];
        for turned in told.all(1)? {
            let turned = self.of(turned, "ORIENTED_EDGE")?;
            let Edge { ends: [a, b], arc } = self.edge(turned.to(3)?, making)?;
            let (from, to) = if turned.yes(4)? { (a, b) } else { (b, a) };
            ring.push((Step { from, arc }, to));
        }
        let joined = ring.iter().zip(ring.iter().cycle().skip(1)).all(|(a, b)| a.1 == b.0.from);
        if joined { Ok(ring.into_iter().map(|r| r.0).collect()) } else { Err(told.wanted("edges that join up")) }
    }

    fn vertex(&self, id: usize, making: &mut Making) -> Result<usize, Unread> {
        if let Some(v) = making.vertices.get(&id) {
            return Ok(*v);
        }
        let at = self.point(self.of(id, "VERTEX_POINT")?.to(1)?)?;
        making.draft.vertices.push(Vertex { at, tol: Tol::RESOLUTION });
        let v = making.vertices.len();
        making.vertices.insert(id, v);
        Ok(v)
    }

    fn edge(&self, id: usize, making: &mut Making) -> Result<Edge, Unread> {
        if let Some(edge) = making.edges.get(&id) {
            return Ok(*edge);
        }
        let told = self.of(id, "EDGE_CURVE")?;
        let ends = [self.vertex(told.to(1)?, making)?, self.vertex(told.to(2)?, making)?];
        let along = told.yes(4)?;
        let (kind, curve) = self.kind(told.to(3)?)?;
        let frame = || self.frame(curve.to(1)?);
        let arc = match kind {
            "LINE" => None,
            "CIRCLE" => Some((frame()?, Bend::Circle)),
            "ELLIPSE" => {
                let (at, [x, y]) = (frame()?, [curve.length(2)?, curve.length(3)?]);
                let (long, short) = if x >= y { (at.x() * x, y) } else { (at.y() * y, x) };
                Some((at, Bend::Oval { long, short }))
            }
            _ => return Err(self.unknown(curve.id)),
        };
        let arc = arc.map(|(at, bend)| {
            let axis = if along { at.z() } else { -at.z() };
            making.draft.arcs.push(DraftArc { center: at.origin, axis, ends, bend });
            making.draft.arcs.len() - 1
        });
        let edge = Edge { ends, arc };
        making.edges.insert(id, edge);
        Ok(edge)
    }

    /// `same`: whether the face looks the way the surface does, which for a round one is away from its axis or centre.
    fn surface(&self, id: usize, same: bool) -> Result<Surface, Unread> {
        let (kind, told) = self.kind(id)?;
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
                Surface::Cylinder(Cylinder { axis: axis()?, radius: told.length(2)?, hollow: !same })
            }
            "CONICAL_SURFACE" => {
                let slope = told.length(3)?;
                // It widens along its axis, and a meridian has the solid on its left.
                let way = Vec2::new(sin(slope), cos(slope)) * if same { 1.0 } else { -1.0 };
                let dir = Dir2::new(way).ok_or(told.wanted("a slope"))?;
                turned(axis()?, Meridian::Line(Line2 { origin: Point2::new(told.number(2)?, 0.0), dir }))
            }
            "SPHERICAL_SURFACE" => turned(axis()?, arc(0.0, 0.0, told.length(2)?, same)),
            "TOROIDAL_SURFACE" => turned(axis()?, arc(told.length(2)?, 0.0, told.length(3)?, same)),
            "DEGENERATE_TOROIDAL_SURFACE" if told.yes(4)? => {
                turned(axis()?, arc(told.length(2)?, 0.0, told.length(3)?, same))
            }
            "SURFACE_OF_REVOLUTION" => self.revolved(told, same)?,
            _ => return Err(self.unknown(id)),
        })
    }

    /// Part of a circle turned about a line in its plane: its middle says on which side of the line it is.
    fn revolved(&self, told: Told, same: bool) -> Result<Surface, Unread> {
        let part = self.of(told.to(1)?, "TRIMMED_CURVE")?;
        let circle = self.of(part.to(1)?, "CIRCLE")?;
        let (at, radius) = (self.frame(circle.to(1)?)?, circle.length(2)?);
        let end = |i: usize| match part.list(i)? {
            [Value::Told("PARAMETER_VALUE", own)] => Told { id: part.id, values: own }.number(0),
            _ => Err(part.wanted("ends told by their angles")),
        };
        if !part.yes(4)? {
            return Err(part.wanted("a curve that runs its circle's way"));
        }
        let (from, to) = (end(2)?, end(3)?);
        let to = if to > from { to } else { to + TAU };
        let middle = at.at_uv(Point2::new(radius * cos(0.5 * (from + to)), radius * sin(0.5 * (from + to))));
        let line = self.of(told.to(2)?, "AXIS1_PLACEMENT")?;
        let (foot, z) = (self.point(line.to(1)?)?, self.dir(line.to(2)?)?);
        let out = middle - foot;
        let x = Dir3::new(out - z * out.dot(z.vec())).ok_or(part.wanted("a curve beside its axis"))?;
        let axis = Frame::new(foot, z, Some(x));
        let center = axis.to_local(at.origin);
        let lies = center.y.abs() <= RESOLUTION && at.z().dot(axis.y()).abs() >= 1.0 - 1e-12;
        if !lies {
            return Err(part.wanted("a curve in one plane with its axis"));
        }
        // Outward it looks where the circle goes round from the way out to the way up.
        let ccw = same == (at.z().dot(axis.y()) < 0.0);
        let circle = Circle2 { center: Point2::new(center.x, center.z), radius };
        Ok(Surface::Turned(Turned { axis, meridian: Meridian::Arc { circle, ccw } }))
    }

    /// Every use of a shape in another: the one, the other, and the way it is put there.
    fn stands(&self) -> Result<Vec<(usize, usize, Transform)>, Unread> {
        let one = |told: Told| {
            let relation = told.to(0)?;
            let by = self.of(relation, "REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION")?.to(0)?;
            let (relation, by) =
                (self.of(relation, "REPRESENTATION_RELATIONSHIP")?, self.of(by, "ITEM_DEFINED_TRANSFORMATION")?);
            let [from, to] = [self.frame(by.to(2)?)?, self.frame(by.to(3)?)?].map(|f| Transform::from_frame(&f));
            Ok((relation.to(2)?, relation.to(3)?, from.inverse().then(&to)))
        };
        self.every("CONTEXT_DEPENDENT_SHAPE_REPRESENTATION").map(one).collect()
    }

    /// Where a shape stands, through every other it is used in.
    fn places(
        &self,
        shape: usize,
        stands: &[(usize, usize, Transform)],
        deep: usize,
    ) -> Result<Vec<Transform>, Unread> {
        let endless = || Unread::Wanted { id: shape, what: "an end to what it stands in" };
        let mut all = vec![];
        for (_, other, by) in stands.iter().filter(|s| s.0 == shape) {
            if deep == NESTED {
                return Err(endless());
            }
            all.extend(self.places(*other, stands, deep + 1)?.iter().map(|t| by.then(t)));
            if all.len() > PLACES {
                return Err(endless());
            }
        }
        Ok(if all.is_empty() { vec![Transform::IDENTITY] } else { all })
    }
}

impl Line<'_> {
    fn told(&self, kind: &str) -> Option<Told<'_>> {
        self.parts.iter().find(|p| p.0 == kind).map(|(_, values)| Told { id: self.id, values })
    }
}
