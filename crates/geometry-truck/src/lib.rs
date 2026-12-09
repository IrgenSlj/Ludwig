//! Truck adapter for [`KernelAdapter`] (qualification candidate B).
//!
//! Pure Rust. What Truck lacks is reported, not papered over: there is no
//! analytic circle (arcs are rational NURBS), no plane section, STEP is written
//! in millimetres under Truck's own schema, and the reader does not report file
//! units. Mass and bounds come from a tessellation at [`MESH_TOL_MM`], because
//! Truck has no exact mass properties.

#![forbid(unsafe_code)]

mod body;
mod kernel;
mod measure;

pub use kernel::TruckKernel;
pub use measure::MESH_TOL_MM;

use ludwig_geometry::kernel::{KernelAdapter, KernelError};

/// Opens a Truck session. Always available.
pub fn open() -> Result<Box<dyn KernelAdapter>, KernelError> {
    Ok(Box::new(TruckKernel::default()))
}
