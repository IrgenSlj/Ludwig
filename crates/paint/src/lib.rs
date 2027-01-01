//! Paint on paper. A [`surface::Surface`] is the paper as small square cells, in tiles made where paint lands. Each cell has the
//! paper's height and the pigment that lies on it. A stick ([`stick`]) leaves pigment where the two touch, and a brush or a knife ([`stick::Kind::Oil`], [`stick::Kind::Knife`]) a thickness of paint that the light falls on.
//!
//! The picture is worked out from the strokes, in their order, and never kept: a document holds the strokes. So it has to come out
//! the same everywhere, and it does: whole numbers, and of the others only plus, minus, times, divided by and the square root.

#![cfg_attr(not(test), warn(clippy::unwrap_used, clippy::too_many_lines))]

pub mod ask;
mod cloud;
pub mod grain;
mod hair;
mod knife;
pub mod light;
pub mod run;
pub mod spare;
pub mod stick;
pub mod surface;
pub mod tray;
mod tuft;
pub mod wash;
pub mod water;
