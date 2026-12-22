//! `ludwig`: the command-line client.
//!
//! ```text
//! ludwig qualify [--backend ludwig|occt|truck] [--fixture PATH] [--out PATH] [--timeout SECS]
//! ludwig serve [DOCUMENT] [--backend ludwig|occt|truck] [--port N]
//! ```
//!
//! Backend selection is the only place outside the adapter crates that names
//! a kernel. Exit codes: 0 ok, 1 qualification failed, 2 usage, input or I/O
//! error, 3 backend unavailable.

#![forbid(unsafe_code)]

mod draft;
mod qualify;
mod serve;

use std::process::ExitCode;

use ludwig_geometry::kernel::{KernelAdapter, KernelErrorCode};

const USAGE: &str = "usage:\n  {QUALIFY}\n  {SERVE}\n  {DRAFT}";

/// The backend used when none is named: OCCT when it is built in.
pub const DEFAULT_BACKEND: &str = if cfg!(feature = "occt") { "occt" } else { "truck" };

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let result = match args.next().as_deref() {
        Some("qualify") => qualify::run(args.collect()),
        Some("serve") => serve::run(args.collect()),
        Some("draft") => draft::run(args.collect()),
        _ => Err((
            2,
            USAGE
                .replace("{QUALIFY}", qualify::USAGE)
                .replace("{SERVE}", serve::USAGE)
                .replace("{DRAFT}", draft::USAGE),
        )),
    };
    result.unwrap_or_else(|(code, msg)| {
        eprintln!("ludwig: {msg}");
        ExitCode::from(code)
    })
}

/// Opens a kernel by its command-line name.
pub fn open_backend(backend: &str) -> Result<Box<dyn KernelAdapter>, (u8, String)> {
    let result = match backend {
        "ludwig" => Ok(Box::new(ludwig_kernel::SolidKernel::default()) as Box<dyn KernelAdapter>),
        "occt" => ludwig_geometry_occt::open(),
        #[cfg(feature = "truck")]
        "truck" => ludwig_geometry_truck::open(),
        #[cfg(not(feature = "truck"))]
        "truck" => return Err((3, "built without the `truck` feature".into())),
        other => return Err((2, format!("unknown backend {other:?}; available: ludwig, occt, truck"))),
    };
    result.map_err(|e| (if e.code == KernelErrorCode::BackendUnavailable { 3 } else { 2 }, e.to_string()))
}
