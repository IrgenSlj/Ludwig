//! This kernel behind Ludwig's 3D seam. A shape is a body with what made each face, as far as that is known.
//!
//! What it cannot do yet it says: joins that slant to a round face, sections that slant to a ring's, and reading an exchange
//! file, are `Unsupported`.

use crate::along::{along, climb};
use crate::body::{Body, Course, Joint};
use crate::boolean::{Join, Joined, Operand, Refusal, join};
use crate::eased::{Ease, From};
use crate::gap::{Stand, stand};
use crate::ground::ground;
use crate::loft::{self, loft, taper};
use crate::piped::piped;
use crate::roof::{Pitch, roof};
use crate::section::{CutArc, CutLoop, Unclear};
use crate::seen::{Laid, Scene, Unseen};
use crate::step::{Exported, step};
use crate::sweep::{Source, Sweep, sweep};
use crate::triangles::Fineness;
use crate::turn::turn;
use crate::wind::wind;
use ludwig_geometry::DVec2;
use ludwig_geometry::kernel::{
    self, BackendInfo, Bounds, Combine, Combined, Cover, CurveKind, Deflection, DisplayMesh, EdgeInfo, FaceInfo,
    FaceSource, KernelAdapter, KernelError, KernelErrorCode as Code, LaidLine, MassProps, MeasurementMethod, NotSeen,
    RoofFace, SectionLoop, SectionPlane, SeenLine, ShapeKey, Shown, Standing, StepPart, StepRead, StepWrite, Surface,
    Top, Validity,
};
use ludwig_geometry::placement::Placement;
use ludwig_geometry::profile::{Profile, Segment};
use ludwig_geometry::units::{LengthUnit, PositiveDepthMm};
use ludwig_math::area::Span;
use ludwig_math::curve::{Arc3, Plane, Way3};
use ludwig_math::effort::Effort;
use ludwig_math::free::{Free, Way};
use ludwig_math::oval::OvalArc;
use ludwig_math::tol::{RESOLUTION, Tol};
use ludwig_math::transform::{Frame, Transform};
use ludwig_math::vec::{Dir3, Point2, Point3, Vec3};
use std::collections::HashMap;
use std::path::Path;

/// The corners of an outline or a hole, and how it goes on from each.
type Ring = Vec<(Point2, Span)>;

struct Shape {
    body: Body,
    sources: Vec<Option<FaceSource>>,
}

/// One session of our own kernel.
#[derive(Default)]
pub struct SolidKernel {
    shapes: HashMap<u32, Shape>,
    last: u32,
    /// The views that were looked at, the last one at the end: after a change only what lies over it is found again. A shape
    /// never changes under its key, and a key is never given twice.
    views: Vec<(Placement, Scene<Shown>)>,
}

/// How many views are kept to be looked at again; more than these are looked at anew each time.
const VIEWS: usize = 16;

fn unsupported<T>(op: &str, what: &str) -> Result<T, KernelError> {
    Err(KernelError::new(Code::Unsupported, op, what))
}

fn xyz(p: Point3) -> [f64; 3] {
    [p.x, p.y, p.z]
}

fn single(v: [f64; 3]) -> [f32; 3] {
    v.map(|x| x as f32)
}

fn line(a: Point3, b: Point3) -> EdgeInfo {
    let (start, mid, end) = (xyz(a), xyz(a.lerp(b, 0.5)), xyz(b));
    EdgeInfo { kind: CurveKind::Line, start, mid, end, length: a.distance(b) }
}

