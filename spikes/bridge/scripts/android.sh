#!/usr/bin/env bash
# K3 köprü denemesi: Android (aarch64) yerel kütüphanelerini + APK'yı derler ve cihazda koşturur.
# Kullanım: scripts/android.sh [build|run] [seri]
# Ortam değişkenleri (isteğe bağlı):
#   ONLY="a"   (yalnız belirtilen adayı koş; boşsa a, b, c ayrı ayrı koşulur)
#   N="1000000" (debug.k3.n değeri; boşsa varsayılan 1000000 kullanılır)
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

export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$TC/aarch64-linux-android28-clang"
export CC_aarch64_linux_android="$TC/aarch64-linux-android28-clang"
export AR_aarch64_linux_android="$TC/llvm-ar"

# 1) Rust yerel kütüphaneleri (csbindgen/elle ve uniffi)
cargo build --release --target aarch64-linux-android -p rowl_bridge -p rowl_bridge_uniffi

# 2) .NET Android APK
# .NET android iş yükü: K41 ile aynı kullanıcı kopyası (sistem dotnet'inde iş yükü yok).
DOTNET=${DOTNET:-$HOME/.cache/k41-dotnet/dotnet}
export DOTNET_ROOT=$(dirname "$DOTNET")
"$DOTNET" publish dotnet/BridgeBench.Android -c Release -p:AndroidSdkDirectory="$HOME/Android/Sdk" -p:JavaSdkDirectory="${JAVA_HOME:-$HOME/Android/jdk-21}" --nologo -v q

APK="$(find dotnet/BridgeBench.Android/bin/Release -name '*-Signed.apk' | head -n1 || true)"
if [ -z "$APK" ]; then
  APK="$(find dotnet/BridgeBench.Android/bin/Release -name '*.apk' | head -n1 || true)"
fi
if [ -z "$APK" ] || [ ! -f "$APK" ]; then
  echo "hata: yayınlanmış APK bulunamadı" >&2
  exit 1
fi
ls -la "$APK" \
  target/aarch64-linux-android/release/librowl_bridge.so \
  target/aarch64-linux-android/release/librowl_bridge_uniffi.so

[ "$CMD" = "run" ] || exit 0

# Tek cihaz seçimi (seri verilmemişse)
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

# Kilit ekranı açıksa ölçme, çık (gizlilik: dumpsys çıktısını dosyaya yazma)
if adb -s "$SERIAL" shell dumpsys window 2>/dev/null | tr -d '\r' | grep -q 'isKeyguardShowing=true'; then
  echo "hata: cihaz kilitli (isKeyguardShowing=true); kilit açıldıktan sonra tekrar deneyin" >&2
  exit 1
fi

MODEL="$(adb -s "$SERIAL" shell getprop ro.product.model | tr -d '\r' | tr ' /' '__')"
[ -n "$MODEL" ] || MODEL="$SERIAL"
echo "== $SERIAL ($MODEL)"

mkdir -p results
adb -s "$SERIAL" install -r "$APK" >/dev/null
adb -s "$SERIAL" logcat -c
adb -s "$SERIAL" shell setprop debug.k3.only "${ONLY:-x}" || true
adb -s "$SERIAL" shell setprop debug.k3.n "${N:-1000000}" || true

CANDIDATES=(a b c)
if [ -n "${ONLY:-}" ]; then
  CANDIDATES=("$ONLY")
fi

EXIT_CODE=0
for cand in "${CANDIDATES[@]}"; do
  # Her aday öncesi kilit ekranı kontrolü
  if adb -s "$SERIAL" shell dumpsys window 2>/dev/null | tr -d '\r' | grep -q 'isKeyguardShowing=true'; then
    echo "hata: cihaz kilitlendi (isKeyguardShowing=true); ölçüm durduruldu" >&2
    exit 1
  fi

  OUT="results/android-${MODEL}-${cand}.txt"
  rm -f "$OUT" "${OUT}.invalid"

  adb -s "$SERIAL" shell am force-stop com.rowl.k3bridge
  adb -s "$SERIAL" logcat -c
  adb -s "$SERIAL" shell setprop debug.k3.only "$cand"
  adb -s "$SERIAL" shell am start -W -n com.rowl.k3bridge/.MainActivity >/dev/null

  DONE_LINE=""
  WAITED=0
  while [ "$WAITED" -lt 300 ]; do
    DONE_LINE="$(adb -s "$SERIAL" logcat -d -v raw -s k3:I 2>/dev/null | tr -d '\r' | grep -E '^K3_DONE ' | tail -n1 || true)"
    if [ -n "$DONE_LINE" ]; then
      break
    fi
    sleep 1
    WAITED=$((WAITED + 1))
  done

  # Yalnız "K3 " ile başlayan satırları önek olmadan yaz (gizlilik: sistem/başka uygulama satırı yok)
  adb -s "$SERIAL" logcat -d -v raw -s k3:I 2>/dev/null | tr -d '\r' | sed -n 's/^K3 //p' > "$OUT"

  # Odak kontrolü: etkinlik/uygulama adlarını dosyaya yazmadan bellek içi denetle
  FOCUS_OK=0
  if adb -s "$SERIAL" shell dumpsys window 2>/dev/null | tr -d '\r' | grep -E 'mCurrentFocus|mFocusedApp' | grep -q 'com\.rowl\.k3bridge'; then
    FOCUS_OK=1
  fi

  if [ -z "$DONE_LINE" ]; then
    echo "uyarı: $cand için 300 sn içinde K3_DONE gelmedi → ${OUT}.invalid" >&2
    mv "$OUT" "${OUT}.invalid"
    EXIT_CODE=1
  elif [ "$FOCUS_OK" -ne 1 ]; then
    echo "uyarı: koşu sonunda odak com.rowl.k3bridge değil → ${OUT}.invalid" >&2
    mv "$OUT" "${OUT}.invalid"
    EXIT_CODE=1
  else
    echo "tamam ($cand): $OUT ($DONE_LINE)"
  fi
done

exit "$EXIT_CODE"
