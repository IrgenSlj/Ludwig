# Modeling fixtures

Each fixture is a fixed, invented experiment that every kernel candidate runs
unchanged. The specification is written before any backend is tried, and the
expected numbers are derived analytically so a result can be checked without
trusting the kernel that produced it.

| File | Purpose |
|---|---|
| [frame-detail.md](frame-detail.md) | The specification: geometry, operation order, expected values, failure cases, exchange check, pass criteria. |
| [frame-detail.json](frame-detail.json) | The same experiment as machine-readable data, for driving both candidate harnesses. Keep identical to the markdown. |

Run results are machine-specific and stay untracked in
`research/modeling-kernel/<candidate>/<date>/`. Only the backend decision and
its acceptance criteria are committed, in `docs/DECISIONS.md`.

To add a fixture, follow the same shape: exact analytic expectations, a
declared tolerance, deliberate failure cases, and an exchange check in an
independent tool. A fixture that cannot be checked by hand is not a fixture.
