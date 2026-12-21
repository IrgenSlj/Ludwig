//! The sketchbook: hand-drawn strokes, straight lines, hatches and typed notes on sheets that lie over a view, a
//! drawing sheet, a table or a blank page. Layers, each using only those above it (see `docs/SKETCHBOOK.md`):
//!
//! - Values: [`angle`] (directions from tables and an own arctangent), [`frame`] (what a sheet's units are in the
//!   world), [`view`] (a sheet on one screen, and its stored home), [`pen`] (medium, size, dash, colour), [`paper`]
//!   (stocks and formats), [`scale`] (drawing scales, the scale bar, lengths), [`json`] (the text form every
//!   type reads and writes).
//! - Model: [`model`] (book, sheets, items, merge state), [`order`] (order keys), [`format`] (`ludwig.sketch/1`).
//! - Derive: [`outline`] (centrelines and ink outlines), [`hatch`] (hatch marks), [`hit`] (eraser tests, windows and
//!   loops), [`dash`] (broken lines), [`dimension`] (a dimension's marks and number), [`paint`] (what a painter
//!   draws, with colours), [`ground`] (each sheet's paper), [`grain`] (the paper's surface), [`cache`] (all of it per
//!   item state).
//! - Change: [`edit`], the only way to change a book; undo and redo are new edits; [`edit::merge`] joins copies.
//! - Recognize: [`taps`] (multi-tap and the pen latch), [`gesture`] (contacts, pinch, pan) as replayable state
//!   machines.
//! - Aids: [`aid`], constraints chained between input and tool; [`instrument`], the drafting instruments on the
//!   desk, as data with one capture routine and one view builder.
//! - Tools: [`tool`], one state machine per tool and the catalogue.
//! - Session: [`pad`], the single writer.
//! - Scene: [`scene`], what painters need, as changes; [`wire`] carries it and commands across a byte buffer.
//!
//! Stored strokes keep the raw samples; widths and outlines are derived, so a medium can be retuned without
//! rewriting books. Depends on `ludwig-math` alone among workspace crates and on no platform maths, so results
//! match on every target, wasm included.

#![forbid(unsafe_code)]

pub mod aid;
pub mod cache;
pub mod cut;
pub mod dash;
pub mod dimension;
pub mod edit;
pub mod format;
pub mod frame;
pub mod gesture;
pub mod grain;
pub mod ground;
pub mod hatch;
pub mod hit;
pub mod inspect;
pub mod instrument;
pub mod json;
pub mod keyed;
pub mod media;
pub mod model;
pub mod order;
pub mod outline;
pub mod pad;
pub mod page;
pub mod paint;
pub mod paper;
pub mod pen;
pub mod refs;
pub mod route;
pub mod scale;
pub mod scene;
mod table;
pub mod taps;
pub mod tool;
pub mod view;
pub mod wire;
mod within;

/// The base maths' values: sheet points and vectors are mm (or image-plane units) in the sheet's frame.
pub use ludwig_math::vec::{Dir2, Point2, Point3, Vec2, Vec3};
