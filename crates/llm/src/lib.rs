//! The model stream: one vocabulary for a model's reply and the request that asks for it.
//!
//! Sans-I/O. A host moves the bytes; a decoder turns them into [`Event`]s, the last always one [`Event::Done`]
//! holding the whole [`Message`]. A failure is a `Done` too, never a panic. Nothing here knows a drawing.

#![forbid(unsafe_code)]
#![cfg_attr(not(test), warn(clippy::unwrap_used, clippy::too_many_lines))]

mod assembler;
mod chat;
mod scripted;
mod sse;
mod types;

pub use chat::{CHAT_PATH, ChatDecoder, chat_error, encode_chat};
pub use scripted::{Script, ScriptedModel};
pub use types::{Event, Failure, Input, Message, Part, Request, StopReason, ToolSpec, Usage};
