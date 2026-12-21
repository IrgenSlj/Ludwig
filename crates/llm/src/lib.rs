//! The model stream: one vocabulary for a model's reply and the request that asks for it (BACKLOG U11).
//!
//! Sans-I/O. A host moves the bytes; a decoder turns them into [`Event`]s, the last always one [`Event::Done`]
//! holding the whole [`Message`]. A failure is a `Done` too, never a panic. Nothing here knows a drawing.

#![forbid(unsafe_code)]

mod assembler;
mod scripted;
mod types;

pub use scripted::{Script, ScriptedModel};
pub use types::{Event, Failure, Input, Message, Part, Request, StopReason, ToolSpec, Usage};
