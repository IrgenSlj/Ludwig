//! Ludwig's 2D drafting in the sketchbook's session: points given as values or as snap constructions on the
//! sheet's exact paths ([`refs::Ref`]), and the lines and polylines built from a list of them
//! ([`refs::lines`], [`refs::polyline`]). The tools that make the same lists from picks come next.

pub mod refs;
