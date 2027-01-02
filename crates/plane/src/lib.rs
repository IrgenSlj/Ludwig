//! Ludwig's 2D kernel (`docs/PLANE.md`): exact segments, circular arcs, circles, pieces of ellipses and cubics in model millimetres, on K0
//! (`ludwig-math`) alone.
//!
//! - [`curve`]: validated construction with its refusals, point and tangent along a curve, length, bounding box,
//!   reversal, nearest point, split.
//! - [`biarc`]: arcs in place of a free curve, for what knows only lines and arcs.
//! - [`hit`]: curve against curve: crossings, touches and overlaps, with both curves' parameters; a line against a
//!   curve.
//! - [`corner`]: tangent fillets and chamfers on picked sides.
//! - [`cut`]: trim and extend finite spans against finite boundaries.
//! - [`edge`]: straight edges moved along their normals, the edges beside them following.
//! - [`guide`]: tracking lines at whole degrees, from the last point and through points the cursor rested on.
//! - [`snap`]: the exact point a pick means, by kind and priority, with the construction that finds it again.
//! - [`offset`]: the curve or path at a distance to one side of another, and its question and answer as exact bytes.
//! - [`path`]: segments and arcs end to end, sharing their ends bit for bit: the body a drawing keeps.
//! - [`build`]: geometric constructions from model-space inputs and their path representation.
//! - [`smooth`]: a curve through points, as cubics.
//! - [`tangent`]: fixed-radius tangent circles and their contacts.
//! - [`letter`]: Ludwig's own single-stroke lettering after ISO 3098 type B: each glyph exact segments and arcs
//!   on a grid of a tenth of the height, with its width and advance.
//! - [`place`]: moves, turns, uniform scales and mirrors of points, curves and paths; exact at quarter turns and on
//!   the axes.
//! - [`array`]: copies in rows and columns or round a centre, each from the original.
//! - [`spiral`]: a spiral of arcs, and how far it lies from the true curve.
//! - [`graph`]: the arrangement: curves cut at every meeting into vertices, exact edges and faces with their holes.
//! - [`nest`]: what lies inside a closed outline.
//! - [`gap`]: how far two curves are apart.
//! - [`roof`]: the faces over an outline whose sides lean in, each by a slope of its own.
//! - [`terrain`]: the faces of ground between the heights one gives.
//! - [`region`]: the face under a point as closed paths with its moments, and its question and answer as exact bytes
//!   for the page's analysis module.
//!
//! Points are K0's `Point2`, decisions take the caller's K0 `Tol`, and transcendentals come from `ludwig_math::num`,
//! so the same input gives the same bits on every target, wasm included. Each 2D command becomes a pure function
//! here; a host only collects picks and calls it.

#![forbid(unsafe_code)]
#![cfg_attr(not(test), warn(clippy::unwrap_used, clippy::too_many_lines))]

pub mod array;
pub mod biarc;
pub mod build;
mod bytes;
pub mod corner;
pub mod curve;
pub mod cut;
pub mod edge;
pub mod gap;
pub mod graph;
pub mod guide;
pub mod hit;
pub mod letter;
pub mod nest;
pub mod offset;
pub mod parts;
pub mod path;
pub mod place;
pub mod region;
pub mod roof;
pub mod scale;
pub mod shapes;
pub mod smooth;
pub mod snap;
pub mod snip;
pub mod spiral;
pub mod tangent;
pub mod terrain;
