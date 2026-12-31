# How the checks are built and run

## Every check in every round, at level 1, by one command (V350, 2026-12-29)

- **Chosen:** `tools/check.sh` runs all the gates of a round; no check was taken out to make it faster. Our own crates are built at
  level 1 for tests (`profile.dev`). Overflow and debug checks stay on.
- **Measured** on the owner's computer:

  | | Level 0 | Level 1 |
  |---|---|---|
  | The 2,719 native tests, run | 57 s | 20 s |
  | The kernel's tests on wasm, run | 218 s beside the rest | 37 s alone |
  | All native tests built from nothing | 27 s | 75 s |
  | Built again after an edit in `kernel` or `drafting` | 9 to 15 s | 2 to 3 s |

  Level 1 was timed second after each edit. So the last row says that it costs no more, and not how much less.
- **A full check** took 421 s before, without the page check. Now it takes 160 s with it when `kernel` and `drafting` are built again,
  and 419 s from nothing with the comparison kernel's tests.
- **One set of compiler flags** for the tests, the program and the browsers' part. With two, the program was built again in the middle
  of the browsers' part, and checks that read times or wait for a frame failed.
- **On CI** the Rust run and the site's build stay at level 0: each builds from nothing, where level 1 costs more than it saves. So the
  tests also run unoptimised at every push. The wasm run is at level 1.
- **No documentation tests** (`doctest = false` in each crate): there are none, and looking for them took 38 s.
- **The browsers come last and alone,** as they measure times.
- **Rejected:** running only the tests of the crates that changed (the whole native run is 20 s, and a missed neighbour costs a round);
  the wasm tests on CI alone (a difference found after the push costs more than the minute here).

## Two lints hold the code's own rules (V403, 2026-12-31)

- **Chosen:** each crate's root refuses, outside tests, an `unwrap()` and a function over 100 lines. A value that is always there says why
  with `expect("…")`. A function that reads better whole, such as one table of verbs, says so beside it with
  `#[expect(clippy::too_many_lines, reason = "…")]`, which the compiler refuses again once the function is short.
- **Every edit is named** where a person is asked: `summary/edits.rs` for the line they read, `weight.rs` for whether they are asked at all. No
  `_ =>` there, so a new kind of edit does not build until both know it. A removed material went by unasked until then.
- **Rejected:** the lints for the whole workspace: the test programs in `tests/` would be held to them too, where an `unwrap()` is the check.
