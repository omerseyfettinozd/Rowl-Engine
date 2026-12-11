#!/usr/bin/env bash
# Builds the guest wasm, cross-builds the host for aarch64 Android with the
# NDK clang linker, pushes the single binary to each adb device, and saves
# stdout as results/android-<model>.json.
# Usage: bash scripts/android.sh [--quick]
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p results

quick_arg=""
case "${1:-}" in
  "") ;;
  --quick) quick_arg="--quick" ;;
  *) echo "Kullanim: scripts/android.sh [--quick]" >&2; exit 2 ;;
esac

SDK=${ANDROID_HOME:-$HOME/Android/Sdk}
NDK=$SDK/ndk/28.2.13676358
TC=$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin

cargo build -p guest --target wasm32-unknown-unknown --release

export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$TC/aarch64-linux-android26-clang
export CC_aarch64_linux_android=$TC/aarch64-linux-android26-clang
export AR_aarch64_linux_android=$TC/llvm-ar

cargo build -p wasm-host --bin wasm-bench --release --target aarch64-linux-android

target_dir="${CARGO_TARGET_DIR:-target}"
bin="$target_dir/aarch64-linux-android/release/wasm-bench"

found=0
for s in $(adb devices | awk 'NR>1 && $2=="device"{print $1}'); do
  found=1
  model=$(adb -s "$s" shell getprop ro.product.model | tr -d '\r')
  echo "== $s $model"
  adb -s "$s" push "$bin" /data/local/tmp/wasm-bench >/dev/null
  adb -s "$s" shell chmod +x /data/local/tmp/wasm-bench
  # Word splitting of quick_arg is intentional on the device shell side.
  adb -s "$s" shell "/data/local/tmp/wasm-bench $quick_arg" > "results/android-$model.json" || true
  cat "results/android-$model.json" || true
done

if [ "$found" -eq 0 ]; then
  echo "HATA: adb cihazi bulunamadi; ikili derlendi ama kosulamadi." >&2
  exit 1
fi
