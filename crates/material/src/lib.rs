//! Materials for drawings, stage M1: section hatches.
//!
//! - [`pattern`]: patterns as line families, and the common hatch-pattern text format (with units and space).
//! - [`hatch`]: the exact clip of a pattern to a region with holes, giving dashes and dots in model units.
//! - [`catalogue`]: the section catalogue (metric, DIN 1356-1 practice), densities and hatch pens.
//! - [`look`]: how each kind looks in 3D, and a library of materials by name.
//! - [`recipe`]: what a material is like at a point in space, on its face and where it is cut.
//!
//! A drafting pattern is measured in paper millimetres and scales with the drawing; a model pattern is measured in
//! model millimetres and stays fixed to the building. Points, vectors and directions are the base maths'
//! (`ludwig-math`), so results match on every target, wasm included.

#![forbid(unsafe_code)]
#![cfg_attr(not(test), warn(clippy::unwrap_used, clippy::too_many_lines))]

pub mod catalogue;
pub mod hatch;
pub mod look;
pub mod pattern;
pub mod recipe;
