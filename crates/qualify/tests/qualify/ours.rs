//! The fixture on Ludwig's own kernel: the run streams exactly what its report records. Every step and
//! check of it passes but the exchange files, so it is no pass. Our kernel writes the parts of a book as STEP (K5c, tested in `cli`),
//! not one shape in a unit of choice, and reads none before K6 (docs/KERNEL.md).

use ludwig_geometry::kernel::KernelErrorCode;
use ludwig_kernel::SolidKernel;
use ludwig_qualify::fixture::{Fixture, default_fixture_path};
use ludwig_qualify::report::Verdict;
use ludwig_qualify::runner::{self, Event};

#[test]
fn a_run_on_our_kernel_passes_all_but_exchange() {
    let fixture = Fixture::load(&default_fixture_path()).expect("fixture");
    let mut streamed = (vec![], vec![]);
    let report = runner::run_observed(&fixture, &mut SolidKernel::default(), &std::env::temp_dir(), &mut |e| match e {
        Event::Step(s) => streamed.0.push((s.name.clone(), s.ok)),
        Event::Check(c) => streamed.1.push(c.id.clone()),
    });
    let steps: Vec<_> = report.steps.iter().map(|s| (s.name.clone(), s.ok)).collect();
    let checks: Vec<_> = report.checks.iter().map(|c| c.id.clone()).collect();
    assert_eq!(streamed, (steps, checks));

    let failed: Vec<_> = streamed.0.iter().filter(|(_, ok)| !ok).map(|(name, _)| name.as_str()).collect();
    assert_eq!(failed, ["step.mm.write", "step.m.write"]);
    let why = report.steps.iter().filter_map(|s| s.error.as_ref());
    assert!(why.clone().count() == 2 && why.into_iter().all(|w| w.contains(KernelErrorCode::Unsupported.as_str())));
    let wrong: Vec<_> = report.checks.iter().filter(|c| !c.pass).collect();
    assert!(wrong.is_empty(), "{wrong:?}");
    assert!(report.checks.len() > 80, "{}", report.checks.len());
    assert_eq!(report.verdict, Verdict::Fail);
}
