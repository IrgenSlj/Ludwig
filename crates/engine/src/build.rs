//! One solid from its checked region: swept, checked by the kernel, measured, meshed, and each face traced to what
//! made it.

use std::sync::Arc;

use ludwig_geometry::kernel::{
    Bounds, Deflection, DisplayMesh, EdgeInfo, FaceSource, KernelAdapter, KernelError, KernelErrorCode, MassProps,
    ShapeKey, Validity,
};

use crate::naming;
use crate::region::{How, PartGeometry, Refusal};

/// Display tessellation bounds, independent of the adapter's measurement method.
pub const DISPLAY_DEFLECTION: Deflection = Deflection { linear_mm: 0.05, angular_rad: 0.25 };

/// A built solid. Whoever holds it releases `shape`.
#[derive(Clone)]
pub(crate) struct Solid {
    pub shape: ShapeKey,
    pub validity: Validity,
    pub mass: MassProps,
    pub bounds: Bounds,
    pub mesh: Arc<DisplayMesh>,
    /// Its edges as the kernel has them, in the mesh's order.
    pub edges: Vec<EdgeInfo>,
    /// What may have made each face, in the mesh's order; empty when the kernel cannot report its faces.
    pub faces: Vec<Vec<FaceSource>>,
    pub diagnostics: Vec<String>,
}

pub(crate) fn kernel_error(e: KernelError) -> Refusal {
    Refusal::new(e.code.as_str(), e.to_string())
}

/// Extrudes or turns the outline with its openings and measures the result. `called` names the part in a refusal.
pub(crate) fn solid(
    kernel: &mut dyn KernelAdapter,
    g: &PartGeometry,
    called: &dyn std::fmt::Display,
    tol: f64,
) -> Result<Solid, Refusal> {
    let shape = match &g.how {
        How::Depth(depth) => kernel.extrude(&g.outer, &g.openings, 0.0, *depth),
        How::Turn { axis, angle } => kernel.revolve(&g.outer, &g.openings, *axis, *angle),
        How::Wind { axis, angle, rise } => kernel.wind(&g.outer, &g.openings, *axis, *angle, *rise),
        How::Along { way, closed } => kernel.carry(&g.outer, &g.openings, way, *closed),
        How::Climb { way, heights } => kernel.climb(&g.outer, &g.openings, way, *heights),
        How::Pipe(way) => kernel.pipe(&g.outer, &g.openings, way),
        How::Roof { corners, faces } => kernel.roof(&g.outer, &g.openings, corners, faces),
        How::Ground { cover, bottom } => kernel.ground(cover, *bottom),
        How::Loft { height, top } => kernel.loft(&g.outer, &g.openings, *height, top),
    };
    let shape = shape.map_err(kernel_error)?;
    let mut faced = || {
        let mut solid = measure(kernel, shape, called, false)?;
        solid.faces = match kernel.faces(shape) {
            Ok(faces) => naming::sources(g, &faces, tol),
            Err(e) if e.code == KernelErrorCode::Unsupported => Vec::new(),
            Err(e) => return Err(kernel_error(e)),
        };
        solid.diagnostics.extend(nameless(&solid.faces));
        Ok(solid)
    };
    let made = faced();
    made.inspect_err(|_| kernel.release(shape))
}

/// What there is to say when some faces have no name of their own.
pub(crate) fn nameless<T>(faces: &[Vec<T>]) -> Option<String> {
    let unnamed = faces.iter().filter(|f| f.len() != 1).count();
    (unnamed > 0).then(|| format!("{unnamed} of {} faces have no single generative name", faces.len()))
}

/// Checks and measures a shape, its faces not named yet. Only what was cut may be in several `pieces`.
pub(crate) fn measure(
    kernel: &mut dyn KernelAdapter,
    shape: ShapeKey,
    called: &dyn std::fmt::Display,
    pieces: bool,
) -> Result<Solid, Refusal> {
    let v = kernel.validate(shape).map_err(kernel_error)?;
    if v.solids == 0 || v.solids > 1 && !pieces || v.closed_shells != v.shells || v.shells == 0 {
        return Err(Refusal::new("kernel_invalid_result", format!("part {called} is not one closed solid: {v:?}")));
    }
    let mut diagnostics = Vec::new();
    if !v.valid {
        diagnostics.push("the kernel could not verify this solid's geometry".to_owned());
    }
    let mass = kernel.mass(shape).map_err(kernel_error)?;
    let bounds = kernel.bounds(shape).map_err(kernel_error)?;
    let mesh = Arc::new(kernel.tessellate(shape, DISPLAY_DEFLECTION).map_err(kernel_error)?);
    let edges = kernel.edges(shape).map_err(kernel_error)?;
    Ok(Solid { shape, validity: v, mass, bounds, mesh, edges, faces: Vec::new(), diagnostics })
}
