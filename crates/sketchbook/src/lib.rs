//! The sketchbook: hand-drawn strokes, straight lines, fills and typed notes on sheets that lie over a view, a
//! drawing sheet, a table or a blank page.
//!
//! - [`model`]: the book, its sheets and items, and the merge state every sheet and item carries.
//! - [`order`]: order keys that always fit between two neighbours, so nobody renumbers.
//! - [`outline`]: from raw pen samples to a smoothed centreline with a radius per node, and its fill outline.
//! - [`fill`]: the basic hatch catalogue and its clipping to a fill's boundary.
//! - [`hit`]: eraser and lasso tests against centrelines.
//! - [`edit`]: the only way to change a book; undo and redo are new edits; [`edit::merge`] joins two copies.
//! - [`format`]: `ludwig.sketch/1` JSON.
//!
//! Stored strokes keep the raw samples; widths and outlines are derived, so a medium can be retuned without
//! rewriting books. Depends on no workspace crate and no platform maths (no trig), so results match on every
//! target, wasm included.

#![forbid(unsafe_code)]

pub mod edit;
pub mod fill;
pub mod format;
pub mod hit;
pub mod model;
pub mod order;
pub mod outline;
mod v2;

pub use v2::V2;