/// Where an occurrence stands.
fn standing(at: &Placement) -> Transform {
    let axis =
        |v: ludwig_geometry::DVec3| Dir3::new(Vec3::new(v.x, v.y, v.z)).expect("a placement's axes have length 1");
    let (basis, o) = (at.basis(), at.origin());
    let (x, y) = (axis(basis.x_axis), axis(basis.y_axis));
    let up = Dir3::new(x.vec().cross(y.vec())).expect("a placement's axes are square to each other");
    let turn = Transform::from_frame(&Frame::new(Point3::new(o.x, o.y, o.z), up, Some(x)));
    let mirror = Transform::mirror(Point3::ORIGIN, Dir3::Z);
    if at.is_mirrored() { mirror.then(&turn) } else { turn }
}

/// The edge between two points, along an arc or straight.
fn edge(a: Point3, b: Point3, arc: Option<&Arc3>) -> EdgeInfo {
    let Some(arc) = arc else { return line(a, b) };
    EdgeInfo {
        kind: CurveKind::Circle { center: xyz(arc.circle.frame.origin), radius: arc.circle.radius },
        mid: xyz(arc.middle()),
        length: arc.circle.radius * arc.sweep,
        ..line(a, b)
    }
}

/// The edge between two points along an ellipse.
fn bowed(a: Point3, b: Point3, arc: &OvalArc) -> EdgeInfo {
    let along = |v: Vec3| [v.x, v.y, v.z];
    EdgeInfo {
        kind: CurveKind::Ellipse { center: xyz(arc.center), long: along(arc.long), short: along(arc.short) },
        mid: xyz(arc.middle()),
        length: arc.length(),
        ..line(a, b)
    }
}

/// A profile's corners, how it goes on from each, and the widest gap between one segment's end and the next one's start.
fn ring(profile: &Profile) -> (Ring, f64) {
    let segments = profile.segments();
    let mut gap = 0.0f64;
    let corner = |(i, s): (usize, &ludwig_geometry::profile::Segment)| {
        let (from, way) = (s.start(), s.curve.way());
        gap = gap.max(segments[(i + segments.len() - 1) % segments.len()].end().distance(from));
        if let Span::Arc { center, .. } = way {
            // The arc has its start's radius, and the next corner may lie a little off it.
            let (center, next) = (DVec2::new(center.x, center.y), segments[(i + 1) % segments.len()].start());
            gap = gap.max((from.distance(center) - next.distance(center)).abs());
        }
        (Point2::new(from.x, from.y), way)
    };
    (segments.iter().enumerate().map(corner).collect(), gap)
}

fn refused(op: &str, detail: String) -> KernelError {
    KernelError::new(Code::InvalidInput, op, detail)
}

/// The outline and the holes as rings, and the tolerance that closes their gaps.
fn region(outer: &Profile, holes: &[Profile], op: &str) -> Result<(Vec<Ring>, Tol), KernelError> {
    let (mut rings, mut gap) = (vec![], RESOLUTION);
    for profile in std::iter::once(outer).chain(holes) {
        let (corners, wide) = ring(profile);
        rings.push(corners);
        gap = gap.max(wide);
    }
    let tol = Tol::new(gap).ok_or_else(|| refused(op, format!("segments join with a gap of {gap} mm")))?;
    Ok((rings, tol))
}

impl SolidKernel {
    fn get(&self, shape: ShapeKey, op: &str) -> Result<&Shape, KernelError> {
        let unknown = || KernelError::new(Code::InvalidInput, op, format!("unknown shape {}", shape.0));
        self.shapes.get(&shape.0).ok_or_else(unknown)
    }

