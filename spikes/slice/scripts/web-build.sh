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
# Luau (mlua vendored C++) on wasm32-unknown-unknown needs the wasi-sdk 34
# C sysroot (K7 recipe: spikes/script/web/build.sh). Without it this build
# cannot run scripts; fail loudly instead of producing a stub binary.
# (A wasi-less stub build is still possible by hand with
# --no-default-features and no --features web-luau below.)
WASI_SDK_PATH="${WASI_SDK_PATH:-/home/chaple/.cache/rowl-k7/wasi/wasi-sdk-34.0-x86_64-linux}"
if [ ! -x "$WASI_SDK_PATH/bin/clang" ]; then
  echo "HATA: wasi-sdk bulunamadi: $WASI_SDK_PATH/bin/clang" >&2
  echo "WASI_SDK_PATH ile wasi-sdk 34 dizinini gosterin (web Luau derlemesi icin gerekli)." >&2
  exit 1
fi
WASI_LIB=$WASI_SDK_PATH/share/wasi-sysroot/lib/wasm32-wasip1
export CC_wasm32_unknown_unknown=$WASI_SDK_PATH/bin/clang
export CXX_wasm32_unknown_unknown=$WASI_SDK_PATH/bin/clang++
export AR_wasm32_unknown_unknown=$WASI_SDK_PATH/bin/llvm-ar
export CXXSTDLIB_wasm32_unknown_unknown=c++
export CFLAGS_wasm32_unknown_unknown=--target=wasm32-wasip1
export LUAU_CXXFLAGS="--target=wasm32-wasip1 -fexceptions -fwasm-exceptions -mllvm -wasm-use-legacy-eh=false"
export CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS="-Lnative=$WASI_LIB/eh -Lnative=$WASI_LIB -lstatic=c++abi -lstatic=unwind -lstatic=wasi-emulated-process-clocks -lstatic=c"
if ! command -v wasm-bindgen >/dev/null 2>&1; then
  VER=$(awk '/^name = "wasm-bindgen"$/{getline; gsub(/"/,"",$3); print $3; exit}' Cargo.lock)
  echo "== wasm-bindgen-cli bulunamadi; $VER surumu kuruluyor (ag gerekebilir)"
  cargo install wasm-bindgen-cli --version "$VER"
fi
cargo build -p slice-player --lib --release --features web-luau --target "$TARGET"
WASM_OUT="${CARGO_TARGET_DIR:-target}/$TARGET/release/slice_player.wasm"
wasm-bindgen --target web --no-typescript --out-dir target/web "$WASM_OUT"
cp web/index.html target/web/index.html
cp web/wasi.js target/web/wasi.js
ls -l target/web
echo "== sunmak icin: python3 -m http.server 8000 --directory target/web"
echo "== sonra: http://127.0.0.1:8000/?autoplay=3"
