//! `ludwig serve`: opens a document (or starts from the frame detail) and
//! serves the browser preview on a loopback port until interrupted.

use std::path::PathBuf;
use std::process::ExitCode;

use ludwig_engine::persist;
use ludwig_engine::session::Session;
use ludwig_preview::Preview;
use ludwig_preview::saved_file::OpenedFile;

use crate::{DEFAULT_BACKEND, open_backend};

pub const USAGE: &str = "ludwig serve [DOCUMENT] [--backend ludwig|occt|truck] [--port N]";

/// Document path when none is given.
const DEFAULT_DOCUMENT: &str = "frame-detail.ludwig.json";

pub fn run(args: Vec<String>) -> Result<ExitCode, (u8, String)> {
    let (mut backend, mut port, mut doc_path) = (DEFAULT_BACKEND.to_owned(), 0u16, None::<PathBuf>);
    let mut it = args.into_iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--backend" | "--port" => {
                let value = it.next().ok_or((2, format!("{arg} needs a value\n{USAGE}")))?;
                if arg == "--backend" {
                    backend = value;
                } else {
                    port = value.parse().map_err(|_| (2, format!("--port needs 0..=65535, got {value:?}")))?;
                }
            }
            flag if flag.starts_with("--") => return Err((2, format!("unknown argument {flag}\n{USAGE}"))),
            path if doc_path.is_none() => doc_path = Some(PathBuf::from(path)),
            extra => return Err((2, format!("unexpected argument {extra:?}\n{USAGE}"))),
        }
    }
    let doc_path = doc_path.unwrap_or_else(|| PathBuf::from(DEFAULT_DOCUMENT));
    let file = OpenedFile::open(&doc_path).map_err(|e| (2, format!("{}: {e}", doc_path.display())))?;
    let doc = if let Some(bytes) = file.bytes() {
        let text = std::str::from_utf8(bytes).map_err(|e| (2, format!("{}: {e}", doc_path.display())))?;
        persist::from_json(text).map_err(|e| (2, format!("{}: {e}", doc_path.display())))?
    } else {
        eprintln!("{} does not exist; starting from the frame detail (Save creates it)", doc_path.display());
        persist::frame_detail()
    };
    let kernel = open_backend(&backend)?;
    let session = Session::open(doc, kernel).map_err(|e| (2, format!("document does not build: {e}")))?;
    eprintln!("{} {}, revision {}", session.backend().name, session.backend().kernel_version, session.revision());
    Preview::new(session, file, port)
        .serve(|url| eprintln!("open {url}\n(Ctrl-C stops the session; unsaved changes are lost)"))
        .map_err(|e| (2, format!("serve: {e}")))?;
    Ok(ExitCode::SUCCESS)
}
