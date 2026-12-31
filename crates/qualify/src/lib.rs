//! Kernel qualification: the typed fixture, harness revision state, the single
//! runner and its JSON report. Kernel adapters plug in through
//! [`ludwig_geometry::kernel::KernelAdapter`]; nothing here names a kernel
//! except backend selection in the `ludwig` binary.

#![forbid(unsafe_code)]
#![cfg_attr(not(test), warn(clippy::unwrap_used, clippy::too_many_lines))]

pub mod fixture;
pub mod part;
pub mod report;
pub mod runner;
