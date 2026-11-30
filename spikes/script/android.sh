#!/usr/bin/env bash
# Android (arm64) derlemesi. Kullanım: ./android.sh luau|jit|lua54
set -euo pipefail
NDK=${ANDROID_NDK_HOME:-$HOME/Android/Sdk/ndk/28.2.13676358}
T=$NDK/toolchains/llvm/prebuilt/linux-x86_64
export CC_aarch64_linux_android=$T/bin/aarch64-linux-android29-clang
export CXX_aarch64_linux_android=$T/bin/aarch64-linux-android29-clang++
export AR_aarch64_linux_android=$T/bin/llvm-ar
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$CC_aarch64_linux_android
export NDK_CLANG_RT_DIR=$(dirname "$(find "$T/lib/clang" -name libclang_rt.builtins-aarch64-android.a | head -1)")
CARGO_TARGET_DIR=target/$1 cargo build --release --target aarch64-linux-android --features "$1"
