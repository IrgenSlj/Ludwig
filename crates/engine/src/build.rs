//! One solid from its checked region: swept, checked by the kernel, measured, meshed, and each face traced to what
//! made it.

use std::sync::Arc;

use ludwig_geometry::kernel::{
    Bounds, Deflection, DisplayMesh, FaceSource, KernelAdapter, KernelError, KernelErrorCode, MassProps, ShapeKey,
    Validity,
};

use crate::model::{CommandError, PartGeometry};
use crate::naming;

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
    /// What may have made each face, in the mesh's order; empty when the kernel cannot report its faces.
    pub faces: Vec<Vec<FaceSource>>,
    pub diagnostics: Vec<String>,
}

pub(crate) fn kernel_error(e: KernelError) -> CommandError {
    CommandError::new(e.code.as_str(), e.to_string())
}

/// Extrudes the outline round its openings and measures the result. `called` names the part in a refusal.
pub(crate) fn solid(
    kernel: &mut dyn KernelAdapter,
    g: &PartGeometry,
    called: &dyn std::fmt::Display,
    tol: f64,
) -> Result<Solid, CommandError> {
    let shape = kernel.extrude(&g.outer, &g.openings, 0.0, g.depth).map_err(kernel_error)?;
    measure(kernel, shape, g, called, tol).inspect_err(|_| kernel.release(shape))
}

fn measure(
    kernel: &mut dyn KernelAdapter,
    shape: ShapeKey,
    g: &PartGeometry,
    called: &dyn std::fmt::Display,
    tol: f64,
) -> Result<Solid, CommandError> {
    let v = kernel.validate(shape).map_err(kernel_error)?;
    if v.solids != 1 || v.closed_shells != v.shells || v.shells == 0 {
        return Err(CommandError::new(
            "kernel_invalid_result",
            format!("part {called} is not one closed solid: {v:?}"),
        ));
    }
    let mut diagnostics = Vec::new();
    if !v.valid {
        diagnostics.push("the kernel could not verify this solid's geometry".to_owned());
    }
    let mass = kernel.mass(shape).map_err(kernel_error)?;
    let bounds = kernel.bounds(shape).map_err(kernel_error)?;
    let mesh = Arc::new(kernel.tessellate(shape, DISPLAY_DEFLECTION).map_err(kernel_error)?);
    let faces = match kernel.faces(shape) {
        Ok(faces) => naming::sources(g, &faces, tol),
        Err(e) if e.code == KernelErrorCode::Unsupported => Vec::new(),
        Err(e) => return Err(kernel_error(e)),
    };
    let unnamed = faces.iter().filter(|f| f.len() != 1).count();
    if unnamed > 0 {
        diagnostics.push(format!("{unnamed} of {} faces have no single generative name", faces.len()));
    }
    Ok(Solid { shape, validity: v, mass, bounds, mesh, faces, diagnostics })
}
