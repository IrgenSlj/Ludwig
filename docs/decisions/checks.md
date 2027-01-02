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
  of the browsers' part, and checks that read times or wait for a frame failed. Since 2027-01-02 it is the everyday set, none: with
  `-D warnings` here alone, each checkout built every crate twice, its dependencies too. Warnings are refused by the lints' part.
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

## Side by side on GitHub (2026-12-31)

- **Chosen:** the Rust tests run on three machines there (the program's, the kernel's, all others) and the page checks on four (`SHARE=2/4 node
  tools/pad-check.mjs`); the publish waited for all until 2027-01-02, and now for the build alone: every check has run before the push on a computer with a graphics card, and without one they only warn (V592). From the push to the answer on main: Rust 314 s (the median of 39 green rounds), the site 394 s (of 32). Split, on a branch: Rust 172 to 238 s in four rounds, the site 185 to 267 in three. Here all parts run in one go as
  before, with the same 101 page checks.
- **Dealt by length** (2027-01-01, `tools/pad-check/dealt.mjs`): the page checks went to the machines by their place in the list, so one new check moved all
  after it. The two longest of 3D came to one machine, on an evening when GitHub's were 1.4 times slower (the page before, run again, was too), and
  one had no answer within its minute, twice. Now the longest goes first, to the machine with the least to do, and at most two heavy ones run beside each other.
  A part that is missing from the list of the long ones counts as light: `view-menu` (140 s there) and `picture` ran as third and fourth beside two heavy ones, and
  four parts had no answer within their minute (2027-01-02). The list now has what each took there in two runs; whoever adds a part that takes 20 s writes it in.
  The paint that goes by the clock comes after all others: beside 3D its water was dry before the check looked.
- **The random tool calls** open their damaged books in four tests for each share: the same 2,400 books, none left out. One share alone took 39 s, longer than
  all other native tests; the longest of the sixteen takes 14. A long hunt (`ODD_CALLS`) and a single book (`ODD_ONLY`) run whole, in the first of the four.
- **At night** each of the three hunts runs, whatever the one before it found: a red first one had kept the hand at random from running for three nights.

## No debug info in test builds (2026-12-31)

- **Chosen:** `debug = false`. With line tables a Mac keeps every object file: 293,546 in one folder after two and a half days, and each call of the compiler
  reads their list (442 ms, with an empty folder 20). All our crates built again took 22.6 s, 7.7 s with the objects moved away. Panics name their file and
  line without it. For lines in a backtrace: `CARGO_PROFILE_DEV_DEBUG=line-tables-only cargo test …`.

## The same checks, sooner (V459, 2027-01-01)

Two days had 39 hours of work in them, 13 of those spent waiting for a check. No check was taken out.

- **The wasm tests** of a program with 40 or more run as four programs side by side, as wasm has one thread; the shares must add up to the list of tests, or the
  run fails. The drafting tools' took 59 s and take 21, the kernel's 58 and 19, with the same tests passed. `WASI_SHARE=1` runs them in one.
- **The page's four modules** are built by one call of cargo: 30 s became 23 after an edit in `book`, 43 became 28 from nothing, the same bytes.
- **Browsers are kept for the next part.** Each part has a room of its own in one: tabs, storage and errors as in a browser just started. All parts took 139 s and take 124.
- **One wait before a commit:** `tools/check.sh code` runs format, lints and all native tests side by side. The lints build in a folder of their own, as cargo lets one
  build at a time into a folder. 176 s with much to build, where the three one after another were three waits.
- **Nothing twice for one commit:** `tools/check.sh rest` is the full check without the lints and native tests, for sources on which the small one is green.
- **Some parts alone:** `node tools/pad-check.mjs curves rail`. `CARD=none` draws 3D without a graphics card, as GitHub's machines do.
- **Rejected:** skipping the parts that a change seems not to touch: the one fault this round was in a part nobody had thought of.
