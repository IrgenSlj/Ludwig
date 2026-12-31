//! The parts of a drawing book as solids, on any [`ludwig_geometry::kernel::KernelAdapter`].
//!
//! The book is the one document and its session the one writer; nothing here is saved or edited. [`solids`] follows the
//! book and keeps one checked shape for each part, [`section`] cuts them exactly where they stand, and [`view`] is
//! where they are seen and picked from. A part that cannot be built says why in a [`Refusal`].

#![forbid(unsafe_code)]
#![cfg_attr(not(test), warn(clippy::unwrap_used, clippy::too_many_lines))]

pub mod beside;
mod build;
mod courses;
pub mod cut;
mod elevation;
pub mod exchange;
mod finish;
mod joined;
mod naming;
mod region;
mod runs;
pub mod section;
pub mod sight;
pub mod solids;
pub mod trip;
pub mod view;
pub mod walk;
mod window;

pub use region::Refusal;
