//! The document: hand-drawn strokes, straight lines, exact paths, hatches, dimensions and typed notes on sheets that lie
//! over a view, a drawing sheet, a table or a blank page. It knows no session, gesture or tool: a host changes a book
//! through [`edit`] and reads what it draws and issues from here. Layers, each using only those above it (see
//! `docs/SKETCHBOOK.md`):
//!
//! - Values: [`frame`] (what a sheet's units are in the world), [`view`] (a sheet on one screen, and its stored home),
//!   [`pen`] (medium, size, dash, colour), [`paper`] (stocks and formats), [`scale`] (drawing scales, the scale bar,
//!   lengths), [`json`] (the text form every type reads and writes).
//! - Model: [`model`] (book, sheets, items, merge state), [`spans`] (what a path's spans are called), [`refs`] (points
//!   made from curves), [`part`] (solids as records), [`family`] (a block's named values), [`order`] (order keys),
//!   [`format`] (`ludwig.sketch/1`), [`inspect`] (a book read in pages and measured, for a program).
//! - Derive: [`outline`] (centrelines and ink outlines), [`hatch`] (hatch marks), [`hit`] (eraser tests, windows and
//!   loops), [`dash`] (broken lines), [`cut`] (marks cut by an eraser), [`dimension`] (a dimension's marks and number),
//!   [`paint`] (what a painter draws, with colours), [`ground`] (each sheet's paper), [`route`] (which sheet a stretch
//!   of a line falls on), [`grain`] (the paper's surface), [`placed`] (what a view
//!   shows of its figure), [`dress`] (what the solids look like in 3D), [`starts`] (print looks to begin with), [`title`], [`legend`] and [`list`] (what a page says [`beside`] its drawing), [`cache`] (all of it per item state), [`page`] (a sheet as
//!   SVG and PDF).
//! - Change: [`edit`], the only way to change a book; undo and redo are new edits; [`edit::merge`] joins copies;
//!   [`reach`] says what a change goes to.
//!
//! Stored strokes keep the raw samples; widths and outlines are derived, so a medium can be retuned without
//! rewriting books. Results match on every target, wasm included: no platform maths.

#![forbid(unsafe_code)]
#![cfg_attr(not(test), warn(clippy::unwrap_used, clippy::too_many_lines))]

pub mod about;
pub mod across;
pub mod along;
pub mod bends;
pub mod beside;
pub mod bounds;
pub mod burn;
pub mod cache;
pub mod card;
pub mod chosen;
pub mod collage;
pub mod cut;
pub mod dash;
pub mod dimension;
pub mod drawn;
pub mod dress;
pub mod dry;
pub mod dxf;
pub mod edit;
pub mod extent;
pub mod eye;
pub mod facts;
pub mod family;
pub mod figures;
pub mod file;
pub mod finish;
pub mod flight;
pub mod format;
pub mod frame;
pub mod gone;
pub mod grain;
pub mod grid;
pub mod ground;
pub mod group;
pub mod hatch;
pub mod hit;
pub mod hung;
pub mod ids;
pub mod inspect;
pub mod issue;
pub mod json;
pub mod keyed;
pub mod laser;
pub mod layer;
pub mod least;
pub mod legend;
pub mod length;
pub mod level;
pub mod light;
pub mod line_type;
pub mod list;
pub mod loft;
pub mod made;
pub mod manner;
pub mod matter;
pub mod measure;
pub mod media;
pub mod model;
pub mod nib;
pub mod note;
pub mod off;
pub mod order;
pub mod outline;
pub mod page;
pub mod paint;
pub mod paper;
pub mod part;
pub mod pen;
pub mod pipe;
mod place;
pub mod placed;
pub mod places;
pub mod prints;
pub mod reach;
pub mod recipe;
pub mod refs;
pub mod refused;
pub mod rgba;
pub mod roof;
pub mod route;
pub mod scale;
pub mod screen;
pub mod section;
pub mod shine;
pub mod sift;
pub mod sight;
pub mod simple;
pub mod solids;
pub mod spans;
pub mod starts;
mod stroke;
pub mod tape;
pub mod terrain;
pub mod title;
pub mod trail;
pub mod turned;
pub mod twin;
pub mod typed;
pub mod types;
pub mod used;
pub mod veil;
pub mod view;
pub mod view_title;
pub mod views;
pub mod walk;
pub mod wide;
pub mod within;

/// The base maths' values: sheet points and vectors are mm (or image-plane units) in the sheet's frame.
pub use ludwig_math::vec::{Dir2, Point2, Point3, Vec2, Vec3};