    /// What `look` finds in the view of these shapes, which is kept to be looked at again.
    fn looked<T>(
        &mut self,
        op: &str,
        shapes: &[Shown],
        view: &Placement,
        look: impl FnOnce(&mut Scene<Shown>, &[(Shown, &Body, Transform)]) -> Result<T, Unseen>,
    ) -> Result<T, NotSeen> {
        let refused = |of, code, detail: String| NotSeen { of, why: KernelError::new(code, op, detail) };
        if view.is_mirrored() {
            return Err(refused(None, Code::InvalidInput, "nobody looks at a view from behind".into()));
        }
        let kept = self.views.iter().position(|(v, _)| v == view).map(|i| self.views.remove(i).1);
        let body = |(i, shown): (usize, &Shown)| {
            let of = self.get(shown.shape, op).map_err(|why| NotSeen { of: Some(i), why })?;
            Ok((*shown, &of.body, standing(&shown.at)))
        };
        let bodies: Vec<_> = shapes.iter().enumerate().map(body).collect::<Result<_, _>>()?;
        let stands = standing(view);
        let at =
            Frame::new(stands.apply_point(Point3::ORIGIN), stands.apply_dir(Dir3::Z), Some(stands.apply_dir(Dir3::X)));
        let mut scene = kept.unwrap_or_else(|| Scene::new(&at));
        let found = look(&mut scene, &bodies).map_err(|e| match e {
            Unseen::Uncut { body, .. } => refused(Some(body), Code::InvalidInput, e.to_string()),
            Unseen::Much => refused(None, Code::Unsupported, e.to_string()),
        })?;
        if self.views.len() == VIEWS {
            self.views.remove(0);
        }
        self.views.push((*view, scene));
        Ok(found)
    }

    fn joined(&self, of: &Shape, by: &Shape, how: Join, op: &str) -> Result<Joined, KernelError> {
        join(&of.body, &by.body, how).map_err(|e| {
            let code = match e {
                Refusal::Slanting { .. } | Refusal::Rising { .. } => Code::Unsupported,
                Refusal::Nothing => Code::InvalidInput,
                _ => Code::InvalidResult,
            };
            KernelError::new(code, op, e.to_string())
        })
    }

    fn swept(&mut self, made: Sweep) -> ShapeKey {
        let source = |s: &Source| match *s {
            Source::Start => FaceSource::Start,
            Source::End => FaceSource::End,
            Source::Side { ring, span } => FaceSource::Side { profile: ring, segment: span },
            Source::Back { ring, span } => FaceSource::Back { profile: ring, segment: span },
            Source::Along { ring, span, piece } => FaceSource::Along { profile: ring, segment: span, piece },
        };
        let sources = made.sources.iter().map(|s| Some(source(s))).collect();
        self.keep(made.body, sources)
    }

    fn keep(&mut self, body: Body, sources: Vec<Option<FaceSource>>) -> ShapeKey {
        self.last += 1;
        self.shapes.insert(self.last, Shape { body, sources });
        ShapeKey(self.last)
    }
}

impl KernelAdapter for SolidKernel {
    fn info(&self) -> BackendInfo {
        BackendInfo {
            name: "ludwig".into(),
            kernel_version: concat!("ludwig-kernel ", env!("CARGO_PKG_VERSION")).into(),
            package: "part of this program".into(),
            qualifies: true,
        }
    }

    fn measurement_method(&self) -> MeasurementMethod {
        MeasurementMethod::Brep
    }

    fn prism(&mut self, profile: &Profile, base_z: f64, depth: PositiveDepthMm) -> Result<ShapeKey, KernelError> {
        self.extrude(profile, &[], base_z, depth)
    }

    fn extrude(
        &mut self,
        outer: &Profile,
        holes: &[Profile],
        base_z: f64,
        depth: PositiveDepthMm,
    ) -> Result<ShapeKey, KernelError> {
        let (rings, tol) = region(outer, holes, "extrude")?;
        let frame = Frame::new(Point3::new(0.0, 0.0, base_z), Dir3::Z, Some(Dir3::X));
        let made = sweep(&rings, &frame, depth.mm(), tol).map_err(|faults| {
            let all: Vec<String> = faults.iter().map(ToString::to_string).collect();
            refused("extrude", all.join("; "))
        })?;
        Ok(self.swept(made))
    }

