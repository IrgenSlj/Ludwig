//! Headless document model, typed commands and revisioned transactions.
//!
//! The document milestone (PLAN.md section 2) lands here. Today the crate holds
//! the base containers and the mesh representations that later milestones
//! build on. Kernel qualification lives in `ludwig-qualify`, exact geometry in
//! `ludwig-geometry`.

pub mod base;
pub mod mesh;
pub mod topo_mesh;
