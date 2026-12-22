//! What a host on this computer needs beside a document: a server that only this computer's own page and programs reach
//! ([`serve_local`]), and a file that one writer at a time replaces ([`saved_file`]). It knows no document.
//!
//! Every request but a page's own files carries the session token, in `X-Ludwig-Session` or as a bearer, and a
//! loopback `Host`; an `Origin`, when there is one, must be this server. So other web pages and DNS-rebinding hosts
//! cannot drive a session.

#![forbid(unsafe_code)]

mod http;
pub mod saved_file;
mod serve;

pub use serve::{Call, MAX_BODY_BYTES, Reply, Request, Rules, new_token, serve_api, serve_local};
