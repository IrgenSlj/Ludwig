//! The exact-kernel boundary.
//!
//! A kernel adapter owns every native shape. Callers hold [`ShapeKey`]s: small
//! transient keys into the adapter's own store, valid only for the adapter that
//! issued them and never persisted. Inputs are validated Ludwig types; outputs
//! are plain measured values and typed errors.

use std::fmt;
use std::path::Path;

use ludwig_math::area::Span;
use ludwig_math::curve::Way3;
use ludwig_math::effort::Effort;
use ludwig_math::vec::Point2;

use crate::DVec2;
use crate::placement::Placement;
use crate::profile::{Profile, Segment};
use crate::units::{LengthUnit, PositiveDepthMm};

/// Transient key to a shape held by one adapter instance. Never persisted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ShapeKey(pub u32);

/// What is linked and what it may be used for.
#[derive(Debug, Clone, PartialEq)]
pub struct BackendInfo {
    /// Adapter name used on the command line (`ludwig`, `occt`).
    pub name: String,
    /// Kernel product and version as reported by the linked library.
    pub kernel_version: String,
    /// Where the native package came from (path, package manager version).
    pub package: String,
    /// Whether results from this adapter may count as kernel qualification evidence.
    pub qualifies: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KernelErrorCode {
    /// The backend was requested but is not built into this binary or not installed.
    BackendUnavailable,
    /// The adapter refused the input before calling the kernel.
    InvalidInput,
    /// The kernel reported that the operation did not complete.
    OperationFailed,
    /// The kernel returned a shape that failed post-operation validation.
    InvalidResult,
    /// A native exception was caught at the boundary.
    NativeException,
    Io,
    Unsupported,
}

impl KernelErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::BackendUnavailable => "backend_unavailable",
            Self::InvalidInput => "kernel_invalid_input",
            Self::OperationFailed => "kernel_operation_failed",
            Self::InvalidResult => "kernel_invalid_result",
            Self::NativeException => "kernel_native_exception",
            Self::Io => "kernel_io",
            Self::Unsupported => "kernel_unsupported",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct KernelError {
    pub code: KernelErrorCode,
    pub operation: String,
    pub detail: String,
}

impl KernelError {
    pub fn new(code: KernelErrorCode, operation: &str, detail: impl Into<String>) -> Self {
        Self { code, operation: operation.to_owned(), detail: detail.into() }
    }
}

impl fmt::Display for KernelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} in {}: {}", self.code.as_str(), self.operation, self.detail)
    }
}

impl std::error::Error for KernelError {}

/// Topology summary and the kernel's own validity verdict.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Validity {
    pub valid: bool,
    pub solids: u32,
    pub shells: u32,
    pub closed_shells: u32,
    pub faces: u32,
    pub edges: u32,
    pub vertices: u32,
}

impl Validity {
    /// One valid solid bounded by closed shells.
    pub fn is_single_closed_solid(&self) -> bool {
        self.valid && self.solids == 1 && self.shells >= 1 && self.closed_shells == self.shells
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MassProps {
    pub volume_mm3: f64,
    pub surface_area_mm2: f64,
    pub centroid: [f64; 3],
}

/// How the adapter obtains mass properties and bounds. Solid validation is separate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeasurementMethod {
    Brep,
    Tessellation,
    Unspecified,
}

impl MeasurementMethod {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Brep => "brep",
            Self::Tessellation => "tessellation",
            Self::Unspecified => "unspecified",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounds {
    pub min: [f64; 3],
    pub max: [f64; 3],
}

/// What an edge follows from its start to its end.
#[derive(Debug, Clone, PartialEq)]
pub enum CurveKind {
    Line,
    Circle {
        center: [f64; 3],
        radius: f64,
    },
    /// By its half axes: it runs from the long one to the short one.
    Ellipse {
        center: [f64; 3],
        long: [f64; 3],
        short: [f64; 3],
    },
    /// By its two control points: it leaves its start towards the near one and comes to its end from the far one.
    Cubic {
        near: [f64; 3],
        far: [f64; 3],
    },
    /// A curve the kernel only gives a name.
    Other(String),
}

impl CurveKind {
    pub fn radius(&self) -> Option<f64> {
        if let Self::Circle { radius, .. } = self { Some(*radius) } else { None }
    }

