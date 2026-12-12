#!/usr/bin/env bash
# Headless slice bot on Android (Honor via adb). Builds aarch64, pushes the
# binary + game/ to /data/local/tmp/slice, runs it there and pulls results.
# Usage: scripts/bot-android.sh
set -euo pipefail
cd "$(dirname "$0")/.."
SDK=${ANDROID_HOME:-$HOME/Android/Sdk}
NDK=$SDK/ndk/28.2.13676358
TC=$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$TC/aarch64-linux-android26-clang
export CC_aarch64_linux_android=$TC/aarch64-linux-android26-clang
export CXX_aarch64_linux_android=$TC/aarch64-linux-android26-clang++
export AR_aarch64_linux_android=$TC/llvm-ar

mkdir -p /tmp/claude-1000 results
exec 9>/tmp/claude-1000/honor.lock
flock 9

cargo build --offline --release -p slice-bot --target aarch64-linux-android
BIN=target/aarch64-linux-android/release/slice-bot
REMOTE=/data/local/tmp/slice
adb shell "rm -rf $REMOTE/game $REMOTE/results; mkdir -p $REMOTE/results"
adb push "$BIN" "$REMOTE/slice-bot" >/dev/null
adb push game "$REMOTE/game" >/dev/null
adb push "$NDK/toolchains/llvm/prebuilt/linux-x86_64/sysroot/usr/lib/aarch64-linux-android/libc++_shared.so" "$REMOTE/" >/dev/null
adb shell "chmod 755 $REMOTE/slice-bot"
adb shell "LD_LIBRARY_PATH=$REMOTE $REMOTE/slice-bot --game $REMOTE/game --out $REMOTE/results/d1-bot-android.json"
adb pull "$REMOTE/results/d1-bot-android.json" results/d1-bot-android.json >/dev/null
adb pull "$REMOTE/results/telemetry.jsonl" results/telemetry-android.jsonl >/dev/null || true
echo "sonuç: results/d1-bot-android.json"
