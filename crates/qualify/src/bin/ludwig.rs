//! `ludwig qualify [--backend occt] [--fixture PATH] [--out PATH]`
//!
//! Prints the JSON report to stdout (or `--out`) and a summary to stderr.
//! Exit codes: 0 pass, 1 checks failed, 2 fixture or usage error,
//! 3 backend unavailable.

use std::path::PathBuf;
use std::process::ExitCode;

use ludwig_geometry::kernel::{KernelAdapter, KernelErrorCode};
use ludwig_qualify::fixture::{Fixture, default_fixture_path};
use ludwig_qualify::report::Verdict;
use ludwig_qualify::runner;

const USAGE: &str = "usage: ludwig qualify [--backend occt] [--fixture PATH] [--out PATH]";

fn main() -> ExitCode {
    match cli(std::env::args().skip(1).collect()) {
        Ok(code) => code,
        Err((code, msg)) => {
            eprintln!("ludwig: {msg}");
            ExitCode::from(code)
        }
    }
}

fn cli(args: Vec<String>) -> Result<ExitCode, (u8, String)> {
    let mut it = args.into_iter();
    if it.next().as_deref() != Some("qualify") {
        return Err((2, USAGE.into()));
    }
    let (mut backend, mut fixture, mut out) = ("occt".to_owned(), default_fixture_path(), None::<PathBuf>);
    while let Some(flag) = it.next() {
        let value = it.next().ok_or((2, format!("{flag} needs a value\n{USAGE}")))?;
        match flag.as_str() {
            "--backend" => backend = value,
            "--fixture" => fixture = PathBuf::from(value),
            "--out" => out = Some(PathBuf::from(value)),
            _ => return Err((2, format!("unknown argument {flag}\n{USAGE}"))),
        }
    }
    let fixture = Fixture::load(&fixture).map_err(|e| (2, e.to_string()))?;
    let mut kernel = open(&backend)?;

    let scratch = std::env::temp_dir().join(format!("ludwig-qualify-{}", std::process::id()));
    std::fs::create_dir_all(&scratch).map_err(|e| (2, format!("{}: {e}", scratch.display())))?;
    let report = runner::run(&fixture, kernel.as_mut(), &scratch);
    let _ = std::fs::remove_dir_all(&scratch);

    let json = serde_json::to_string_pretty(&report).expect("report serialises");
    match out {
        Some(p) => std::fs::write(&p, json + "\n").map_err(|e| (2, format!("{}: {e}", p.display())))?,
        None => println!("{json}"),
    }
    for c in report.failures() {
        eprintln!("FAIL {}: expected {} measured {}", c.id, c.expected, c.measured);
    }
    for s in report.steps.iter().filter(|s| !s.ok) {
        eprintln!("STEP {}: {}", s.name, s.error.as_deref().unwrap_or(""));
    }
    eprintln!(
        "{} on {} {}: {:?}, {}/{} checks failed",
        report.fixture,
        report.backend.name,
        report.backend.kernel_version,
        report.verdict,
        report.checks_failed,
        report.checks_total
    );
    Ok(if report.verdict == Verdict::Pass { ExitCode::SUCCESS } else { ExitCode::from(1) })
}

fn open(backend: &str) -> Result<Box<dyn KernelAdapter>, (u8, String)> {
    let result = match backend {
        "occt" => ludwig_geometry_occt::open(),
        other => return Err((2, format!("unknown backend {other:?}; available: occt"))),
    };
    result.map_err(|e| (if e.code == KernelErrorCode::BackendUnavailable { 3 } else { 2 }, e.to_string()))
}
