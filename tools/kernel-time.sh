#!/usr/bin/env bash
# Compare two settings on the same runner. Work only on temporary copies of the committed tree.
set -euo pipefail
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
export PROPTEST_RNG_SEED=338 CARGO_INCREMENTAL=0
summary=${GITHUB_STEP_SUMMARY:-/dev/null}
git rev-parse HEAD
rustc -Vv
cargo fetch --locked --target "$(rustc -vV | sed -n 's/^host: //p')"

measure() {
  local phase=$1 start=$SECONDS
  shift
  cargo test --offline --locked --config "profile.test.package.ludwig-kernel.opt-level=$level" "$@"
  echo "- Level $level, $phase took $((SECONDS-start)) seconds" | tee -a "$summary"
}

for level in 0 1; do
  dir="$tmp/$level"
  mkdir "$dir"
  git archive HEAD | tar -x -C "$dir"
  (
    cd "$dir"
    export CARGO_TARGET_DIR="$PWD/target"
    measure 'cold workspace build' --workspace --no-run
    measure 'kernel test build on its own' -p ludwig-kernel --test kernel --no-run
    measure 'warm kernel tests' -p ludwig-kernel --test kernel --no-fail-fast
    # Change a source file without changing the test workload.
    printf '\n// Rebuild the kernel.\n' >> crates/kernel/src/lib.rs
    measure 'workspace rebuild after edit' --workspace --no-run
  )
  rm -rf "$dir"
done
