#!/usr/bin/env bash
# Repeat all tests or one geometry property. Preserve each failure in the job log.
set -euo pipefail
runs=${RUNS:-20}
[[ "$runs" =~ ^[1-9][0-9]*$ ]] || { echo "Use a positive run count" >&2; exit 2; }
case "${FOCUS:-workspace}" in
  workspace)
    args=(--workspace)
    # The extra build time pays back on repeated full runs. Keep single and focused runs as in development.
    if [[ $runs != 1 ]]; then
      args+=(--config profile.test.package.ludwig-kernel.opt-level=1)
    fi
    ;;
  slanting_bodies_add_up|turned_shapes_anywhere) args=(-p ludwig-kernel --test kernel "$FOCUS") ;;
  *) echo "Unknown test group" >&2; exit 2 ;;
esac
cargo test --locked --no-run -q "${args[@]}"
log=$(mktemp)
trap 'rm -f "$log"' EXIT
failed=0
summary=${GITHUB_STEP_SUMMARY:-/dev/null}
echo "Repeating ${FOCUS:-workspace} for $runs runs with cargo test --locked --no-fail-fast ${args[*]}" | tee -a "$summary"
for ((i=1; i<=runs; ++i)); do
  seed=$((RANDOM * 32768 + RANDOM))
  status=0
  PROPTEST_RNG_SEED=$seed cargo test --locked --no-fail-fast "${args[@]}" > "$log" 2>&1 || status=$?
  if (( status == 0 )) && [[ ${FOCUS:-workspace} != workspace ]] && ! grep -q '^test result: ok. 1 passed' "$log"; then
    echo "Expected exactly one matching test" >> "$log"
    status=1
  fi
  if (( status )); then
    failed=$((failed+1))
    echo "- Run $i failed with exit $status, property seed $seed" | tee -a "$summary"
    cat "$log"
  else
    echo "Run $i passed, property seed $seed"
  fi
done
echo "$failed of $runs runs failed" | tee -a "$summary"
(( failed == 0 ))
