#!/usr/bin/env bash
# Web derlemesi: slice-player'i wasm32-unknown-unknown icin derler,
# wasm-bindgen ile JS baglayicisi uretir ve statik ciktiyi target/web/ altina koyar.
# Kullanim: scripts/web-build.sh
# Sonra: python3 -m http.server 8000 --directory target/web
#        http://127.0.0.1:8000/?autoplay=3
set -euo pipefail
cd "$(dirname "$0")/.."   # spikes/slice
export TMPDIR="$PWD/target/.tmp"
mkdir -p "$TMPDIR" target/web
TARGET=wasm32-unknown-unknown
if ! command -v wasm-bindgen >/dev/null 2>&1; then
  VER=$(awk '/^name = "wasm-bindgen"$/{getline; gsub(/"/,"",$3); print $3; exit}' Cargo.lock)
  echo "== wasm-bindgen-cli bulunamadi; $VER surumu kuruluyor (ag gerekebilir)"
  cargo install wasm-bindgen-cli --version "$VER"
fi
cargo build -p slice-player --lib --release --target "$TARGET"
wasm-bindgen --target web --no-typescript --out-dir target/web "target/$TARGET/release/slice_player.wasm"
cp web/index.html target/web/index.html
ls -l target/web
echo "== sunmak icin: python3 -m http.server 8000 --directory target/web"
echo "== sonra: http://127.0.0.1:8000/?autoplay=3"
