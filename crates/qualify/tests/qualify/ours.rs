//! The fixture on Ludwig's own kernel: the run streams exactly what its report records. The kernel can't cut one body by
//! another before step S2 (docs/KERNEL.md), so the run ends there, by name, and is no pass. `crates/engine` holds the
//! fixture's values on this kernel, as it sweeps the opening with the outline.

use ludwig_geometry::kernel::KernelErrorCode;
use ludwig_kernel::SolidKernel;
use ludwig_qualify::fixture::{Fixture, default_fixture_path};
use ludwig_qualify::report::Verdict;
use ludwig_qualify::runner::{self, Event};

#[test]
fn a_run_on_our_kernel_streams_its_report_and_says_where_it_stops() {
    let fixture = Fixture::load(&default_fixture_path()).expect("fixture");
    let mut streamed = (vec![], vec![]);
    let report = runner::run_observed(&fixture, &mut SolidKernel::default(), &std::env::temp_dir(), &mut |e| match e {
        Event::Step(s) => streamed.0.push((s.name.clone(), s.ok)),
        Event::Check(c) => streamed.1.push(c.id.clone()),
    });
    let steps: Vec<_> = report.steps.iter().map(|s| (s.name.clone(), s.ok)).collect();
    let checks: Vec<_> = report.checks.iter().map(|c| c.id.clone()).collect();
    assert_eq!(streamed, (steps, checks));

    let names: Vec<_> = streamed.0.iter().map(|(name, ok)| (name.as_str(), *ok)).collect();
    assert_eq!(names, [("base.prism", true), ("base.cutter", true), ("base.cut", false)]);
    let why = report.steps[2].error.as_ref().expect("a reason");
    assert!(format!("{why:?}").contains(KernelErrorCode::Unsupported.as_str()), "{why:?}");
    assert_eq!(report.verdict, Verdict::Fail);
}
