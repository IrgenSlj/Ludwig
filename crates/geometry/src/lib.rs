//! Precision geometry and the modeling kernel boundary.
//!
//! Everything here is headless Rust with no native dependency. Lengths are
//! canonical millimetres in `f64`. Exact kernels plug in behind
//! [`kernel::KernelAdapter`]; their handles never leave the adapter.

#![forbid(unsafe_code)]

pub mod budget;
pub mod georef;
pub mod kernel;
pub mod placement;
pub mod profile;
pub mod units;

pub use glam::{DMat3, DVec2, DVec3};
