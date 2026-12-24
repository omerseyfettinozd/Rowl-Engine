# To be read by `source`: how the C++ parts of the web player are made. Needs wasi-sdk 34
# (WASI_SDK_PATH). https://github.com/WebAssembly/wasi-sdk/releases/tag/wasi-sdk-34
sdk=${WASI_SDK_PATH:-$HOME/.cache/rowl-wasi/wasi-sdk-34.0-x86_64-linux}
[ -x "$sdk/bin/clang++" ] || { echo "no wasi-sdk 34 in $sdk; set WASI_SDK_PATH" >&2; return 1 2>/dev/null || exit 1; }
lib=$sdk/share/wasi-sysroot/lib/wasm32-wasip1
export CC_wasm32_unknown_unknown=$sdk/bin/clang
export CXX_wasm32_unknown_unknown=$sdk/bin/clang++
export AR_wasm32_unknown_unknown=$sdk/bin/llvm-ar
export CXXSTDLIB_wasm32_unknown_unknown=c++
export CFLAGS_wasm32_unknown_unknown=--target=wasm32-wasip1
export CXXFLAGS_wasm32_unknown_unknown=--target=wasm32-wasip1
export LUAU_CXXFLAGS="--target=wasm32-wasip1 -fexceptions -fwasm-exceptions -mllvm -wasm-use-legacy-eh=false"
export CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS="-Lnative=$lib/eh -Lnative=$lib -lstatic=c++abi -lstatic=unwind -lstatic=wasi-emulated-process-clocks -lstatic=c"