    /// The same where a part stands: `p` places a point and `v` turns a direction.
    pub fn placed(&self, p: impl Fn([f64; 3]) -> [f64; 3], v: impl Fn([f64; 3]) -> [f64; 3]) -> Self {
        match *self {
            Self::Line => Self::Line,
            Self::Circle { center, radius } => Self::Circle { center: p(center), radius },
            Self::Ellipse { center, long, short } => {
                Self::Ellipse { center: p(center), long: v(long), short: v(short) }
            }
            Self::Cubic { near, far } => Self::Cubic { near: p(near), far: p(far) },
            Self::Other(ref name) => Self::Other(name.clone()),
        }
    }

    pub fn as_str(&self) -> &str {
        match self {
            Self::Line => "line",
            Self::Circle { .. } => "circle",
            Self::Ellipse { .. } => "ellipse",
            Self::Cubic { .. } => "cubic",
            Self::Other(s) => s,
        }
    }
}

/// An edge as the kernel reports it, oriented along its use.
#[derive(Debug, Clone, PartialEq)]
pub struct EdgeInfo {
    pub kind: CurveKind,
    pub start: [f64; 3],
    pub mid: [f64; 3],
    pub end: [f64; 3],
    pub length: f64,
}

/// A connected chain of section edges in traversal order.
#[derive(Debug, Clone, PartialEq)]
pub struct SectionLoop {
    pub closed: bool,
    pub edges: Vec<EdgeInfo>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SectionPlane {
    pub origin: [f64; 3],
    pub normal: [f64; 3],
}

#[derive(Debug, Clone, PartialEq)]
pub struct StepWrite {
    pub bytes: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StepRead {
    pub shape: ShapeKey,
    pub roots: u32,
    /// Length unit names the reader found in the file.
    pub file_length_units: Vec<String>,
    /// What the file calls its products and its faces, in the file's order.
    pub products: Vec<String>,
    pub faces: Vec<String>,
}

/// One part for an exchange file: what it is called, its solid, what each of its faces is called, and where it stands.
pub struct StepPart<'a> {
    pub name: &'a str,
    pub shape: ShapeKey,
    pub faces: &'a [String],
    pub places: &'a [Placement],
}

/// A face's carrier surface in the shape's model coordinates.
#[derive(Debug, Clone, PartialEq)]
pub enum Surface {
    /// `normal` points out of the solid.
    Plane {
        origin: [f64; 3],
        normal: [f64; 3],
    },
    Cylinder {
        origin: [f64; 3],
        axis: [f64; 3],
        radius: f64,
    },
    Other(String),
}

/// What made a face of a swept or turned solid, in the caller's own numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FaceSource {
    /// The region where it lies: the base.
    Start,
    /// The region at the full depth, or at the end of its turn.
    End,
    /// A segment of a profile, by its place in it: profile 0 is the outline, then the holes in order.
    Side { profile: usize, segment: usize },
    /// The other half of what a segment makes when it goes all the way round.
    Back { profile: usize, segment: usize },
    /// What a segment makes along one piece of the path it was carried along, by the piece's place in that. A piece that goes far
    /// round is made of several faces, all of this one source.
    Along { profile: usize, segment: usize, piece: usize },
}

/// One face, in the order [`DisplayMesh::face_starts`] uses.
#[derive(Debug, Clone, PartialEq)]
pub struct FaceInfo {
    pub surface: Surface,
    pub area_mm2: f64,
    /// What made the face, when the kernel keeps track of it.
    pub source: Option<FaceSource>,
}

/// Bounds on a display tessellation's deviation from the exact surface.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Deflection {
    /// Largest chord-to-surface distance, mm.
    pub linear_mm: f64,
    /// Largest angle between adjacent facet normals along a curve, radians.
    pub angular_rad: f64,
}

/// A disposable single-precision display mesh in the shape's model
/// coordinates. Never used for measurement; regenerate it from the shape.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DisplayMesh {
    pub positions: Vec<[f32; 3]>,
    /// One unit normal per position, pointing out of the solid.
    pub normals: Vec<[f32; 3]>,
    /// Counter-clockwise seen from outside.
    pub triangles: Vec<[u32; 3]>,
    /// One polyline per boundary edge, for outline drawing.
    pub edges: Vec<Vec<[f32; 3]>>,
    /// First triangle of each face, in [`KernelAdapter::faces`] order. Empty
    /// when the adapter cannot attribute triangles to faces.
    pub face_starts: Vec<u32>,
    /// The two faces each edge bounds (`u32::MAX` for none); empty, or one
    /// entry per edge.
    pub edge_faces: Vec<[u32; 2]>,
}

