//! The browser preview's JSON API over one engine [`Session`] ([`api`]), and the loopback session endpoint that
//! serves it with `apps/web/index.html` ([`Preview`], feature `serve`). The browser is a client of the same commands
//! as every other client; it never edits geometry itself.
//!
//! Requests are handled one at a time on the thread that owns the session,
//! so the document has a single writer. API requests must carry the session
//! token in `X-Ludwig-Session` and a loopback `Host`, which keeps other web
//! pages and DNS-rebinding hosts from driving the session.

#![forbid(unsafe_code)]

pub mod api;

pub use api::{Files, Reply, Request};
#[cfg(feature = "serve")]
pub use serve::{INDEX_HTML, MAX_BODY_BYTES, Preview, serve_api};

#[cfg(feature = "serve")]
mod serve;

#[cfg(feature = "serve")]
pub mod saved_file;
