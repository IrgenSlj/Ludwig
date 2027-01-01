//! The pad: the single-writer session over a book, with its tools and instruments. The document itself, its file, its
//! edits and what is drawn from it are `ludwig_book`'s. Layers, each using only those above it (see
//! `docs/SKETCHBOOK.md`):
//!
//! - Recognize: [`taps`] (multi-tap and the pen latch), [`gesture`] (contacts, pinch, pan) as replayable state
//!   machines.
//! - Aids: [`aid`], constraints chained between input and tool; [`instrument`], the drafting instruments on the
//!   desk, as data with one capture routine and one view builder.
//! - Tools: [`tool`], one state machine per tool and the catalogue.
//! - Session: [`pad`], the single writer.
//! - Scene: [`scene`], what painters need, as changes; [`wire`] carries it and commands across a byte buffer.
//!
//! Results match on every target, wasm included: no platform maths.

#![forbid(unsafe_code)]
#![cfg_attr(not(test), warn(clippy::unwrap_used, clippy::too_many_lines))]

pub mod aid;
pub mod gesture;
pub mod instrument;
pub mod pad;
pub mod relief;
pub mod scene;
mod table;
pub mod taps;
pub mod tool;
pub mod wire;

/// The base maths' values: sheet points and vectors are mm (or image-plane units) in the sheet's frame.
pub use ludwig_math::vec::{Dir2, Point2, Point3, Vec2, Vec3};
