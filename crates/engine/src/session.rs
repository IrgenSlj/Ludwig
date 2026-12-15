//! The single writer of a document: revisions, undo/redo and the derived
//! exact shapes, measurements and display meshes.
//!
//! Every change goes through [`Session::apply`], [`Session::undo`] or
//! [`Session::redo`]. Each validates the next document, builds every part whose
//! geometry changed, and only then swaps it in, so a failure at any stage leaves
//! the committed revision, its shapes and its meshes untouched.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;

use ludwig_geometry::DVec3;
use ludwig_geometry::kernel::{
    BackendInfo, Deflection, DisplayMesh, KernelAdapter, KernelError, KernelErrorCode, MeasurementMethod, SectionLoop,
    SectionPlane, ShapeKey, StepWrite,
};
use ludwig_geometry::units::LengthUnit;
use serde::Serialize;

use crate::command::Command;
use crate::model::{CommandError, Document, EntityId, Part, PartGeometry};
use crate::naming;
use crate::section::{self, Axis, CutLoop, Occurrence, SectionView};

/// Display tessellation bounds, independent of the adapter's measurement method.
pub const DISPLAY_DEFLECTION: Deflection = Deflection { linear_mm: 0.05, angular_rad: 0.25 };

/// Undo depth. Documents are small; whole snapshots keep undo trivially exact.
const UNDO_LIMIT: usize = 200;

/// Measurements of one part definition, in mm.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PartReport {
    pub part: EntityId,
    pub volume_mm3: f64,
    pub area_mm2: f64,
    pub bounds_min: [f64; 3],
    pub bounds_max: [f64; 3],
    pub faces: u32,
    pub edges: u32,
    /// The kernel confirmed the solid's geometry, not only its topology.
    pub verified: bool,
    pub diagnostics: Vec<String>,
}

/// What a command did or, for a dry run, would do.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Outcome {
    /// The revision after the command; unchanged for a dry run.
    pub revision: u64,
    pub committed: bool,
    /// Parts whose geometry was rebuilt.
    pub rebuilt: Vec<EntityId>,
    pub parts: Vec<PartReport>,
}

#[derive(Clone)]
struct Built {
    def: Part,
    shape: ShapeKey,
    report: PartReport,
    mesh: Arc<DisplayMesh>,
    generation: u64,
    /// Generative names per kernel face; empty when the kernel cannot
    /// report face surfaces.
    names: Arc<Vec<Vec<String>>>,
}

struct Prepared {
    built: HashMap<EntityId, Built>,
    rebuilt: Vec<EntityId>,
    parts: Vec<PartReport>,
}

/// Same exact geometry; the name does not matter.
fn same_geometry(a: &Part, b: &Part) -> bool {
    a.outer == b.outer && a.depth_mm == b.depth_mm && a.openings == b.openings
}

fn kernel_error(e: KernelError) -> CommandError {
    CommandError::new(e.code.as_str(), e.to_string())
}

pub struct Session {
    doc: Document,
    revision: u64,
    undo: Vec<Document>,
    redo: Vec<Document>,
    kernel: Box<dyn KernelAdapter>,
    built: HashMap<EntityId, Built>,
}

impl Session {
    /// Validates and builds `doc` as revision 1.
    pub fn open(doc: Document, kernel: Box<dyn KernelAdapter>) -> Result<Self, CommandError> {
        doc.validate()?;
        let mut s =
            Self { doc: Document::empty(), revision: 0, undo: vec![], redo: vec![], kernel, built: HashMap::new() };
        let (built, _) = s.build_all(&doc)?;
        (s.doc, s.built, s.revision) = (doc, built, 1);
        Ok(s)
    }

