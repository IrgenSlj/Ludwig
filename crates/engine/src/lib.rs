//! Headless document model, typed commands and revisioned transactions.
//!
//! [`model`] is the persisted intent, [`command`] the only way to change it,
//! [`session`] the single writer that validates, builds through a
//! [`ludwig_geometry::kernel::KernelAdapter`] and keeps undo, and [`persist`]
//! saves and reopens it; [`section`] cuts the placed document exactly. `base`, `mesh` and `topo_mesh` hold the container and
//! mesh representations later milestones build on.

#![forbid(unsafe_code)]

pub mod base;
pub mod command;
pub mod mesh;
pub mod model;
pub mod naming;
pub mod persist;
pub mod section;
pub mod session;
pub mod topo_mesh;
