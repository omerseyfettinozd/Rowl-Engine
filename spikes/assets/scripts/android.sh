#!/usr/bin/env bash
# Android (aarch64): cross-build assets-bench, push the binary and the
# test set to /data/local/tmp/assets, run under Vulkan and GL via
# adb shell, pull the JSON reports back.
# Every adb operation runs under flock /tmp/claude-1000/honor.lock.
# T1/K14: the set now includes zstd-supercompressed UASTC variants
# (<asset>-ktx2-uastc-...-zstd3/9/19.ktx2); if they are missing the
# PC test set is regenerated. The AVIF variants
# (background-avif.avif / ui-avif.avif) trigger regeneration too.
# The per-file PNG bit-identity artifacts
# (<out>/png-check/*.png written by the bench on-device) are pulled
# to results/android-png-check-<backend>/.
set -euo pipefail
cd "$(dirname "$0")/.."
SDK=${ANDROID_HOME:-$HOME/Android/Sdk}
NDK=$SDK/ndk/28.2.13676358
TC=$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$TC/aarch64-linux-android26-clang
export CC_aarch64_linux_android=$TC/aarch64-linux-android26-clang
export CXX_aarch64_linux_android=$TC/aarch64-linux-android26-clang++
export AR_aarch64_linux_android=$TC/llvm-ar

# The test set is produced on the PC (assets-prep is PC-only). Regenerate
# it when the manifest or the zstd variants are missing (older sets).
if [ ! -f results/set/set.json ] \
  || [ ! -f results/set/background-ktx2-uastc-rdooff-nomip-zstd3.ktx2 ] \
  || [ ! -f results/set/background-avif.avif ]; then
  cargo build --release --bin assets-prep
  ./target/release/assets-prep
fi
cargo build --release --bin assets-bench --target aarch64-linux-android
mkdir -p results

LOCK=/tmp/claude-1000/honor.lock
mkdir -p "$(dirname "$LOCK")"
exec 9>"$LOCK"
flock 9

SERIAL=$(adb devices | awk 'NR>1 && $2=="device"{print $1; exit}')
[ -n "$SERIAL" ] || { echo "HATA: adb cihazı bulunamadı"; exit 1; }
MODEL=$(adb -s "$SERIAL" shell getprop ro.product.model | tr -d '\r')
echo "== cihaz: $SERIAL $MODEL"

adb -s "$SERIAL" shell mkdir -p /data/local/tmp/assets/results/set
adb -s "$SERIAL" shell rm -rf /data/local/tmp/assets/results/png-check
adb -s "$SERIAL" push target/aarch64-linux-android/release/assets-bench /data/local/tmp/assets/assets-bench >/dev/null
adb -s "$SERIAL" push results/set/. /data/local/tmp/assets/results/set >/dev/null
adb -s "$SERIAL" shell chmod 755 /data/local/tmp/assets/assets-bench
# basis-universal (C++) links libc++_shared; ship it next to the binary.
adb -s "$SERIAL" push "$HOME/Android/Sdk/ndk/28.2.13676358/toolchains/llvm/prebuilt/linux-x86_64/sysroot/usr/lib/aarch64-linux-android/libc++_shared.so" /data/local/tmp/assets/ >/dev/null

for be in vulkan gl; do
  echo "== koşu: $be"
  adb -s "$SERIAL" shell "cd /data/local/tmp/assets && ASSETS_DEVICE='$MODEL' ASSETS_SET=results/set ASSETS_OUT=results RT_BACKEND=$be LD_LIBRARY_PATH=. ./assets-bench > results/stdout-$be.json 2> results/stderr-$be.log; echo çıkış:\$?" || true
  adb -s "$SERIAL" pull "/data/local/tmp/assets/results/$MODEL-$be.json" "results/$MODEL-$be.json" 2>/dev/null \
    || adb -s "$SERIAL" pull /data/local/tmp/assets/results "results/android-raw-$be" || true
  adb -s "$SERIAL" pull "/data/local/tmp/assets/results/stderr-$be.log" "results/stderr-$be.log" 2>/dev/null || true
  adb -s "$SERIAL" pull "/data/local/tmp/assets/results/stdout-$be.json" "results/stdout-$be.json" 2>/dev/null || true
  # PNG bit-identity artifacts (zstd vs plain sampled PNGs).
  adb -s "$SERIAL" pull /data/local/tmp/assets/results/png-check "results/android-png-check-$be" 2>/dev/null || true
done

flock -u 9
exec 9>&-
ls -la results/
