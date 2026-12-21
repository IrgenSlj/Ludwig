//! The fixture on Truck: the run must finish (no hang in `place`), stream
//! exactly what the report records, and keep the documented findings.

use std::sync::mpsc;
use std::time::Duration;

use ludwig_qualify::fixture::{Fixture, default_fixture_path};
use ludwig_qualify::report::Verdict;
use ludwig_qualify::runner::{self, Event};

#[test]
fn truck_run_completes_and_streams_the_report() {
    let fixture = Fixture::load(&default_fixture_path()).expect("fixture");
    let scratch = std::env::temp_dir().join(format!("ludwig-truck-test-{}", std::process::id()));
    std::fs::create_dir_all(&scratch).unwrap();
    let dir = scratch.clone();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut kernel = ludwig_geometry_truck::open().unwrap();
        let (mut steps, mut checks) = (0usize, 0usize);
        let report = runner::run_observed(&fixture, kernel.as_mut(), &dir, &mut |e| match e {
            Event::Step(_) => steps += 1,
            Event::Check(_) => checks += 1,
        });
        tx.send((report, steps, checks)).unwrap();
    });
    let (report, steps, checks) = rx.recv_timeout(Duration::from_secs(600)).expect("Truck run hung");
    let _ = std::fs::remove_dir_all(&scratch);

    assert_eq!((steps, checks), (report.steps.len(), report.checks.len()));
    assert!(report.steps.iter().filter(|s| s.name.ends_with(".place")).all(|s| s.ok), "occurrences place");
    // Findings recorded in crates/geometry-truck/README.md; a change means re-qualify.
    assert_eq!(report.verdict, Verdict::Fail);
    let volume = report.checks.iter().find(|c| c.id == "base.volume").expect("base.volume");
    let delta = volume.delta.expect("numeric");
    assert!((-800.0..-600.0).contains(&delta), "mesh volume error {delta} mm³");
}
