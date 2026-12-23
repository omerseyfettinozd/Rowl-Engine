#!/usr/bin/env bash
# Local gate, no CI needed. Runs every step, reports all failures, exits 1 if any failed.
# A missing tool is a failure, never a skip.
cd "$(dirname "$0")" || exit 1
failed=()
step() {
  local name=$1 log start=$SECONDS
  shift
  log=$(mktemp)
  if "$@" >"$log" 2>&1; then
    printf 'ok    %-8s %3ds\n' "$name" $((SECONDS - start))
  else
    printf 'FAIL  %-8s %3ds\n' "$name" $((SECONDS - start))
    cat "$log"
    failed+=("$name")
  fi
  rm -f "$log"
}
step lock   cargo metadata --locked --format-version 1
step fmt    cargo fmt --all --check
step layers cargo xtask check-layers
step clippy cargo clippy --locked --workspace --all-targets -- -D warnings
step test   cargo test --locked --workspace
step deny   cargo deny --locked check
if ((${#failed[@]})); then
  echo "check: FAILED (${failed[*]})"
  exit 1
fi
echo "check: ok"
