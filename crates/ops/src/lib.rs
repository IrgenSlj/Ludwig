//! The command table both programs host (`docs/COMMANDS.md`), and the lifecycle every host runs them by.
//!
//! - [`spec`]: one command, declared once: id, name, family, kind of action, lifecycle, typed alias, default keys,
//!   the command it pairs with in the other program, what it needs to start.
//! - [`table`]: every command as a row. A surface (the pad's rail, Ludwig's keys, a keymap, the agent) binds ids
//!   and never redefines a command.
//! - [`life`]: the lifecycle as a pure state machine: operators, tools and aids; Enter, Esc, a new command, an
//!   aid taken away by hand, a tool put down to rest in select. A host feeds it what the user did and carries out
//!   the steps it returns.
//! - [`modes`]: which groups of rows each mode shows (Sketch, Design, 3D), and the modes each program offers.
//! - [`display`]: the display settings both programs read: how the keys look and how large, when they rest and
//!   wake, motion and contrast.
//! - [`settings`]: every value a person can set, as a row; the window, the search, the line and the agents read them.
//!
//! The crate depends on nothing, so the pad's wasm links only the rows it binds.

#![forbid(unsafe_code)]
#![cfg_attr(not(test), warn(clippy::unwrap_used, clippy::too_many_lines))]

pub mod display;
pub mod life;
pub mod modes;
pub mod settings;
pub mod spec;
pub mod table;
pub mod values;

pub use display::Display;
pub use life::{Input, Lifecycle, REST, Step, Steps};
pub use spec::{CommandSpec, Family, Key, Life, Needs, Seen, Tone};
