#!/usr/bin/env bash
# Web build: builds the guest, builds wasmi-web for
# wasm32-unknown-unknown, runs wasm-bindgen with --target web into
# target/web/ and copies index.html next to the generated files.
# Usage: scripts/web.sh
# Then:  python3 -m http.server 8000 --directory target/web
#        http://127.0.0.1:8000/?quick=1
set -euo pipefail
cd "$(dirname "$0")/.."   # spikes/wasm
export TMPDIR="$PWD/target/.tmp"
mkdir -p "$TMPDIR" target/web
TARGET=wasm32-unknown-unknown
if ! command -v wasm-bindgen >/dev/null 2>&1; then
  VER=$(awk '/^name = "wasm-bindgen"$/{getline; gsub(/"/,"",$3); print $3; exit}' Cargo.lock)
  echo "== wasm-bindgen-cli bulunamadi; $VER surumu kuruluyor (ag gerekebilir)"
  cargo install wasm-bindgen-cli --version "$VER"
fi
cargo build -p guest --target "$TARGET" --release
cargo build -p wasmi-web --lib --release --target "$TARGET"
target_dir="${CARGO_TARGET_DIR:-target}"
wasm-bindgen --target web --no-typescript --out-dir target/web "$target_dir/$TARGET/release/wasmi_web.wasm"
cp web/index.html target/web/index.html
ls -l target/web
echo "== sunmak icin: python3 -m http.server 8000 --directory target/web"
echo "== sonra: http://127.0.0.1:8000/?quick=1"