impl DisplayMesh {
    /// Checks the invariants a renderer relies on: one normal per position,
    /// every index in range and every coordinate finite.
    pub fn check(&self) -> Result<(), String> {
        if self.normals.len() != self.positions.len() {
            return Err(format!("{} normals for {} positions", self.normals.len(), self.positions.len()));
        }
        let n = self.positions.len() as u64;
        if let Some(t) = self.triangles.iter().find(|t| t.iter().any(|&i| u64::from(i) >= n)) {
            return Err(format!("triangle {t:?} indexes past {n} positions"));
        }
        let tris = self.triangles.len() as u64;
        if self.face_starts.windows(2).any(|w| w[0] > w[1])
            || self.face_starts.last().is_some_and(|&l| u64::from(l) > tris)
            || self.face_starts.first().is_some_and(|&f| f != 0)
        {
            return Err("face starts are not ascending within the triangles".into());
        }
        if !self.edge_faces.is_empty() && self.edge_faces.len() != self.edges.len() {
            return Err(format!("{} edge adjacencies for {} edges", self.edge_faces.len(), self.edges.len()));
        }
        let faces = self.face_starts.len() as u32;
        if self.edge_faces.iter().flatten().any(|&f| f != u32::MAX && f >= faces) {
            return Err("an edge names a face past the face list".into());
        }
        let finite = |p: &[f32; 3]| p.iter().all(|c| c.is_finite());
        if !self.positions.iter().chain(&self.normals).chain(self.edges.iter().flatten()).all(finite) {
            return Err("non-finite coordinate".into());
        }
        Ok(())
    }
}

/// What to make of two shapes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Combine {
    /// What is in either.
    Join,
    /// The first without the second.
    Cut,
    /// What is in both.
    Common,
}

/// Which of two combined shapes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operand {
    First,
    Second,
}

/// The shape made of two, and for each of its faces the face it is a part of, by its place in [`KernelAdapter::faces`]
/// of that shape. `from` is empty when the kernel cannot say.
#[derive(Debug, Clone, PartialEq)]
pub struct Combined {
    pub shape: ShapeKey,
    pub from: Vec<(Operand, usize)>,
}

/// What becomes of an edge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Ease {
    /// A round of this radius, mm.
    Round(f64),
    /// A slope that begins this far from the edge on both sides, mm.
    Cut(f64),
}

/// A shape with eased edges, and for each of its faces the faces of the old one it comes of, by their place in
/// [`KernelAdapter::faces`]: itself alone, or the two an eased edge lay between. A corner names none.
#[derive(Debug, Clone, PartialEq)]
pub struct Eased {
    pub shape: ShapeKey,
    pub from: Vec<Vec<usize>>,
}

/// A shape where it stands in a view.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shown {
    pub shape: ShapeKey,
    pub at: Placement,
    /// What stands behind it is seen through it, as through glass.
    pub clear: bool,
}

/// One line of a view, straight or bent, seen or hidden all along.
#[derive(Debug, Clone, PartialEq)]
pub struct SeenLine {
    /// Which of the shapes asked for, and the two faces of it that the line lies between, by their place in
    /// [`KernelAdapter::faces`]. Where a round face turns away it names that face twice.
    pub of: usize,
    pub faces: [usize; 2],
    /// In the view's own x and y.
    pub ends: [Point2; 2],
    /// How it goes from the one to the other: straight, or along a circle or an ellipse.
    pub course: Span,
    /// How far before the plane of the view it lies, less than 0 behind it, where all of it lies as far.
    pub depth: Option<f64>,
    pub hidden: bool,
}

/// A line that someone drew in a view, as it lies there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LaidLine {
    /// In the view's own x and y.
    pub ends: [Point2; 2],
    pub course: Span,
    /// How far before the plane of the view each end lies. A bent line lies as far all along.
    pub depth: [f64; 2],
}

