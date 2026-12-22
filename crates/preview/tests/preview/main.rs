//! The crate's integration tests as one binary, one module a subject: each binary more is one more link.

#[cfg(feature = "serve")]
mod local;
#[cfg(feature = "serve")]
mod session_api;
mod session_history;
