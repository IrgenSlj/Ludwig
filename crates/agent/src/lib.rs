//! The agent over a drawing (docs/AGENT.md).
//!
//! A model draws through the rows the hand uses: it lists them, proposes a row's call dry with checks, and commits
//! the proposal it names on the revision it was made on. The crate does no I/O; a host moves the model's bytes and
//! asks the person. It never enters a wasm module.
//!
//! - [`port`]: the document as the agent sees it. The loop and its tools see only this.
//! - [`pad`]: the port over a 2D pad session, whatever rows its catalogue was made with.
//! - [`page`]: the port over a drawing open in a page, which holds the session and answers this side's questions.
//! - [`tools`]: the tools every host serves over the port, with their schemas.
//! - [`rules`]: what the person wrote down for every agent, as the project's file keeps it.
//! - [`run`]: the direct loop over model replies, tool calls and approval effects.
//! - [`check`]: JSON values checked against the schema subset the tools are written in.

#![forbid(unsafe_code)]
#![cfg_attr(not(test), warn(clippy::unwrap_used, clippy::too_many_lines))]

mod beside;
pub mod check;
mod effects;
mod open;
pub mod pad;
pub mod page;
mod person;
pub mod port;
pub mod rules;
pub mod run;
mod since;
pub mod tools;