    fn revolve(
        &mut self,
        outer: &Profile,
        holes: &[Profile],
        axis: [DVec2; 2],
        angle: Option<f64>,
    ) -> Result<ShapeKey, KernelError> {
        let (rings, tol) = region(outer, holes, "revolve")?;
        let frame = Frame::new(Point3::ORIGIN, Dir3::Z, Some(Dir3::X));
        let made = turn(&rings, &frame, axis.map(|p| Point2::new(p.x, p.y)), angle, tol);
        made.map(|made| self.swept(made)).map_err(|e| refused("revolve", e.to_string()))
    }

    fn wind(
        &mut self,
        outer: &Profile,
        holes: &[Profile],
        axis: [DVec2; 2],
        angle: f64,
        rise: f64,
    ) -> Result<ShapeKey, KernelError> {
        let (rings, tol) = region(outer, holes, "wind")?;
        let frame = Frame::new(Point3::ORIGIN, Dir3::Z, Some(Dir3::X));
        let made = wind(&rings, &frame, axis.map(|p| Point2::new(p.x, p.y)), angle, rise / angle, tol);
        made.map(|made| self.swept(made)).map_err(|e| refused("wind", e.to_string()))
    }

    fn carry(
        &mut self,
        outer: &Profile,
        holes: &[Profile],
        way: &[Segment],
        closed: bool,
    ) -> Result<ShapeKey, KernelError> {
        let (rings, tol) = region(outer, holes, "carry")?;
        let at = |p: DVec2| Point2::new(p.x, p.y);
        let path: Vec<_> = way.iter().map(|s| (at(s.start()), s.curve.way())).collect();
        let end = way.last().filter(|_| !closed).map(|s| at(s.end()));
        let frame = Frame::new(Point3::ORIGIN, Dir3::Z, Some(Dir3::X));
        let made = along(&rings, &path, end, &frame, tol);
        made.map(|made| self.swept(made)).map_err(|e| refused("carry", e.to_string()))
    }

    fn climb(
        &mut self,
        outer: &Profile,
        holes: &[Profile],
        way: &[Segment],
        [from, to]: [f64; 2],
    ) -> Result<ShapeKey, KernelError> {
        let (rings, tol) = region(outer, holes, "climb")?;
        let at = |p: DVec2| Point2::new(p.x, p.y);
        let path: Vec<_> = way.iter().map(|s| (at(s.start()), s.curve.way())).collect();
        let long: f64 = way.iter().map(|s| s.curve.length()).sum();
        let mut gone = 0.0;
        let mut heights = vec![from];
        for s in way {
            gone += s.curve.length();
            heights.push(from + (to - from) * (gone / long));
        }
        let frame = Frame::new(Point3::ORIGIN, Dir3::Z, Some(Dir3::X));
        let made = climb(&rings, &path, way.last().map(|s| at(s.end())), &heights, &frame, tol);
        made.map(|made| self.swept(made)).map_err(|e| refused("climb", e.to_string()))
    }

    fn loft(
        &mut self,
        outer: &Profile,
        holes: &[Profile],
        height: PositiveDepthMm,
        top: &Top,
    ) -> Result<ShapeKey, KernelError> {
        let (rings, tol) = region(outer, holes, "loft")?;
        let at = |p: &DVec2| Point2::new(p.x, p.y);
        let (frame, height) = (Frame::new(Point3::ORIGIN, Dir3::Z, Some(Dir3::X)), height.mm());
        let made = match top {
            Top::Corners(all) => {
                let ring: Vec<Point2> = all.iter().map(at).collect();
                loft(&rings, loft::Top::Rings(&[ring]), &frame, height, tol)
            }
            Top::Point(p) => loft(&rings, loft::Top::Point(at(p)), &frame, height, tol),
            Top::Lean(by) => taper(&rings, *by, &frame, height, tol),
        };
        made.map(|made| self.swept(made)).map_err(|e| refused("loft", e.to_string()))
    }

