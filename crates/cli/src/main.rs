//! `ludwig`: the command-line client.
//!
//! ```text
//! ludwig qualify [--backend ludwig|occt] [--fixture PATH] [--out PATH] [--timeout SECS]
//! ludwig draft ...
//! ```
//!
//! Backend selection is the only place outside the adapter crates that names
//! a kernel. Exit codes of `qualify`: 0 ok, 1 qualification failed, 2 usage,
//! input or I/O error, 3 backend unavailable; those of `draft`: `draft::fail`.

#![forbid(unsafe_code)]
#![cfg_attr(not(test), warn(clippy::unwrap_used, clippy::too_many_lines))]

mod draft;
mod qualify;

use std::process::ExitCode;

use ludwig_geometry::kernel::{KernelAdapter, KernelErrorCode};

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let usage = || format!("usage:\n  {}\n{}", qualify::USAGE, draft::usage());
    match args.next().as_deref() {
        Some("qualify") => qualify::run(args.collect()).unwrap_or_else(|(code, msg)| {
            eprintln!("ludwig: {msg}");
            ExitCode::from(code)
        }),
        Some("draft") => draft::run(args.collect()),
        Some("help" | "--help" | "-h") => {
            println!("{}", usage());
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("ludwig: {}", usage());
            ExitCode::from(2)
        }
    }
}

/// Opens a kernel by its command-line name.
pub fn open_backend(backend: &str) -> Result<Box<dyn KernelAdapter>, (u8, String)> {
    let result = match backend {
        "ludwig" => Ok(Box::new(ludwig_kernel::SolidKernel::default()) as Box<dyn KernelAdapter>),
        "occt" => ludwig_geometry_occt::open(),
        other => return Err((2, format!("unknown backend {other:?}; available: ludwig, occt"))),
    };
    result.map_err(|e| (if e.code == KernelErrorCode::BackendUnavailable { 3 } else { 2 }, e.to_string()))
}