/// How two shapes stand to each other, and at which two points when they do not overlap. Lengths are in mm.
#[derive(Debug, Clone, PartialEq)]
pub enum Standing {
    Apart {
        distance: f64,
        at: [[f64; 3]; 2],
    },
    Touching {
        at: [f64; 3],
    },
    /// They take up the same room: this much of it.
    Clashing {
        volume_mm3: f64,
    },
    /// They meet, and why no more is known.
    Unjudged(String),
}

/// Why shapes cannot be drawn from a side, and which of them is the cause.
#[derive(Debug, Clone, PartialEq)]
pub struct NotSeen {
    pub of: Option<usize>,
    pub why: KernelError,
}

/// How far the cutter of a hole reaches past both ends of the prism it cuts, mm.
const CUTTER_OVERSHOOT_MM: f64 = 1.0;

/// Where a region goes that goes straight up.
#[derive(Clone, Debug, PartialEq)]
pub enum Top {
    /// To a corner for each corner of its outline, in the same order; or to another number of them, either way round, where neither
    /// outline has an inward one. A face that a side of the upper one alone makes is the side of profile 1 then.
    Corners(Vec<DVec2>),
    /// All to this point.
    Point(DVec2),
    /// Every side leans into it by so many mm for each mm of the height, or out of it below zero.
    Lean(f64),
}

/// A face of a roof: what rises from one side of its region.
#[derive(Clone, Debug, PartialEq)]
pub struct RoofFace {
    /// The profile, the outline first and then the holes, and its segment.
    pub side: [usize; 2],
    /// How far it goes inward for each mm of height; nought stands upright.
    pub run: f64,
    /// Its outline counter-clockwise from outside, then its holes, as numbers of the roof's corners.
    pub loops: Vec<Vec<usize>>,
}

/// The surface of a piece of ground, as numbers of its corners.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cover {
    /// Each corner in the plan, and how high it lies. Those of the outline come first, in its order, to the bit.
    pub corners: Vec<[f64; 3]>,
    /// Each flat face, counter-clockwise as seen from above.
    pub faces: Vec<Vec<usize>>,
    /// For each side of the outline the corners along it, from its first one on; its last one begins the next side.
    pub sides: Vec<Vec<usize>>,
}

/// Narrow exact-geometry boundary. Implementations are thread-confined
/// unless they state otherwise; the engine owns IDs, edits and regeneration.
pub trait KernelAdapter {
    fn info(&self) -> BackendInfo;

    fn measurement_method(&self) -> MeasurementMethod {
        MeasurementMethod::Unspecified
    }

    /// Extrudes a validated profile in the XY plane at `base_z` along +Z.
    fn prism(&mut self, profile: &Profile, base_z: f64, depth: PositiveDepthMm) -> Result<ShapeKey, KernelError>;

    /// Boolean difference `target − tool`. Callers validate the result.
    fn cut(&mut self, target: ShapeKey, tool: ShapeKey) -> Result<ShapeKey, KernelError>;

    /// Both shapes made into one, neither changed. Callers validate the result.
    fn combine(&mut self, first: ShapeKey, second: ShapeKey, how: Combine) -> Result<Combined, KernelError> {
        match how {
            Combine::Cut => self.cut(first, second).map(|shape| Combined { shape, from: Vec::new() }),
            _ => Err(KernelError::new(KernelErrorCode::Unsupported, "combine", "this kernel only cuts")),
        }
    }

    /// Extrudes the region inside `outer` and outside every one of `holes` from `base_z` along +Z. Unless the kernel
    /// sweeps holes itself, this is a prism with one cut for each.
    fn extrude(
        &mut self,
        outer: &Profile,
        holes: &[Profile],
        base_z: f64,
        depth: PositiveDepthMm,
    ) -> Result<ShapeKey, KernelError> {
        let through = PositiveDepthMm::from_mm(depth.mm() + 2.0 * CUTTER_OVERSHOOT_MM)
            .map_err(|e| KernelError::new(KernelErrorCode::InvalidInput, "extrude", e.to_string()))?;
        let mut shape = self.prism(outer, base_z, depth)?;
        for hole in holes {
            let step = self.prism(hole, base_z - CUTTER_OVERSHOOT_MM, through).and_then(|tool| {
                let r = self.cut(shape, tool);
                self.release(tool);
                r
            });
            self.release(shape);
            shape = step?;
        }
        Ok(shape)
    }