    fn roof(
        &mut self,
        outer: &Profile,
        holes: &[Profile],
        corners: &[[f64; 3]],
        faces: &[RoofFace],
    ) -> Result<ShapeKey, KernelError> {
        let (rings, tol) = region(outer, holes, "roof")?;
        let corners: Vec<(Point2, f64)> = corners.iter().map(|[x, y, up]| (Point2::new(*x, *y), *up)).collect();
        let pitch = |f: &RoofFace| Pitch { ring: f.side[0], span: f.side[1], run: f.run, loops: f.loops.clone() };
        let faces: Vec<Pitch> = faces.iter().map(pitch).collect();
        let made = roof(&rings, &corners, &faces, &Frame::new(Point3::ORIGIN, Dir3::Z, Some(Dir3::X)), tol);
        made.map(|made| self.swept(made)).map_err(|e| refused("roof", e.to_string()))
    }

    fn ground(&mut self, cover: &Cover, bottom: f64) -> Result<ShapeKey, KernelError> {
        let corners: Vec<Point3> = cover.corners.iter().map(|[x, y, z]| Point3::new(*x, *y, *z)).collect();
        let cover = crate::Cover { corners: &corners, faces: &cover.faces, sides: &cover.sides };
        let made = ground(&cover, bottom, Tol::RESOLUTION);
        made.map(|made| self.swept(made)).map_err(|e| refused("ground", e.to_string()))
    }

    fn pipe(&mut self, outer: &Profile, holes: &[Profile], way: &Way3) -> Result<ShapeKey, KernelError> {
        let (rings, tol) = region(outer, holes, "pipe")?;
        let made = piped(&rings, way.from, &way.runs, way.up, tol);
        made.map(|made| self.swept(made)).map_err(|e| refused("pipe", e.to_string()))
    }

    fn cut(&mut self, target: ShapeKey, tool: ShapeKey) -> Result<ShapeKey, KernelError> {
        let (of, by) = (self.get(target, "cut")?, self.get(tool, "cut")?);
        let made = self.joined(of, by, Join::Cut, "cut")?;
        // A face of the target in several pieces has no single successor, and the tool's own faces were no part of it.
        let whole = |s: &(Operand, usize)| made.sources.iter().filter(|o| *o == s).count() == 1;
        let source = |s: &(Operand, usize)| match s.0 {
            Operand::First if whole(s) => of.sources[s.1],
            _ => None,
        };
        let sources = made.sources.iter().map(source).collect();
        Ok(self.keep(made.body, sources))
    }

    fn combine(&mut self, first: ShapeKey, second: ShapeKey, how: Combine) -> Result<Combined, KernelError> {
        let (op, how) = match how {
            Combine::Join => ("join", Join::Union),
            Combine::Cut => ("cut", Join::Cut),
            Combine::Common => ("common", Join::Common),
        };
        let made = self.joined(self.get(first, op)?, self.get(second, op)?, how, op)?;
        let side = |s: Operand| match s {
            Operand::First => kernel::Operand::First,
            Operand::Second => kernel::Operand::Second,
        };
        let from = made.sources.iter().map(|(s, face)| (side(*s), *face)).collect();
        // What made each face the caller knows, from `from`.
        let sources = vec![None; made.sources.len()];
        Ok(Combined { shape: self.keep(made.body, sources), from })
    }

    fn shell(&mut self, shape: ShapeKey, thick: f64, open: &[usize]) -> Result<Combined, KernelError> {
        let body = &self.get(shape, "shell")?.body;
        let made = body.layer(thick, 0.0, open).map_err(|e| refused("shell", e.to_string()))?;
        let side = |s: Operand| if s == Operand::First { kernel::Operand::First } else { kernel::Operand::Second };
        let from = made.sources.iter().map(|(s, face)| (side(*s), *face)).collect();
        let sources = vec![None; made.sources.len()];
        Ok(Combined { shape: self.keep(made.body, sources), from })
    }

