//! Ludwig's solid kernel (`docs/KERNEL.md`), stage K1: closed bodies of flat faces and straight edges.
//!
//! - [`Draft`]: a body as its maker describes it: vertices, and faces as loops of them. Anything may stand in it.
//! - [`Body`]: the same after every check, and the only thing an operation or a measure takes.
//! - [`Fault`]: why a draft is no body, naming the parts in the draft's own numbers.
//!
//! A vertex's position is stored once, with its tolerance, and a face keeps the plane its maker gave it (decision "A
//! corner is stored, a face keeps its plane"). The arenas' indices stay inside this crate.

#![forbid(unsafe_code)]

mod body;
mod check;
mod draft;
mod fault;
mod measure;
mod near;

pub use body::{Body, Counts, Joint};
pub use draft::{Draft, DraftFace, Vertex};
pub use fault::{Fault, Part};
pub use measure::Measures;
