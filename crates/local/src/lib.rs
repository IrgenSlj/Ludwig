//! What a host on this computer needs beside a document: a server that only this computer's own page and programs reach
//! ([`serve_local`]), a file that one writer at a time replaces
//! ([`saved_file`]), and the address a drawing keeps ([`kept`]). It knows no document.
//!
//! Every request but a page's own files carries the session token, in `X-Ludwig-Session` or as a bearer, and a
//! loopback `Host`; an `Origin`, when there is one, must be this server. So other web pages and DNS-rebinding hosts
//! cannot drive a session.

#![forbid(unsafe_code)]
#![cfg_attr(not(test), warn(clippy::unwrap_used, clippy::too_many_lines))]

mod http;
pub mod kept;
pub mod saved_file;
mod serve;

pub use http::Watch;
pub use serve::{Call, MAX_BODY_BYTES, NO_TOKEN, Reply, Request, Rules, new_token, serve_api, serve_local};