    pub fn document(&self) -> &Document {
        &self.doc
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn backend(&self) -> BackendInfo {
        self.kernel.info()
    }

    pub fn measurement_method(&self) -> MeasurementMethod {
        self.kernel.measurement_method()
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Measurements for every part, in document order.
    pub fn reports(&self) -> Vec<PartReport> {
        self.doc.parts.iter().filter_map(|p| self.built.get(&p.id)).map(|b| b.report.clone()).collect()
    }

    pub fn mesh(&self, part: EntityId) -> Option<Arc<DisplayMesh>> {
        self.built.get(&part).map(|b| Arc::clone(&b.mesh))
    }

    /// The revision at which these mesh buffers were first installed in this session.
    pub fn mesh_generation(&self, part: EntityId) -> Option<u64> {
        self.built.get(&part).map(|built| built.generation)
    }

    /// Candidate names per face of `part`, in the mesh's face order; see
    /// [`crate::naming`].
    pub fn face_names(&self, part: EntityId) -> Option<Arc<Vec<Vec<String>>>> {
        self.built.get(&part).map(|b| Arc::clone(&b.names))
    }

    /// Validates `command` against revision `base` and commits it, or with
    /// `dry_run` reports what it would do and changes nothing.
    pub fn apply(&mut self, base: u64, command: &Command, dry_run: bool) -> Result<Outcome, CommandError> {
        self.check_base(base)?;
        let next = command.apply(&self.doc)?;
        let prepared = self.prepare(&next)?;
        if dry_run {
            for id in &prepared.rebuilt {
                self.kernel.release(prepared.built[id].shape);
            }
            return Ok(Outcome { revision: base, committed: false, rebuilt: prepared.rebuilt, parts: prepared.parts });
        }
        let (previous, outcome) = self.install(next, prepared);
        self.undo.push(previous);
        if self.undo.len() > UNDO_LIMIT {
            self.undo.remove(0);
        }
        self.redo.clear();
        Ok(outcome)
    }

    /// Restores the previous document as a new revision.
    pub fn undo(&mut self, base: u64) -> Result<Outcome, CommandError> {
        self.check_base(base)?;
        let prev =
            self.undo.last().cloned().ok_or_else(|| CommandError::new("nothing_to_undo", "undo stack is empty"))?;
        let prepared = self.prepare(&prev)?;
        let (current, outcome) = self.install(prev, prepared);
        self.undo.pop();
        self.redo.push(current);
        Ok(outcome)
    }

    /// Re-applies the last undone document as a new revision.
    pub fn redo(&mut self, base: u64) -> Result<Outcome, CommandError> {
        self.check_base(base)?;
        let next =
            self.redo.last().cloned().ok_or_else(|| CommandError::new("nothing_to_redo", "redo stack is empty"))?;
        let prepared = self.prepare(&next)?;
        let (current, outcome) = self.install(next, prepared);
        self.redo.pop();
        self.undo.push(current);
        Ok(outcome)
    }

    /// Writes one part's exact solid as STEP.
    pub fn export_step(&mut self, part: EntityId, path: &Path, unit: LengthUnit) -> Result<StepWrite, CommandError> {
        let shape =
            self.built.get(&part).ok_or_else(|| CommandError::new("unknown_part", format!("no part {part}")))?.shape;
        self.kernel.write_step(shape, path, unit).map_err(kernel_error)
    }

    /// The exact section of every instance by the plane `axis = offset_mm`.
    pub fn section(&mut self, axis: Axis, offset_mm: f64) -> Result<SectionView, CommandError> {
        if !offset_mm.is_finite() {
            return Err(CommandError::new("non_finite", "section offset is not finite"));
        }
        let n = axis.unit();
        let world = SectionPlane { origin: (n * offset_mm).to_array(), normal: n.to_array() };
        let tol = self.doc.policy.coincidence_tol_mm;
        // (part, local plane, loops in the part's frame) per distinct cut.
        let mut cuts: Vec<(EntityId, SectionPlane, Vec<SectionLoop>)> = Vec::new();
        let (mut loops, mut dimensions) = (Vec::new(), Vec::new());
        for inst in &self.doc.instances {
            let Some(built) = self.built.get(&inst.part) else { continue };
            let occ = Occurrence { instance: inst.id, part: inst.part, placement: inst.placement()? };
            let (lo, hi) = world_span(&occ, &built.report, n);
            if offset_mm < lo - tol || offset_mm > hi + tol {
                continue;
            }
            let local = section::local_plane(&occ.placement, &world);
            let seen = cuts.iter().position(|(p, pl, _)| *p == inst.part && section::same_plane(pl, &local, tol));
            let placed: Vec<CutLoop> = match seen {
                Some(i) => section::place_loops(&occ, &local, &cuts[i].2),
                None => {
                    let raw = self.kernel.section(built.shape, &local).map_err(kernel_error)?;
                    let placed = section::place_loops(&occ, &local, &raw);
                    dimensions.extend(section::dimensions(&placed));
                    cuts.push((inst.part, local, raw));
                    placed
                }
            };
            loops.extend(placed);
        }
        let exact = loops.iter().flat_map(|l| &l.edges).all(|e| e.kind != section::EdgeKind::Other);
        Ok(SectionView { axis, offset_mm, loops, dimensions, exact })
    }

    fn check_base(&self, base: u64) -> Result<(), CommandError> {
        if base != self.revision {
            return Err(CommandError::new(
                "stale_revision",
                format!("based on revision {base}, document is at {}", self.revision),
            ));
        }
        Ok(())
    }

    fn prepare(&mut self, next: &Document) -> Result<Prepared, CommandError> {
        next.validate()?;
        let (built, rebuilt) = self.build_all(next)?;
        let parts = next.parts.iter().filter_map(|p| built.get(&p.id)).map(|b| b.report.clone()).collect();
        Ok(Prepared { built, rebuilt, parts })
    }

    fn install(&mut self, mut next: Document, prepared: Prepared) -> (Document, Outcome) {
        let Prepared { built, rebuilt, parts } = prepared;
        let keep: HashSet<ShapeKey> = built.values().map(|b| b.shape).collect();
        for old in self.built.values().filter(|b| !keep.contains(&b.shape)) {
            self.kernel.release(old.shape);
        }
        // Even a restored snapshot inherits the committed allocator's high-water mark.
        next.next_id = next.next_id.max(self.doc.next_id);
        let previous = std::mem::replace(&mut self.doc, next);
        self.built = built;
        self.revision += 1;
        (previous, Outcome { revision: self.revision, committed: true, rebuilt, parts })
    }

    /// Builds every part of `doc` whose geometry differs from the committed
    /// build; reuses the rest. On failure releases what it created.
    fn build_all(&mut self, doc: &Document) -> Result<(HashMap<EntityId, Built>, Vec<EntityId>), CommandError> {
        let (mut out, mut rebuilt) = (HashMap::new(), Vec::new());
        for part in &doc.parts {
            if let Some(b) = self.built.get(&part.id).filter(|b| same_geometry(&b.def, part)) {
                out.insert(part.id, Built { def: part.clone(), ..b.clone() });
                continue;
            }
            match build(self.kernel.as_mut(), doc, part) {
                Ok(b) => {
                    rebuilt.push(part.id);
                    out.insert(part.id, Built { generation: self.revision + 1, ..b });
                }
                Err(e) => {
                    for id in &rebuilt {
                        self.kernel.release(out[id].shape);
                    }
                    return Err(e);
                }
            }
        }
        Ok((out, rebuilt))
    }
}

/// The occurrence's extent along `n`, from its part's exact bounds.
fn world_span(occ: &Occurrence, report: &PartReport, n: DVec3) -> (f64, f64) {
    (0..8).fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), c| {
        let corner = DVec3::from_array(std::array::from_fn(|k| {
            if c >> k & 1 == 1 { report.bounds_max[k] } else { report.bounds_min[k] }
        }));
        let d = occ.placement.transform_point(corner).dot(n);
        (lo.min(d), hi.max(d))
    })
}

