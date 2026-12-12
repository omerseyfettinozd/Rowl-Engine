#!/usr/bin/env bash
# Android ölçümü: aarch64 ikilisini derler, adb ile /data/local/tmp altına iter,
# cihazda koşturur. Sentetik proje ve dosyalar cihazda üretilir; taşınmaz.
# Kullanım: scripts/android.sh [build|run] [seri]
# Ortam: EXTRA="--quick" iken ek argümanlar ikiliye iletilir (ör. EXTRA="--quick").
set -euo pipefail
cd "$(dirname "$0")/.."

CMD="${1:-build}"
SERIAL="${2:-}"
case "$CMD" in
  build|run) ;;
  *)
    echo "kullanım: $0 [build|run] [seri]" >&2
    exit 2
    ;;
esac

SDK="${ANDROID_HOME:-$HOME/Android/Sdk}"
NDK="${ANDROID_NDK_HOME:-$SDK/ndk/28.2.13676358}"
TC="$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin"

export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$TC/aarch64-linux-android26-clang"
export CC_aarch64_linux_android="$TC/aarch64-linux-android26-clang"
export AR_aarch64_linux_android="$TC/llvm-ar"

cargo build --release --target aarch64-linux-android
BIN="target/aarch64-linux-android/release/format-bench"
ls -la "$BIN"

[ "$CMD" = run ] || exit 0

if [ -z "$SERIAL" ]; then
  mapfile -t DEVS < <(adb devices | awk 'NR>1 && $2=="device"{print $1}')
  if [ "${#DEVS[@]}" -eq 0 ]; then
    echo "hata: bağlı Android cihaz bulunamadı" >&2
    exit 1
  elif [ "${#DEVS[@]}" -gt 1 ]; then
    echo "hata: birden fazla cihaz bağlı; seri belirtin: $0 run <seri>" >&2
    exit 1
  fi
  SERIAL="${DEVS[0]}"
fi

if adb -s "$SERIAL" shell dumpsys window 2>/dev/null | tr -d '\r' | grep -q 'isKeyguardShowing=true'; then
  echo "hata: cihaz kilitli (isKeyguardShowing=true); kilit açıldıktan sonra tekrar deneyin" >&2
  exit 1
fi

MODEL="$(adb -s "$SERIAL" shell getprop ro.product.model | tr -d '\r' | tr ' /' '__')"
[ -n "$MODEL" ] || MODEL="$SERIAL"
echo "== $SERIAL ($MODEL)"

mkdir -p results
adb -s "$SERIAL" push "$BIN" /data/local/tmp/format-bench >/dev/null
adb -s "$SERIAL" shell "chmod 755 /data/local/tmp/format-bench; mkdir -p /data/local/tmp/format/work /data/local/tmp/format/results"

# shellcheck disable=SC2086
adb -s "$SERIAL" exec-out /data/local/tmp/format-bench \
  --device "$MODEL" \
  --workdir /data/local/tmp/format/work \
  --out "/data/local/tmp/format/results/$MODEL.json" \
  ${EXTRA:-} > "results/android-$MODEL.json"

adb -s "$SERIAL" pull "/data/local/tmp/format/results/$MODEL.json" "results/$MODEL.json" >/dev/null || true
ls -la "results/android-$MODEL.json" "results/$MODEL.json" || true
