#!/usr/bin/env bash
# The full check of a round: every gate in AGENTS.md, side by side where they share nothing. The last line counts: `check: green`.
# The comparison kernel's tests run too when the solids' code differs from what is pushed, or with OCCT=1.
# `tools/check.sh code` is the small one, before a commit: format, lints and all native tests side by side, in one wait, and no page.
# `tools/check.sh rest` is what the small one leaves out: for a commit that is green there, whose lints and native tests would only run twice.
# Each part's output stays in target/check/PART.txt. Why it is laid out so: docs/decisions/checks.md.
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1
out=target/check; rm -rf "$out"; mkdir -p "$out"
part() { local n=$1 t=$SECONDS rc; shift; "$@" > "$out/$n.txt" 2>&1; rc=$?; echo "$n $rc $((SECONDS - t))s" | tee -a "$out/done"; }
wasi() { cargo test -q --locked --target wasm32-wasip1 "$@"; }
flat=(-p ludwig-math -p ludwig-plane -p ludwig-book -p ludwig-sketchbook -p ludwig-drafting -p ludwig-material -p ludwig-paint)
solids='^crates/(math|plane|kernel|geometry|geometry-occt|engine|qualify)/'
page() { node tools/site.mjs && node tools/page-check.mjs; }

part fmt cargo fmt --all --check
[[ ${1:-} == code ]] || ( part deny cargo deny check ) &
# In a folder of its own: in one folder cargo lets the lints and the tests build only one after the other.
[[ ${1:-} == rest ]] || ( part clippy cargo clippy -j 4 --target-dir target/clippy --workspace --all-targets --locked -q -- -D warnings ) &
(
  export RUSTFLAGS="-D warnings" # one set of flags, so that the tests and the program share one build
  [[ ${1:-} == rest ]] || part test cargo nextest run --build-jobs 6 --workspace --locked --no-fail-fast --status-level fail
  [[ ${1:-} == code ]] && exit
  part cli cargo build -q --locked -p ludwig-cli
  if [[ ${OCCT:-} ]] || git diff --name-only origin/main 2>/dev/null | grep -qE "$solids"; then
    part occt cargo test -q --locked -p ludwig-cli --features occt --no-fail-fast
  fi
) &
[[ ${1:-} == code ]] || (
  part pad tools/pad.sh
  part wasi-build wasi -j 4 --no-run -p ludwig-kernel "${flat[@]}"
  ( part wasi-kernel wasi --no-fail-fast -p ludwig-kernel ) & # as long as all the others: beside them
  part wasi wasi --no-fail-fast "${flat[@]}"
  wait
) &
wait
# It measures times: so alone, at the end. The same flags as above, or it builds the program again in the middle of that.
if [[ ${1:-} != code ]]; then
  RUSTFLAGS="-D warnings" AT_ONCE=4 part padcheck node tools/pad-check.mjs
  part page page
fi

red=$(awk '$2 != 0 {printf " %s", $1}' "$out/done")
[[ -z $red ]] && { echo "check: green, ${SECONDS}s"; exit 0; }
for n in $red; do echo "--- $n"; grep -hE '^error|FAILED|panicked|FAIL |✗|not ok' "$out/$n.txt" | head -12; grep -A12 '"fails": \[$' "$out/$n.txt"; done
echo "check: RED:$red ($out)"; exit 1
