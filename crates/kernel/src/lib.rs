//! Ludwig's own boundary-representation kernel (`docs/KERNEL.md`).
//!
//! Stage K0, the numeric foundation every later stage decides with:
//!
//! - [`tol`]: the numeric model (resolution, model space, per-entity tolerance).
//! - [`num`]: deterministic transcendentals, error-free transformations,
//!   compensated sums, quadratic and bracketed root finding.
//! - [`vec`], [`transform`]: affine points and vectors, unit directions,
//!   orthonormal frames and rigid motions.
//! - [`predicates`]: exact orientation and in-circle/in-sphere signs.
//! - [`interval`]: outward-rounded intervals and bounding boxes.
//! - [`curve`]: lines, planes and circles with their parameter spaces.
//! - [`intersect`]: closed-form intersections of lines, planes and circles.
//! - [`area`]: exact areas and winding of planar loops of lines and arcs.
//!
//! Decisions (which side, do they meet, are they equal) are exact or use a
//! stated tolerance. Constructions (where do they meet) are computed in
//! floating point and carry that tolerance. The same input gives the same
//! bits on every target, wasm included.

#![forbid(unsafe_code)]

pub mod area;
pub mod curve;
pub mod intersect;
pub mod interval;
pub mod num;
pub mod predicates;
pub mod tol;
pub mod transform;
pub mod vec;
