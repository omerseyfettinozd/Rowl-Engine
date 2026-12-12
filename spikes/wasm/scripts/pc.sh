#!/usr/bin/env bash
# Builds the wasm guest first, then the host benchmark, and stores the
# single JSON document in results/pc.json.
# Usage: bash scripts/pc.sh [--quick]
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p results

quick_arg=""
case "${1:-}" in
  "") ;;
  --quick) quick_arg="--quick" ;;
  *) echo "Kullanim: scripts/pc.sh [--quick]" >&2; exit 2 ;;
esac

cargo build -p guest --target wasm32-unknown-unknown --release
cargo build -p wasm-host --bin wasm-bench --release

target_dir="${CARGO_TARGET_DIR:-target}"
bin="$target_dir/release/wasm-bench"

code=0
if command -v timeout >/dev/null 2>&1; then
  # Word splitting of quick_arg is intentional: empty or one validated flag.
  # shellcheck disable=SC2086
  timeout 900 "$bin" $quick_arg > results/pc.json || code=$?
else
  # shellcheck disable=SC2086
  "$bin" $quick_arg > results/pc.json || code=$?
fi

cat results/pc.json
exit "$code"
