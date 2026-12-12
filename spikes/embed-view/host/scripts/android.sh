#!/usr/bin/env bash
# K24 Android: Rust aarch64 + .NET Android APK + cihazda koşturma
# Kullanım: scripts/android.sh [build|run] [seri]
set -euo pipefail
cd "$(dirname "$0")/../.."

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

# ABI=arm64-v8a (telefon, varsayılan) | x86_64 (emülatör)
ABI="${ABI:-arm64-v8a}"
case "$ABI" in
  arm64-v8a) RUST_TARGET=aarch64-linux-android; RID=android-arm64 ;;
  x86_64)    RUST_TARGET=x86_64-linux-android;  RID=android-x64 ;;
  *) echo "hata: bilinmeyen ABI=$ABI" >&2; exit 2 ;;
esac
T_=${RUST_TARGET//-/_}; TU=$(printf %s "$T_" | LC_ALL=C tr a-z A-Z)
export "CARGO_TARGET_${TU}_LINKER=$TC/${RUST_TARGET}28-clang"
export "CC_${T_}=$TC/${RUST_TARGET}28-clang"
export "AR_${T_}=$TC/llvm-ar"

# 1) Rust Android yerel kütüphanesi
echo "=== Rust cdylib ($RUST_TARGET) ==="
cargo build --release --target "$RUST_TARGET"

# 2) .NET Android APK (.NET android iş yükü: K41 ile aynı kullanıcı kopyası)
DOTNET=${DOTNET:-$HOME/.cache/k41-dotnet/dotnet}
export DOTNET_ROOT=$(dirname "$DOTNET")
echo "=== .NET Android publish ==="
"$DOTNET" publish host/Android -c Release \
  -p:AndroidSdkDirectory="$HOME/Android/Sdk" \
  -p:JavaSdkDirectory="${JAVA_HOME:-$HOME/Android/jdk-21}" \
  -p:RuntimeIdentifier="$RID" -p:RustTarget="$RUST_TARGET" -p:RustAbi="$ABI" \
  --nologo -v q

APK=$(find host/Android/bin/Release -path "*$RID*" -name '*-Signed.apk' | head -n1 || true)
if [ -z "$APK" ]; then
  APK=$(find host/Android/bin/Release -name '*.apk' | head -n1 || true)
fi
if [ -z "$APK" ] || [ ! -f "$APK" ]; then
  echo "hata: yayınlanmış APK bulunamadı" >&2
  exit 1
fi

echo "=== APK ve .so ==="
ls -la "$APK"
ls -la "target/$RUST_TARGET/release/librowl_embed.so"

[ "$CMD" = "run" ] || exit 0

# Tek cihaz seçimi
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

# Kilit ekranı kontrolü
if adb -s "$SERIAL" shell dumpsys window 2>/dev/null | tr -d '\r' | grep -q 'isKeyguardShowing=true'; then
  echo "hata: cihaz kilitli (isKeyguardShowing=true); kilit açıldıktan sonra tekrar deneyin" >&2
  exit 1
fi

MODEL="$(adb -s "$SERIAL" shell getprop ro.product.model | tr -d '\r' | tr ' /' '__')"
[ -n "$MODEL" ] || MODEL="$SERIAL"
echo "== $SERIAL ($MODEL)"

mkdir -p results

adb -s "$SERIAL" install -r "$APK" >/dev/null

# Ölçüm matrisi: 1280x720 ve 1920x1080 × 3 koşu
read -r -a MODES_ARR <<< "${MODES:-copy}"
read -r -a SIZES <<< "${SIZES:-1280x720 1920x1080}"
RUNS=${RUNS:-3}
DURATION=${DURATION:-10}
# EXTRA: ek setprop çiftleri ("overlay=1 zfix=1"); TAG: sonuç adına ek ("-overlay")
EXTRA="${EXTRA:-}"
TAG="${TAG:-}"
EXTRA_CMD=""; for kv in $EXTRA; do EXTRA_CMD="$EXTRA_CMD; setprop debug.k24.${kv%%=*} ${kv#*=}"; done

EXIT_CODE=0

for MODE in "${MODES_ARR[@]}"; do
for size in "${SIZES[@]}"; do
  IFS='x' read -r W H <<< "$size"
  for run in $(seq 1 $RUNS); do
    echo "--- $MODE $size run $run ---"
    
    # Kilit ekranı her koşu öncesi
    if adb -s "$SERIAL" shell dumpsys window 2>/dev/null | tr -d '\r' | grep -q 'isKeyguardShowing=true'; then
      echo "hata: cihaz kilitlendi (isKeyguardShowing=true); ölçüm durduruldu" >&2
      exit 1
    fi

    OUT="results/android-${MODEL}-${MODE}${TAG}-${W}x${H}-${run}.json"
    INVALID="${OUT}.invalid"
    rm -f "$OUT" "$INVALID"

    adb -s "$SERIAL" shell am force-stop com.rowl.k24embed
    sleep 2
    adb -s "$SERIAL" logcat -c
    
    # setprop ile parametreler (Config.Provider okur)
    adb -s "$SERIAL" shell "setprop debug.k24.w $W; setprop debug.k24.h $H; setprop debug.k24.seconds $DURATION; setprop debug.k24.bench 1; setprop debug.k24.mode $MODE$EXTRA_CMD"
    
    adb -s "$SERIAL" shell am start -n com.rowl.k24embed/.MainActivity >/dev/null

    # K24_REPORT bekle (max 120 sn)
    REPORT_LINE=""
    WAITED=0
    while [ "$WAITED" -lt 120 ]; do
      REPORT_LINE=$(adb -s "$SERIAL" logcat -d -v raw -s k24:I 2>/dev/null | tr -d '\r' | grep 'K24_REPORT {' | tail -n1 || true)
      if [ -n "$REPORT_LINE" ]; then
        break
      fi
      sleep 2
      WAITED=$((WAITED + 2))
    done

    # Rapor satırını ayıkla ve yaz
    adb -s "$SERIAL" logcat -d -v raw -s k24:I 2>/dev/null | tr -d '\r' | sed -n 's/^K24_REPORT //p' > "$OUT"

    # Bellek bilgisi
    adb -s "$SERIAL" shell dumpsys meminfo com.rowl.k24embed | grep -E 'TOTAL PSS' | head -1 > "${OUT}.meminfo"

    # Odak kontrolü: koşu sonunda uygulama hâlâ önde mi?
    FOCUS_OK=0
    if adb -s "$SERIAL" shell dumpsys window 2>/dev/null | tr -d '\r' | grep -E 'mCurrentFocus|mFocusedApp' | grep -q 'com\.rowl\.k24embed'; then
      FOCUS_OK=1
    fi

    if [ -z "$REPORT_LINE" ]; then
      echo "uyarı: $size run $run için 120 sn içinde K24_REPORT gelmedi → $INVALID" >&2
      mv "$OUT" "$INVALID"
      EXIT_CODE=1
    elif [ "$FOCUS_OK" -ne 1 ]; then
      echo "uyarı: koşu sonunda odak com.rowl.k24embed değil → $INVALID" >&2
      mv "$OUT" "$INVALID"
      EXIT_CODE=1
    else
      echo "tamam ($size run $run): $OUT"
    fi

    adb -s "$SERIAL" shell am force-stop com.rowl.k24embed
  done
done
done

# Temizlik
adb -s "$SERIAL" shell "setprop debug.k24.w ''; setprop debug.k24.h ''; setprop debug.k24.seconds ''; setprop debug.k24.bench ''; setprop debug.k24.mode ''; setprop debug.k24.overlay ''; setprop debug.k24.zfix ''; setprop debug.k24.backend ''" || true

exit "$EXIT_CODE"
