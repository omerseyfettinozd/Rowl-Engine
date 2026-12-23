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
    printf 'ok    %-26s %3ds\n' "$name" $((SECONDS - start))
  else
    printf 'FAIL  %-26s %3ds\n' "$name" $((SECONDS - start))
    cat "$log"
    failed+=("$name")
  fi
  rm -f "$log"
}
portable=(-p rowl-platform -p rowl-util -p rowl-telemetry -p rowl-schema -p rowl-scene -p rowl-module -p rowl-story -p rowl-save -p rowl-vfs -p rowl-runtime)
step lock   cargo metadata --locked --format-version 1
step fmt    cargo fmt --all --check
step layers cargo xtask check-layers
step api    cargo xtask check-api
step clippy cargo clippy --locked --workspace --all-targets -- -D warnings
step test   cargo test --locked --workspace
for t in wasm32-unknown-unknown x86_64-pc-windows-msvc aarch64-linux-android aarch64-apple-darwin; do
  # Crates that build C code need an SDK of the target; they are checked on real devices instead.
  step "${t%%-unknown*}" cargo clippy --locked --target "$t" "${portable[@]}" -- -D warnings
done
step deny   cargo deny --locked check
if ((${#failed[@]})); then
  echo "check: FAILED (${failed[*]})"
  exit 1
fi
echo "check: ok"
