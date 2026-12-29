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
- **On CI** the Rust run and the site's build stay at level 0: each builds from nothing, where level 1 costs more than it saves. So the
  tests also run unoptimised at every push. The wasm run is at level 1.
- **No documentation tests** (`doctest = false` in each crate): there are none, and looking for them took 38 s.
- **The browsers come last and alone,** as they measure times.
- **Rejected:** running only the tests of the crates that changed (the whole native run is 20 s, and a missed neighbour costs a round);
  the wasm tests on CI alone (a difference found after the push costs more than the minute here).
