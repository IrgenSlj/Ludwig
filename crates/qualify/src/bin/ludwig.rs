//! `ludwig qualify [--backend occt|truck] [--fixture PATH] [--out PATH] [--timeout SECS]`
//!
//! Prints the JSON report to stdout (or `--out`) and a summary to stderr.
//! The kernel runs on a worker thread; if no step or check completes within
//! `--timeout` seconds the run stops with a partial report and a failing
//! `watchdog` step, because a hung kernel call cannot be interrupted.
//! Exit codes: 0 pass, 1 checks failed or timed out, 2 fixture or usage
//! error, 3 backend unavailable.

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;

use ludwig_geometry::kernel::{BackendInfo, KernelAdapter, KernelErrorCode};
use ludwig_qualify::fixture::{Fixture, default_fixture_path};
use ludwig_qualify::report::{Check, Report, Step, Verdict};
use ludwig_qualify::runner::{self, Event};

const USAGE: &str = "usage: ludwig qualify [--backend occt|truck] [--fixture PATH] [--out PATH] [--timeout SECS]";
const DEFAULT_TIMEOUT_SECS: u64 = 600;

/// What the worker thread sends back.
enum Msg {
    Backend(BackendInfo),
    Step(Step),
    Check(Check),
    Done(Box<Report>),
}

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
    let mut timeout = Duration::from_secs(DEFAULT_TIMEOUT_SECS);
    while let Some(flag) = it.next() {
        let value = it.next().ok_or((2, format!("{flag} needs a value\n{USAGE}")))?;
        match flag.as_str() {
            "--backend" => backend = value,
            "--fixture" => fixture = PathBuf::from(value),
            "--out" => out = Some(PathBuf::from(value)),
            "--timeout" => match value.parse::<u64>() {
                Ok(secs) if secs > 0 => timeout = Duration::from_secs(secs),
                _ => return Err((2, format!("--timeout needs whole seconds > 0, got {value:?}"))),
            },
            _ => return Err((2, format!("unknown argument {flag}\n{USAGE}"))),
        }
    }
    let fixture = Fixture::load(&fixture).map_err(|e| (2, e.to_string()))?;
    let scratch = std::env::temp_dir().join(format!("ludwig-qualify-{}", std::process::id()));
    std::fs::create_dir_all(&scratch).map_err(|e| (2, format!("{}: {e}", scratch.display())))?;
    let report = supervise(backend, fixture, &scratch, timeout);
    let _ = std::fs::remove_dir_all(&scratch);
    let report = report?;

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

/// Runs the fixture on a worker thread that owns the kernel (adapters need
/// not be `Send`) and waits at most `timeout` between results. On a timeout the
/// worker is abandoned; process exit ends it.
fn supervise(
    backend: String,
    fixture: Fixture,
    scratch: &std::path::Path,
    timeout: Duration,
) -> Result<Report, (u8, String)> {
    let name = fixture.name.clone();
    let (tx, rx) = mpsc::channel::<Result<Msg, (u8, String)>>();
    let dir = scratch.to_owned();
    std::thread::spawn(move || {
        let mut kernel = match open(&backend) {
            Ok(k) => k,
            Err(e) => return drop(tx.send(Err(e))),
        };
        let _ = tx.send(Ok(Msg::Backend(kernel.info())));
        let report = runner::run_observed(&fixture, kernel.as_mut(), &dir, &mut |event| {
            let _ = tx.send(Ok(match event {
                Event::Step(s) => Msg::Step(s.clone()),
                Event::Check(c) => Msg::Check(c.clone()),
            }));
        });
        let _ = tx.send(Ok(Msg::Done(Box::new(report))));
    });

    let (mut info, mut steps, mut checks) = (None, Vec::new(), Vec::new());
    let (reason, millis) = loop {
        match rx.recv_timeout(timeout) {
            Ok(Ok(Msg::Done(report))) => return Ok(*report),
            Ok(Ok(Msg::Backend(b))) => info = Some(b),
            Ok(Ok(Msg::Step(s))) => {
                eprintln!("{} {} ({:.0} ms)", if s.ok { "ok  " } else { "err " }, s.name, s.millis);
                steps.push(s);
            }
            Ok(Ok(Msg::Check(c))) => checks.push(c),
            Ok(Err(e)) => return Err(e),
            Err(RecvTimeoutError::Timeout) => {
                break (format!("nothing completed within {} s", timeout.as_secs()), timeout.as_secs_f64() * 1e3);
            }
            Err(RecvTimeoutError::Disconnected) => break ("the worker thread ended without a report".to_owned(), 0.0),
        }
    };
    let Some(info) = info else { return Err((2, format!("backend did not open: {reason}"))) };
    let last = steps.last().map_or("(none)".to_owned(), |s: &Step| s.name.clone());
    steps.push(Step { name: "watchdog".into(), ok: false, error: Some(format!("{reason}; last step {last}")), millis });
    Ok(Report::new(name, info.into(), steps, checks))
}

fn open(backend: &str) -> Result<Box<dyn KernelAdapter>, (u8, String)> {
    let result = match backend {
        "occt" => ludwig_geometry_occt::open(),
        "truck" => ludwig_geometry_truck::open(),
        other => return Err((2, format!("unknown backend {other:?}; available: occt, truck"))),
    };
    result.map_err(|e| (if e.code == KernelErrorCode::BackendUnavailable { 3 } else { 2 }, e.to_string()))
}