    fn ease(&mut self, shape: ShapeKey, face: usize, how: kernel::Ease) -> Result<kernel::Eased, KernelError> {
        let body = &self.get(shape, "ease")?.body;
        let round = body.joints().enumerate().filter(|(_, j)| j.faces.contains(&face));
        let how = match how {
            kernel::Ease::Round(size) => Ease::Round(size),
            kernel::Ease::Cut(size) => Ease::Cut(size),
        };
        let edges: Vec<usize> = round.map(|(i, _)| i).collect();
        let made = body.with_edges_eased(&edges, how).map_err(|e| refused("ease", e.to_string()))?;
        let from = made.sources.iter().map(|s| match s {
            From::Face(f) => vec![*f],
            From::Edge(two) => two.to_vec(),
            From::Corner(_) => vec![],
        });
        let from: Vec<Vec<usize>> = from.collect();
        let sources = vec![None; from.len()];
        Ok(kernel::Eased { shape: self.keep(made.body, sources), from })
    }

    fn place(&mut self, shape: ShapeKey, at: &Placement) -> Result<ShapeKey, KernelError> {
        let of = self.get(shape, "place")?;
        let body = of.body.placed(&standing(at)).map_err(|faults| {
            let all: Vec<String> = faults.iter().map(ToString::to_string).collect();
            KernelError::new(Code::InvalidResult, "place", all.join("; "))
        })?;
        let sources = of.sources.clone();
        Ok(self.keep(body, sources))
    }

    fn validate(&mut self, shape: ShapeKey) -> Result<Validity, KernelError> {
        // Only a body that has passed every check is ever kept.
        let body = &self.get(shape, "validate")?.body;
        let c = body.counts();
        let [shells, faces, edges, vertices] = [c.shells, c.faces, c.edges, c.vertices].map(|n| n as u32);
        Ok(Validity {
            valid: true,
            solids: body.solids() as u32,
            shells,
            closed_shells: shells,
            faces,
            edges,
            vertices,
        })
    }

    fn mass(&mut self, shape: ShapeKey) -> Result<MassProps, KernelError> {
        let m = self.get(shape, "mass")?.body.measures();
        Ok(MassProps { volume_mm3: m.volume, surface_area_mm2: m.area, centroid: xyz(m.centroid) })
    }

    fn bounds(&mut self, shape: ShapeKey) -> Result<Bounds, KernelError> {
        let b = self.get(shape, "bounds")?.body.bounds();
        Ok(Bounds { min: xyz(b.min), max: xyz(b.max) })
    }

    fn edges(&mut self, shape: ShapeKey) -> Result<Vec<EdgeInfo>, KernelError> {
        let b = &self.get(shape, "edges")?.body;
        let info = |j: Joint| {
            let [p, q] = j.ends.map(|v| b.vertices[v].at);
            match j.arc.map(|a| &b.arcs[a].curve) {
                Some(Course::Round(arc)) => edge(p, q, Some(arc)),
                Some(Course::Oval(arc)) => bowed(p, q, arc),
                Some(Course::Fitted(f)) => EdgeInfo {
                    kind: CurveKind::Other("fitted".into()),
                    mid: xyz(f.middle()),
                    length: f.length(),
                    ..line(p, q)
                },
                _ => line(p, q),
            }
        };
        Ok(b.joints().map(info).collect())
    }

