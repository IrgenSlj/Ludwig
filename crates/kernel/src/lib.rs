//! Ludwig's solid kernel (`docs/KERNEL.md`), closed bodies of flat, cylindrical, turned and
//! rising faces, with edges that are straight or parts of a circle, an ellipse or a helix.
//!
//! - [`Draft`]: a body as its maker describes it: vertices, arcs, and faces as loops of them. Anything may stand in it.
//! - [`Body`]: the same after every check, and the only thing an operation or a measure takes.
//! - [`Fault`]: why a draft is no body, naming the parts in the draft's own numbers.
//! - [`sweep()`]: a flat region with holes drawn up to a body, with what made each face.
//! - [`loft()`]: straight from it to another like it, or to a point; [`taper()`] leans each side by as much.
//! - [`turn()`]: a flat region with holes turned about a line, all the way or a part of it.
//! - [`wind()`]: the same while it rises, as many times round as its turns clear each other.
//! - [`along()`]: a flat region with holes carried along a flat path of lines and arcs, its corners mitred.
//! - [`climb()`]: the same along a path that goes up and down.
//! - [`piped()`]: a flat region with holes carried along a way in space of lines, arcs and helices, square to it all along.
//! - [`Body::with_faces_moved`]: every face out or in by its own distance, and [`Body::layer`]: what lies between two such.
//! - [`Body::section`]: the closed loops a plane cuts from a body, each piece with its face.
//! - [`Body::with_edges_eased`]: edges rounded with a constant radius, or cut off.
//! - [`step()`]: bodies as a STEP file, for other programs; [`read_step`]: such a file back as bodies.
//! - [`SolidKernel`]: all of it behind [`KernelAdapter`](ludwig_geometry::kernel::KernelAdapter), for a host to hand to
//!   the engine.
//!
//! A vertex's position is stored once, with its tolerance, and a face keeps the plane its maker gave it (decision "A
//! corner is stored, a face keeps its plane"). The arenas' indices stay inside this crate.

#![forbid(unsafe_code)]
#![cfg_attr(not(test), warn(clippy::unwrap_used, clippy::too_many_lines))]

mod adapter;
mod along;
mod ball;
mod band;
mod between;
mod body;
mod boolean;
mod bores;
mod carried;
mod cells;
mod check;
mod cone;
mod crossing;
mod draft;
mod eased;
mod fault;
mod fitted;
mod gap;
mod ground;
mod loft;
mod measure;
mod moved;
mod near;
mod oval;
mod parts;
mod piped;
mod pipes;
mod placed;
mod rising;
mod roof;
mod section;
mod seen;
mod step;
mod surface;
mod sweep;
mod triangles;
mod turn;
mod turned;
mod wind;

pub use adapter::SolidKernel;
pub use along::{Uncarried, along, climb};
pub use body::{Body, Counts, Joint};
pub use boolean::{Join, Joined, Operand, Refusal, join};
pub use draft::{Bend, Cylinder, Draft, DraftArc, DraftFace, Meridian, Rising, Step, Surface, Turned, Vertex};
pub use eased::{Ease, Eased, From as EasedFrom, Uneased};
pub use fault::{Fault, Part};
pub use gap::{Gap, Stand, gap, stand};
pub use ground::{Cover, ground};
pub use loft::{Top, Unlofted, loft, taper};
pub use ludwig_math::curve::Run;
pub use measure::Measures;
pub use moved::Unmoved;
pub use piped::piped;
pub use roof::{Pitch, roof};
pub use section::{CutArc, CutLoop, Section, Unclear};
pub use seen::{Laid, Scene, Seen, Unseen, seen};
pub use step::{Exported, Imported, Quantity, Unread, read_step, step};
pub use sweep::{Source, Sweep, sweep};
pub use triangles::{Drawing, Facets, Fineness};
pub use turn::{Unturned, turn};
pub use wind::wind;
