#!/usr/bin/env bash
# Android measurement on the Honor phone: build the slice-audio cdylib,
# package a Gradle-less NativeActivity APK, push the game dir into the
# app external files dir, run, and pull the AUDIO_REPORT JSON from logcat.
# A headless binary is not used: cpal's AAudio backend needs the
# ndk_context that NativeActivity installs (see spikes/audio/android).
# Usage: scripts/audio-android.sh [build|run] [game-dir]
# Env: ANDROID_SERIAL to pick a specific device.
# Every adb operation touching the phone runs under the honor flock.
set -euo pipefail
cd "$(dirname "$0")/.."
CMD="${1:-run}"
GAME_DIR="${2:-${GAME_DIR:-game}}"
SDK="${ANDROID_HOME:-$HOME/Android/Sdk}"
NDK="${ANDROID_NDK_HOME:-$SDK/ndk/28.2.13676358}"
BT="$SDK/build-tools/36.0.0"
TC="$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin"
PKG=com.rowl.sliceaudio
OUT=target/android-audio
APK="$OUT/slice-audio.apk"

export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$TC/aarch64-linux-android26-clang"
export CC_aarch64_linux_android="$TC/aarch64-linux-android26-clang"
export CXX_aarch64_linux_android="$TC/aarch64-linux-android26-clang++"
export AR_aarch64_linux_android="$TC/llvm-ar"

build() {
  cargo build --offline -p slice-audio --lib --release --target aarch64-linux-android --features bench-apk
  mkdir -p "$OUT/apk/lib/arm64-v8a"
  cp target/aarch64-linux-android/release/libslice_audio.so "$OUT/apk/lib/arm64-v8a/"
  "$TC/llvm-strip" "$OUT/apk/lib/arm64-v8a/libslice_audio.so"
  "$BT/aapt2" link -o "$OUT/base.apk" --manifest crates/slice-audio/android/AndroidManifest.xml \
     -I "$SDK/platforms/android-36/android.jar"
  (cd "$OUT/apk" && zip -q -0 -r ../base.apk "lib/arm64-v8a")
  "$BT/zipalign" -f -p 4 "$OUT/base.apk" "$OUT/aligned.apk"
  KS="$HOME/.android/debug.keystore"
  if [ ! -f "$KS" ]; then
    keytool -genkeypair -keystore "$KS" -storepass android -alias androiddebugkey \
      -keypass android -keyalg RSA -validity 10000 -dname "CN=Android Debug,O=Android,C=US"
  fi
  "$BT/apksigner" sign --ks "$KS" --ks-pass pass:android --out "$APK" "$OUT/aligned.apk"
  ls -la "$APK" "$OUT/apk/lib/arm64-v8a/libslice_audio.so"
}

if [ "$CMD" = build ]; then
  build
  exit 0
fi
if [ "$CMD" != run ]; then
  echo "kullanım: $0 [build|run] [game-dir]" >&2
  exit 2
fi
[ -d "$GAME_DIR" ] || { echo "HATA: oyun dizini yok: $GAME_DIR" >&2; exit 1; }
[ -f "$APK" ] || build

LOCK=/tmp/claude-1000/honor.lock
mkdir -p "$(dirname "$LOCK")"
exec 9>"$LOCK"
flock 9

SERIAL="${ANDROID_SERIAL:-}"
if [ -z "$SERIAL" ]; then
  SERIAL=$(adb devices | awk 'NR>1 && $2=="device"{print $1; exit}')
fi
[ -n "$SERIAL" ] || { echo "HATA: adb cihazı bulunamadı" >&2; exit 1; }
MODEL=$(adb -s "$SERIAL" shell getprop ro.product.model | tr -d '\r' | tr ' /' '__')
[ -n "$MODEL" ] || MODEL="$SERIAL"
echo "== cihaz: $SERIAL $MODEL"

adb -s "$SERIAL" install -r "$APK" >/dev/null
adb -s "$SERIAL" shell rm -rf "/sdcard/Android/data/$PKG/files/game"
adb -s "$SERIAL" shell mkdir -p "/sdcard/Android/data/$PKG/files/game"
adb -s "$SERIAL" push "$GAME_DIR/." "/sdcard/Android/data/$PKG/files/game/" >/dev/null

mkdir -p results "$OUT"
LOG="$OUT/logcat-$MODEL.txt"
adb -s "$SERIAL" logcat -c
adb -s "$SERIAL" logcat -v brief -s SliceAudio:I > "$LOG" 2>&1 &
LP=$!
cleanup() {
  kill "$LP" 2>/dev/null || true
  adb -s "$SERIAL" shell am force-stop "$PKG" >/dev/null 2>&1 || true
}
trap cleanup EXIT

adb -s "$SERIAL" shell input keyevent KEYCODE_WAKEUP >/dev/null 2>&1 || true
adb -s "$SERIAL" shell am force-stop "$PKG" >/dev/null 2>&1 || true
adb -s "$SERIAL" shell am start -W -n "$PKG/android.app.NativeActivity" >/dev/null

FOUND=0
for _ in $(seq 1 90); do
  if grep -q "AUDIO_REPORT " "$LOG"; then
    FOUND=1
    break
  fi
  sleep 2
done
grep "SliceAudio" "$LOG" > "results/audio-android-$MODEL.log" || true
if [ "$FOUND" -ne 1 ]; then
  echo "HATA: AUDIO_REPORT zamanında gelmedi; son log satırları:" >&2
  tail -50 "results/audio-android-$MODEL.log" >&2 || true
  exit 1
fi
grep "AUDIO_REPORT " "$LOG" | tail -1 | sed 's/.*AUDIO_REPORT //' > "results/audio-android-$MODEL.json"
cleanup
trap - EXIT
flock -u 9
exec 9>&-
ls -la "results/audio-android-$MODEL.json" "results/audio-android-$MODEL.log"
