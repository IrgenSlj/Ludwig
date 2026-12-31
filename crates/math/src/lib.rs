//! Ludwig's base maths: stage K0 of the own kernel (`docs/KERNEL.md`), the numeric foundation every later kernel
//! stage decides with, and the one set of values the 2D crates (material, sketchbook) share with it.
//!
//! - [`tol`]: the numeric model (resolution, model space, per-entity tolerance).
//! - [`num`]: deterministic transcendentals, error-free transformations,
//!   compensated sums, quadratic and bracketed root finding.
//! - [`vec`], [`transform`]: affine points and vectors, unit directions,
//!   orthonormal frames and rigid motions.
//! - [`predicates`]: exact orientation and in-circle/in-sphere signs.
//! - [`interval`]: outward-rounded intervals and bounding boxes.
//! - [`curve`]: lines, planes and circles with their parameter spaces.
//! - [`free`]: a piece of an ellipse and a cubic, for what is neither straight nor round.
//! - [`oval`]: where a whole ellipse meets a line or another one.
//! - [`cubics`]: where two cubics meet.
//! - [`intersect`]: closed-form intersections of lines, planes and circles.
//! - [`area`]: exact areas and winding of planar loops of lines and arcs.
//! - [`effort`]: how much of something long is done in one go.
//! - [`angle`]: directions without trigonometry: the 15° steps in closed form, whole degrees from an exact
//!   table, turns applied by multiplication, readings in degrees from an own arctangent.
//!
//! Decisions (which side, do they meet, are they equal) are exact or use a
//! stated tolerance. Constructions (where do they meet) are computed in
//! floating point and carry that tolerance. The same input gives the same
//! bits on every target, wasm included.

#![forbid(unsafe_code)]
#![cfg_attr(not(test), warn(clippy::unwrap_used, clippy::too_many_lines))]

pub mod angle;
pub mod area;
pub mod between;
pub mod cubics;
pub mod curve;
pub mod effort;
pub mod fitted;
pub mod flat;
pub mod free;
pub mod helix;
pub mod intersect;
pub mod interval;
pub mod num;
pub mod oval;
pub mod predicates;
pub mod sorted;
pub mod tol;
pub mod transform;
pub mod vec;