    /// Turns the region inside `outer` and outside every one of `holes`, in the XY plane, about the line from the first
    /// point of `axis` to the second: by `angle` in radians, right-handed about it, or all the way.
    fn revolve(
        &mut self,
        _outer: &Profile,
        _holes: &[Profile],
        _axis: [DVec2; 2],
        _angle: Option<f64>,
    ) -> Result<ShapeKey, KernelError> {
        Err(KernelError::new(KernelErrorCode::Unsupported, "revolve", "this kernel does not turn profiles"))
    }

    /// The same by any `angle`, more than once round too, and on the way it goes `rise` mm along the axis, or back below zero.
    fn wind(
        &mut self,
        _outer: &Profile,
        _holes: &[Profile],
        _axis: [DVec2; 2],
        _angle: f64,
        _rise: f64,
    ) -> Result<ShapeKey, KernelError> {
        Err(KernelError::new(
            KernelErrorCode::Unsupported,
            "wind",
            "this kernel turns no profile that rises on the way",
        ))
    }

    /// Carries the region inside `outer` and outside every one of `holes` along `way`, lines and arcs in the XY plane that join, back to
    /// its start where it is `closed`. The region stands upright on it: its x goes to the right of the way as it runs, its y along +Z.
    fn carry(
        &mut self,
        _outer: &Profile,
        _holes: &[Profile],
        _way: &[Segment],
        _closed: bool,
    ) -> Result<ShapeKey, KernelError> {
        Err(KernelError::new(KernelErrorCode::Unsupported, "carry", "this kernel carries nothing along a path"))
    }

    /// The same along an open `way` that climbs evenly by its length, from the first of these `heights` to the second.
    fn climb(
        &mut self,
        _outer: &Profile,
        _holes: &[Profile],
        _way: &[Segment],
        _heights: [f64; 2],
    ) -> Result<ShapeKey, KernelError> {
        Err(KernelError::new(
            KernelErrorCode::Unsupported,
            "climb",
            "this kernel carries nothing along a path that climbs",
        ))
    }

    /// Carries the region inside `outer` and outside every one of `holes` along a way in space, square to it all along: seen along the
    /// way its x goes to the right, and its zero runs on it. Lines may meet in a corner; an arc or a helix goes on as the way came.
    fn pipe(&mut self, _outer: &Profile, _holes: &[Profile], _way: &Way3) -> Result<ShapeKey, KernelError> {
        Err(KernelError::new(KernelErrorCode::Unsupported, "pipe", "this kernel carries nothing along a way in space"))
    }

    /// Goes straight up from the region inside `outer` and outside every one of `holes`, in the XY plane, to `top`, `height` mm
    /// over it.
    fn loft(
        &mut self,
        _outer: &Profile,
        _holes: &[Profile],
        _height: PositiveDepthMm,
        _top: &Top,
    ) -> Result<ShapeKey, KernelError> {
        Err(KernelError::new(KernelErrorCode::Unsupported, "loft", "this kernel makes no loft"))
    }

    /// Stands over the region inside `outer` and outside every one of `holes`, in the XY plane, up to these faces, one for each side.
    /// Each corner of the region is one of `corners` to the bit.
    fn roof(
        &mut self,
        _outer: &Profile,
        _holes: &[Profile],
        _corners: &[[f64; 3]],
        _faces: &[RoofFace],
    ) -> Result<ShapeKey, KernelError> {
        Err(KernelError::new(KernelErrorCode::Unsupported, "roof", "this kernel makes no roof"))
    }

    /// Stands on a level `bottom` over an outline without holes, up to this cover.
    fn ground(&mut self, _cover: &Cover, _bottom: f64) -> Result<ShapeKey, KernelError> {
        Err(KernelError::new(KernelErrorCode::Unsupported, "ground", "this kernel makes no ground"))
    }

    /// What is left when `shape` is hollowed out to a wall `thick` mm wide, with none at the faces `open`. A face of the hollow
    /// comes of the second operand, by the face it runs along.
    fn shell(&mut self, _shape: ShapeKey, _thick: f64, _open: &[usize]) -> Result<Combined, KernelError> {
        Err(KernelError::new(KernelErrorCode::Unsupported, "shell", "this kernel hollows nothing out"))
    }