    fn section(&mut self, shape: ShapeKey, plane: &SectionPlane) -> Result<Vec<SectionLoop>, KernelError> {
        let body = &self.get(shape, "section")?.body;
        let ([x, y, z], [i, j, k]) = (plane.origin, plane.normal);
        let normal = Dir3::new(Vec3::new(i, j, k)).filter(|_| plane.origin.iter().all(|v| v.is_finite()));
        let refused = |detail: String| KernelError::new(Code::InvalidInput, "section", detail);
        let normal = normal.ok_or_else(|| refused(format!("no plane: {plane:?}")))?;
        let cut = body.section(&Plane::new(Point3::new(x, y, z), normal)).map_err(|e| match e {
            Unclear::Corners { .. } => refused(e.to_string()),
            Unclear::Steep { .. } => KernelError::new(Code::Unsupported, "section", e.to_string()),
        })?;
        let closed = |l: &CutLoop| {
            let to = l.points.iter().cycle().skip(1);
            let pieces = l.points.iter().zip(to).zip(&l.arcs);
            let piece = |((a, b), arc): ((&Point3, &Point3), &Option<CutArc>)| match arc {
                None => line(*a, *b),
                Some(CutArc::Round(arc)) => edge(*a, *b, Some(arc)),
                Some(CutArc::Oval(arc)) => bowed(*a, *b, arc),
                Some(CutArc::Bent(by)) => {
                    let flat = |p: Point3| Plane::new(*a, normal).to_uv(p);
                    let way = Way::Cubic { a: flat(by[0]), b: flat(by[1]) };
                    EdgeInfo {
                        kind: CurveKind::Cubic { near: xyz(by[0]), far: xyz(by[1]) },
                        mid: xyz(a.lerp(*b, 0.5).lerp(by[0].lerp(by[1], 0.5), 0.75)),
                        length: Free::through(flat(*a), way, flat(*b)).length(),
                        ..line(*a, *b)
                    }
                }
            };
            SectionLoop { closed: true, edges: pieces.map(piece).collect() }
        };
        Ok(cut.loops.iter().map(closed).collect())
    }

    fn holds(&mut self, shape: ShapeKey, [x, y, z]: [f64; 3]) -> Result<Option<bool>, KernelError> {
        Ok(self.get(shape, "holds")?.body.contains(Point3::new(x, y, z)))
    }

    fn stand(&mut self, shapes: [(ShapeKey, Placement); 2]) -> Result<Standing, KernelError> {
        let body = |(shape, at): (ShapeKey, Placement)| {
            let moved = self.get(shape, "stand")?.body.placed(&standing(&at));
            moved.map_err(|f| refused("stand", f.first().map_or_else(String::new, ToString::to_string)))
        };
        let [first, second] = shapes.map(body);
        let (first, second) = (first?, second?);
        let found = stand(&first, &second).ok_or_else(|| refused("stand", "a solid cannot be drawn".into()))?;
        let point = |p: Point3| [p.x, p.y, p.z];
        Ok(match found {
            Stand::Apart(gap) => Standing::Apart { distance: gap.distance, at: gap.at.map(point) },
            Stand::Touching(gap) => Standing::Touching { at: point(gap.at[0]) },
            Stand::Clashing(both) => Standing::Clashing { volume_mm3: both.body.measures().volume },
            Stand::Unjudged(why) => Standing::Unjudged(why.to_string()),
        })
    }

    fn seen(&mut self, shapes: &[Shown], view: &Placement) -> Result<Vec<SeenLine>, NotSeen> {
        Ok(self.seen_on(shapes, view, &mut Effort::all())?.expect("all of it is done"))
    }

    fn seen_on(
        &mut self,
        shapes: &[Shown],
        view: &Placement,
        effort: &mut Effort,
    ) -> Result<Option<Vec<SeenLine>>, NotSeen> {
        let lines =
            self.looked("seen", shapes, view, |scene, bodies| scene.look_on(bodies, |shown| shown.clear, effort))?;
        let line = |l: crate::seen::Seen| SeenLine {
            of: l.body,
            faces: l.faces,
            ends: l.ends,
            course: l.span,
            depth: l.depth,
            hidden: l.hidden,
        };
        Ok(lines.map(|lines| lines.into_iter().map(line).collect()))
    }

