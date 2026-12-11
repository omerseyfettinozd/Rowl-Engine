#!/usr/bin/env bash
# Android ölçümü: aarch64 derle, klipleri + ikiliyi telefona push et, koş, JSON çek.
# Kullanım: scripts/android.sh [build|run] [ikiliye ek argümanlar...]
set -euo pipefail
cd "$(dirname "$0")/.."

SDK=${ANDROID_HOME:-$HOME/Android/Sdk}
NDK=$SDK/ndk/28.2.13676358
TC=$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$TC/aarch64-linux-android28-clang
export CC_aarch64_linux_android=$TC/aarch64-linux-android28-clang
export AR_aarch64_linux_android=$TC/llvm-ar

ACTION="${1:-run}"
if [ $# -gt 0 ]; then shift; fi

cargo build --release --target aarch64-linux-android
BIN=target/aarch64-linux-android/release/video-bench
ls -la "$BIN"
[ "$ACTION" = build ] && exit 0

ls clips/*.ivf >/dev/null 2>&1 || { echo "HATA: önce scripts/make-clips.sh koşun (PC'de)"; exit 1; }

mkdir -p /tmp/claude-1000 results
EXTRA="$*"

(
  flock -x 9
  for s in $(adb devices | awk 'NR>1 && $2=="device"{print $1}'); do
    model=$(adb -s "$s" shell getprop ro.product.model | tr -d '\r')
    dev=$(printf '%s' "$model" | tr ' /' '__')
    echo "== $s $model"
    adb -s "$s" shell "mkdir -p /data/local/tmp/video/clips"
    adb -s "$s" push clips/. /data/local/tmp/video/clips/
    adb -s "$s" push "$BIN" /data/local/tmp/video/video-bench
    adb -s "$s" shell "chmod +x /data/local/tmp/video/video-bench"
    adb -s "$s" shell input keyevent KEYCODE_WAKEUP || true
    adb -s "$s" shell "cd /data/local/tmp/video && ./video-bench --clips clips --device '$dev' --out result.json $EXTRA"
    adb -s "$s" pull /data/local/tmp/video/result.json "results/android-$dev.json"
    ls -la "results/android-$dev.json"
  done
) 9>/tmp/claude-1000/honor.lock