/// Extrudes the outline, cuts each opening and measures the result.
fn build(kernel: &mut dyn KernelAdapter, doc: &Document, part: &Part) -> Result<Built, CommandError> {
    let g = doc.geometry(part)?;
    let mut shape = kernel.prism(&g.outer, 0.0, g.depth).map_err(kernel_error)?;
    for (profile, z, depth) in &g.cutters {
        let step = kernel.prism(profile, *z, *depth).and_then(|tool| {
            let r = kernel.cut(shape, tool);
            kernel.release(tool);
            r
        });
        kernel.release(shape);
        shape = step.map_err(kernel_error)?;
    }
    measure(kernel, shape, part, &g, doc.policy.coincidence_tol_mm).inspect_err(|_| kernel.release(shape))
}

fn measure(
    kernel: &mut dyn KernelAdapter,
    shape: ShapeKey,
    part: &Part,
    g: &PartGeometry,
    tol: f64,
) -> Result<Built, CommandError> {
    let v = kernel.validate(shape).map_err(kernel_error)?;
    if v.solids != 1 || v.closed_shells != v.shells || v.shells == 0 {
        return Err(CommandError::new(
            "kernel_invalid_result",
            format!("part {} is not one closed solid: {v:?}", part.id),
        ));
    }
    let mut diagnostics = Vec::new();
    if !v.valid {
        diagnostics.push("the kernel could not verify this solid's geometry".to_owned());
    }
    let mass = kernel.mass(shape).map_err(kernel_error)?;
    let bounds = kernel.bounds(shape).map_err(kernel_error)?;
    let mesh = kernel.tessellate(shape, DISPLAY_DEFLECTION).map_err(kernel_error)?;
    let names = match kernel.faces(shape) {
        Ok(faces) => naming::name_faces(g, &faces, tol),
        Err(e) if e.code == KernelErrorCode::Unsupported => Vec::new(),
        Err(e) => return Err(kernel_error(e)),
    };
    if names.iter().any(|n| n.len() != 1) {
        diagnostics.push(format!(
            "{} of {} faces have no single generative name",
            names.iter().filter(|n| n.len() != 1).count(),
            names.len()
        ));
    }
    let report = PartReport {
        part: part.id,
        volume_mm3: mass.volume_mm3,
        area_mm2: mass.surface_area_mm2,
        bounds_min: bounds.min,
        bounds_max: bounds.max,
        faces: v.faces,
        edges: v.edges,
        verified: v.valid,
        diagnostics,
    };
    Ok(Built { def: part.clone(), shape, report, mesh: Arc::new(mesh), generation: 0, names: Arc::new(names) })
}
