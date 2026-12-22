//! Headless document model, typed commands and revisioned transactions.
//!
//! [`model`] is the persisted intent, [`command`] the only way to change it,
//! [`session`] the single writer that validates, builds through a
//! [`ludwig_geometry::kernel::KernelAdapter`] and keeps undo, and [`persist`]
//! saves and reopens it; [`section`] cuts the placed document exactly.
//! [`solids`] follows the parts of a drawing book, the document that takes
//! over from [`model`] at step L5 of PLAN.md, and [`view`] is where they are
//! seen from.

#![forbid(unsafe_code)]

mod build;
pub mod command;
pub mod model;
pub mod naming;
pub mod persist;
pub mod section;
pub mod session;
pub mod solids;
pub mod view;