    /// Eases every edge round one face.
    fn ease(&mut self, _shape: ShapeKey, _face: usize, _how: Ease) -> Result<Eased, KernelError> {
        Err(KernelError::new(KernelErrorCode::Unsupported, "ease", "this kernel rounds no edges"))
    }

    /// An occurrence of `shape` under `placement`, sharing its geometry.
    fn place(&mut self, shape: ShapeKey, placement: &Placement) -> Result<ShapeKey, KernelError>;

    fn validate(&mut self, shape: ShapeKey) -> Result<Validity, KernelError>;
    fn mass(&mut self, shape: ShapeKey) -> Result<MassProps, KernelError>;
    fn bounds(&mut self, shape: ShapeKey) -> Result<Bounds, KernelError>;
    fn edges(&mut self, shape: ShapeKey) -> Result<Vec<EdgeInfo>, KernelError>;
    fn section(&mut self, shape: ShapeKey, plane: &SectionPlane) -> Result<Vec<SectionLoop>, KernelError>;

    /// Every line of the shapes where they stand, as seen from the plane of `view` along its z from above: its x to the
    /// right and its y up. What lies above the plane is cut away. A clear shape hides nothing but where it is cut.
    fn seen(&mut self, _shapes: &[Shown], _view: &Placement) -> Result<Vec<SeenLine>, NotSeen> {
        let why = KernelError::new(KernelErrorCode::Unsupported, "seen", "this kernel draws no view from a side");
        Err(NotSeen { of: None, why })
    }

    /// The same with no more than that `effort`: `None` where it was not enough, and asked again it goes on from there. A kernel that cannot
    /// stop does all of it.
    fn seen_on(
        &mut self,
        shapes: &[Shown],
        view: &Placement,
        _effort: &mut Effort,
    ) -> Result<Option<Vec<SeenLine>>, NotSeen> {
        self.seen(shapes, view).map(Some)
    }

    /// The stretches of each of these lines that lie behind the shapes as `view` shows them ([`KernelAdapter::seen`]), from 0 at its start
    /// to 1 at its end, in order. A line on a face lies before it.
    fn behind(
        &mut self,
        _shapes: &[Shown],
        _view: &Placement,
        _lines: &[LaidLine],
    ) -> Result<Vec<Vec<[f64; 2]>>, NotSeen> {
        let why = KernelError::new(KernelErrorCode::Unsupported, "behind", "this kernel draws no view from a side");
        Err(NotSeen { of: None, why })
    }

    /// How two shapes stand to each other where they are placed.
    fn stand(&mut self, _shapes: [(ShapeKey, Placement); 2]) -> Result<Standing, KernelError> {
        Err(KernelError::new(KernelErrorCode::Unsupported, "stand", "this kernel measures no distances"))
    }

    /// Whether a shape's solid holds a point; `None` for one on its surface, or too near that to tell.
    fn holds(&mut self, _shape: ShapeKey, _point: [f64; 3]) -> Result<Option<bool>, KernelError> {
        Err(KernelError::new(KernelErrorCode::Unsupported, "holds", "this kernel looks for no point"))
    }

    /// The parts as the text of one STEP file in mm, named `title` and made at `when` (`2026-12-23T12:00:00`).
    fn step(&mut self, _title: &str, _when: &str, _parts: &[StepPart]) -> Result<String, KernelError> {
        Err(KernelError::new(KernelErrorCode::Unsupported, "step", "this kernel writes no file of several parts"))
    }

    /// A display mesh of `shape` within `deflection`, for preview only.
    fn tessellate(&mut self, shape: ShapeKey, deflection: Deflection) -> Result<DisplayMesh, KernelError>;

    /// Every face's carrier surface, in the order the display mesh groups
    /// triangles by face.
    fn faces(&mut self, shape: ShapeKey) -> Result<Vec<FaceInfo>, KernelError>;

    /// Writes AP242 STEP in the given length unit.
    fn write_step(&mut self, shape: ShapeKey, path: &Path, unit: LengthUnit) -> Result<StepWrite, KernelError>;

    /// Reads STEP into millimetres.
    fn read_step(&mut self, path: &Path) -> Result<StepRead, KernelError>;

    fn release(&mut self, shape: ShapeKey);
}
