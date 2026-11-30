#!/usr/bin/env bash
# Kullanım: WASI_SDK_PATH=… WASM_BINDGEN=… ./build.sh   → site/pkg
# Bayraklar mlua 0.12.3 `tests/wasm/setup.sh` ile aynı.
set -euo pipefail
cd "$(dirname "$0")"
: "${WASI_SDK_PATH:?wasi-sdk 34 dizini}"
lib=$WASI_SDK_PATH/share/wasi-sysroot/lib/wasm32-wasip1
export CC_wasm32_unknown_unknown=$WASI_SDK_PATH/bin/clang
export CXX_wasm32_unknown_unknown=$WASI_SDK_PATH/bin/clang++
export AR_wasm32_unknown_unknown=$WASI_SDK_PATH/bin/llvm-ar
export CXXSTDLIB_wasm32_unknown_unknown=c++
export CFLAGS_wasm32_unknown_unknown=--target=wasm32-wasip1
export LUAU_CXXFLAGS="--target=wasm32-wasip1 -fexceptions -fwasm-exceptions -mllvm -wasm-use-legacy-eh=false"
export CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS="-Lnative=$lib/eh -Lnative=$lib -lstatic=c++abi -lstatic=unwind -lstatic=wasi-emulated-process-clocks -lstatic=c"
cargo build --release --target wasm32-unknown-unknown
"${WASM_BINDGEN:-wasm-bindgen}" --target web --out-dir site/pkg target/wasm32-unknown-unknown/release/script_web.wasm