    fn behind(
        &mut self,
        shapes: &[Shown],
        view: &Placement,
        lines: &[LaidLine],
    ) -> Result<Vec<Vec<[f64; 2]>>, NotSeen> {
        let laid = |l: &LaidLine| Laid { ends: l.ends, span: l.course, depth: l.depth };
        let lines: Vec<Laid> = lines.iter().map(laid).collect();
        self.looked("behind", shapes, view, |scene, bodies| scene.behind(bodies, |shown| shown.clear, &lines))
    }

    fn tessellate(&mut self, shape: ShapeKey, by: Deflection) -> Result<DisplayMesh, KernelError> {
        let body = &self.get(shape, "tessellate")?.body;
        let drawn = body.draw(body.looked_at(Fineness { bow: by.linear_mm, turn: by.angular_rad }));
        let drawn = drawn.ok_or_else(|| {
            KernelError::new(Code::Unsupported, "tessellate", "arcs so close that their chords cross")
        })?;
        let mut mesh = DisplayMesh::default();
        // Each face has points of its own, since each has its own normals.
        for f in &drawn.faces {
            let first = mesh.positions.len() as u32;
            mesh.positions.extend(f.points.iter().map(|p| single(xyz(*p))));
            mesh.normals.extend(f.normals.iter().map(|n| single([n.vec().x, n.vec().y, n.vec().z])));
            mesh.face_starts.push(mesh.triangles.len() as u32);
            mesh.triangles.extend(f.triangles.iter().map(|t| t.map(|i| first + i as u32)));
        }
        mesh.edges = drawn.edges.iter().map(|e| e.iter().map(|p| single(xyz(*p))).collect()).collect();
        mesh.edge_faces = body.joints().map(|j| j.faces.map(|f| f as u32)).collect();
        mesh.check().map_err(|e| KernelError::new(Code::InvalidResult, "tessellate", e))?;
        Ok(mesh)
    }

    fn faces(&mut self, shape: ShapeKey) -> Result<Vec<FaceInfo>, KernelError> {
        let s = self.get(shape, "faces")?;
        let info = |(i, source): (usize, &Option<FaceSource>)| {
            let surface = match s.body.faces[i].surface {
                crate::draft::Surface::Plane(p) => {
                    let n = p.normal().vec();
                    Surface::Plane { origin: xyz(p.origin()), normal: [n.x, n.y, n.z] }
                }
                crate::draft::Surface::Cylinder(c) => {
                    let n = c.axis.z().vec();
                    Surface::Cylinder { origin: xyz(c.axis.origin), axis: [n.x, n.y, n.z], radius: c.radius }
                }
                crate::draft::Surface::Turned(t) => Surface::Other(t.meridian.name().into()),
                crate::draft::Surface::Rising(_) => Surface::Other("rising".into()),
            };
            FaceInfo { surface, area_mm2: s.body.face_area(i).unwrap_or_default(), source: *source }
        };
        Ok(s.sources.iter().enumerate().map(info).collect())
    }

    fn step(&mut self, title: &str, when: &str, parts: &[StepPart]) -> Result<String, KernelError> {
        let places: Vec<Vec<Transform>> = parts.iter().map(|p| p.places.iter().map(standing).collect()).collect();
        let mut all = vec![];
        for (p, places) in parts.iter().zip(&places) {
            let body = &self.get(p.shape, "step")?.body;
            all.push(Exported { name: p.name, body, faces: p.faces, places });
        }
        step(title, when, &all).map_err(|f| refused("step", f.first().map_or_else(String::new, ToString::to_string)))
    }

    fn write_step(&mut self, _: ShapeKey, _: &Path, _: LengthUnit) -> Result<StepWrite, KernelError> {
        unsupported("write_step", "writing to a disk; `step` gives the text")
    }

    fn read_step(&mut self, _: &Path) -> Result<StepRead, KernelError> {
        unsupported("read_step", "reading an exchange file")
    }

    fn release(&mut self, shape: ShapeKey) {
        self.shapes.remove(&shape.0);
    }
}
